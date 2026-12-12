//! The HTTP/2 coroutine client: upstream's `swoole::coroutine::http2::Client`
//! and its PHP classes.
use libc::c_int;
use request::{Field, Held, Request};
use std::{
    cell::{Cell, OnceCell},
    collections::VecDeque,
    ffi::CStr,
    rc::Rc,
};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::CellExt;
use swoole_rs_corebase::buffer::BoundedBytes;
use swoole_rs_corebase::constants::HTTP2_PREFACE;
use swoole_rs_corebase::reactor::TimeoutKind;
use swoole_rs_corebase::reactor::{Events, SocketFields};
use swoole_rs_corebase::timer::{self, Deadline};
use swoole_rs_hooks::{co_socket::Co, packet::try_recv_packet, socket_extra::set_close_hook};
use swoole_rs_http2::error_code;
use swoole_rs_http2::frame_flag::{
    ACK as FLAG_ACK, END_STREAM as FLAG_END_STREAM, PADDED as FLAG_PADDED,
    PRIORITY as FLAG_PRIORITY,
};
use swoole_rs_http2::{
    FrameAction, FrameType, GOAWAY_SIZE, HeaderKind, HeaderRole, Http2FrameFacts, Http2Settings,
    Http2WindowPlan, Media, PING_PAYLOAD, WINDOW_UPDATE_SIZE, decode_packet,
    hpack::{self, Decoder, Encoder, MAX_DECODED_STRING},
    send_frame_size, sw_rs_http2_chunk, sw_rs_http2_default_settings, sw_rs_http2_header_plan,
    sw_rs_http2_headers_flags, sw_rs_http2_media_kind, sw_rs_http2_pack_frame_header,
    sw_rs_http2_pack_settings, sw_rs_http2_response, sw_rs_http2_send_complete,
    sw_rs_http2_setting_plan, sw_rs_http2_stream_flags, sw_rs_http2_stream_update,
    sw_rs_http2_write_allowed,
};
use swoole_rs_inflate::{DecodeError, Inflate};
use swoole_rs_phpcoroutines::channel::Channel;
use swoole_rs_phphttp::http2::{IdMap, entries};
use swoole_rs_phpstubs::http2_client_coro;
use swoole_rs_zend::{
    ArrayMut, Call, Class, Custom, CustomClass, Minit, Owned, OwnedArray, Props, Value, Weak,
    ZString, sys::ZEND_ACC_PUBLIC,
};
use swoole_rs_zend::{method_table, sys as z};

/// `SW_HTTP2_*` frame sizes.
const FRAME_HEADER: usize = swoole_rs_http2::FRAME_HEADER_SIZE as usize;
use swoole_rs_http2::setting_id;
/// The `:authority` slot (`HTTP2_CLIENT_HOST_HEADER_INDEX`).
const AUTHORITY: usize = 3;
/// Maximum pending socket writes, independent of the number of open streams.
const SEND_QUEUE_LIMIT: usize = 128;
/// `SW_ERROR_*` and `HTTP_ESTATUS_SERVER_RESET`.
const INVALID_PARAMS: i64 = swoole_rs_error::ErrorCode::SW_ERROR_INVALID_PARAMS as i64;
const QUEUE_FULL: c_int = swoole_rs_error::ErrorCode::SW_ERROR_QUEUE_FULL as c_int;
const NO_CONNECTION: c_int = swoole_rs_error::ErrorCode::SW_ERROR_CLIENT_NO_CONNECTION as c_int;
const SEND_CONTROL_FRAME_FAILED: i64 =
    swoole_rs_error::ErrorCode::SW_ERROR_HTTP2_SEND_CONTROL_FRAME_FAILED as i64;
const SERVER_RESET: i64 = -3;

static CLIENT: CustomClass<Data> = CustomClass::new();
static EXCEPTION: Class = Class::new();
static REQUEST: CustomClass<Plain<0>> = CustomClass::new();
static RESPONSE: CustomClass<Plain<1>> = CustomClass::new();

/// `Http2ClientObject`, holding the client itself rather than a pointer to it.
pub(crate) struct Data {
    /// The constructor's client (unset before it), dropped with the object.
    client: OnceCell<Client>,
}

/// The client is taken out before it closes, as upstream clears the pointer first.
impl Drop for Data {
    fn drop(&mut self) {
        drop(self.client.take());
    }
}

impl Custom for Data {
    fn class() -> &'static CustomClass<Self> {
        &CLIENT
    }

    fn new() -> Self {
        Self {
            client: OnceCell::new(),
        }
    }
}

/// `Swoole\Http2\Request` (0) and `Response` (1): no data, but not
/// cloneable, serializable or `unset`.
pub(crate) struct Plain<const KIND: u8>;

impl Custom for Plain<0> {
    fn class() -> &'static CustomClass<Self> {
        &REQUEST
    }

    fn new() -> Self {
        Self
    }
}

impl Custom for Plain<1> {
    fn class() -> &'static CustomClass<Self> {
        &RESPONSE
    }

    fn new() -> Self {
        Self
    }
}

/// What the socket's close hook changes, shared with the client. The hook
/// drops the socket; the client releases what hangs off it (streams, queue,
/// HPACK) the next time it looks (`reap`).
struct Conn {
    /// The client object, which a conn must not keep alive.
    object: Weak<Data>,
    socket: Cell<Option<Co>>,
    /// Taken out only to copy a reference, so the close hook always finds it.
    zsocket: Cell<Owned>,
    closed: Cell<bool>,
}

impl Conn {
    /// The client object, while it lives and this is its client's conn.
    fn this(&self) -> Option<Owned> {
        let this = self.object.get()?;
        let conn = &this.custom::<Data>()?.client.get()?.conn;
        std::ptr::eq(Rc::as_ptr(conn), self).then_some(this)
    }

    /// `write` over the client object's properties, under its class; nothing
    /// once the object is gone.
    fn props(&self, write: impl FnOnce(Props<'_>)) {
        if let Some(this) = self.this()
            && let Some(props) = this.props(Some(&CLIENT))
        {
            write(props);
        }
    }
}

const MAX_WINDOW: u32 = 0x7fff_ffff;
const RESPONSE_QUEUE_LIMIT: usize = 128;
const COMPRESSION_ERROR: u32 = 9;
const CANCEL: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Upload {
    Active,
    Reset,
    Answered,
    Refused,
}

struct Stream {
    upload: std::rc::Weak<Cell<Upload>>,
    response_bytes: usize,
    bodyless: bool,
    flags: u32,
    received_headers: bool,
    /// Released when the response ends or exceeds its limit.
    buffer: Option<BoundedBytes>,
    gzip: Option<Inflate>,
    /// Taken once the peer ends its half of the stream.
    response: Option<Response>,
    // SETTINGS can reduce the window below the amount already sent.
    remote_window: i64,
    local_window: u32,
}

/// A stream's `Swoole\Http2\Response`, which this owns.
struct Response {
    zval: Owned,
}

impl Response {
    fn new(id: u32) -> Self {
        let response = Self {
            zval: RESPONSE.create_object(),
        };
        if let Some(props) = response.props() {
            props.long(c"streamId", i64::from(id));
        }
        response
    }

    /// Writes under the response class; None if Zend made no object.
    fn props(&self) -> Option<Props<'_>> {
        self.zval.props(Some(&RESPONSE))
    }
}

#[derive(Clone, Copy)]
struct HeaderBlock {
    stream_id: u32,
    end_stream: u32,
    trailing: bool,
    discard: bool,
}

enum FrameReadError {
    Compression,
    Flow,
    InvalidMaxFrameSize(u32),
    Short,
    InvalidLength(&'static [u8]),
    Protocol(&'static [u8]),
}

/// What a frame's payload held, read while the read buffer was on loan.
enum Payload {
    /// Nothing that outlives the read.
    Unread,
    /// A PING's eight bytes, if it had eight.
    Ping([u8; PING_PAYLOAD]),
    Goaway {
        server_last: u32,
        code: u32,
        debug: Vec<u8>,
    },
    Reset(u32),
    Reject(u32, u32),
    Headers,
    /// A DATA frame's length and what buffering it came to.
    Data(usize, Buffered),
}

/// A DATA frame's payload on its stream.
#[derive(Clone, Copy)]
enum Buffered {
    /// No stream, or no bytes.
    Nothing,
    /// The body did not decompress.
    Failed,
    UploadLimit,
    ExceededWindow,
    Limit(usize, Http2WindowPlan),
    /// Buffered: the stream's window plan.
    Window(Http2WindowPlan),
}

/// `ReturnCode` of `parse_frame`.
enum Frame {
    Continue,
    Ready(Owned, usize),
    Fail,
}

/// The object's client. Coroutines share it: a method that yields (on socket
/// IO) or runs PHP code lets another coroutine call methods on the same object,
/// so it is only borrowed shared, and its state is in cells that are taken out
/// and put back with nothing in between that yields or runs PHP.
struct Client {
    conn: Rc<Conn>,
    reader: Channel<()>,
    pending: Cell<Queue<(Owned, usize)>>,
    buffer_limit: Cell<usize>,
    last_promised: Cell<u32>,
    acknowledged: Cell<bool>,
    draining: Cell<Option<u32>>,
    drain_timer: Cell<Option<timer::Held>>,
    preserve_error: Cell<bool>,
    host: Cell<Vec<u8>>,
    port: i64,
    ssl: bool,
    stream_id: Cell<u32>,
    last_stream_id: Cell<u32>,
    continuation: Cell<Option<HeaderBlock>>,
    local: Http2Settings,
    decoded_body_limit: Cell<usize>,
    remote: Cell<Http2Settings>,
    remote_window: Cell<u32>,
    local_window: Cell<u32>,
    streams: Cell<Streams>,
    /// The request header arena, taken out while a request is built.
    headers: Cell<Headers>,
    queue: Cell<Queue>,
    /// The connection's HPACK codecs and the buffers the decoder decodes
    /// fields into, while connected.
    hpack: Cell<Option<(Decoder, hpack::Field, Encoder)>>,
}

fn strerror(code: c_int) -> String {
    swoole_rs_corebase::sys::strerror(code)
}

/// `php_swoole_socket_set` when `settings` is an array.
fn apply(socket: Co, settings: &Value, client: &Client) -> bool {
    if let Some(settings) = settings.array() {
        if !swoole_rs_phpclients::socket_set(socket, settings) {
            return false;
        }
        if settings.get(b"package_max_length").is_some() {
            client
                .decoded_body_limit
                .set(socket.protocol().package_max_length as usize);
        }
        if let Some(limit) = settings
            .get(b"http2_max_buffered_response_bytes")
            .and_then(swoole_rs_phpswoole::php_swoole_parse_to_size)
            .and_then(|size| usize::try_from(size).ok())
        {
            client.buffer_limit.set(limit);
        }
    }
    true
}

fn frame_header(kind: FrameType, length: usize, flags: u32, stream: u32) -> [u8; FRAME_HEADER] {
    let length = u32::try_from(length).unwrap_or(u32::MAX);
    sw_rs_http2_pack_frame_header(kind, length, flags, stream)
}

fn unpadded(payload: &[u8], flags: u32) -> Option<&[u8]> {
    if flags & FLAG_PADDED == 0 {
        return Some(payload);
    }
    let (&padding, rest) = payload.split_first()?;
    rest.get(..rest.len().checked_sub(usize::from(padding))?)
}

fn receive_window(remaining: u32, target: u32) -> Http2WindowPlan {
    Http2WindowPlan {
        value: remaining,
        increment: if remaining <= target / 2 {
            target - remaining
        } else {
            0
        },
    }
}

/// The HPACK header list upstream's `HeaderSet` builds (names lowercased),
/// in one byte arena the client reuses across requests.
#[derive(Default)]
struct Headers {
    bytes: Vec<u8>,
    /// Each slot's name and value as (start, name length, value length).
    slots: Vec<Option<(usize, usize, usize)>>,
}

impl Headers {
    fn clear(&mut self) {
        self.bytes.clear();
        self.slots.clear();
    }

    fn store(&mut self, name: &[u8], value: &[&[u8]]) -> (usize, usize, usize) {
        let start = self.bytes.len();
        self.bytes.extend(name.iter().map(u8::to_ascii_lowercase));
        for part in value {
            self.bytes.extend_from_slice(part);
        }
        (start, name.len(), self.bytes.len() - start - name.len())
    }

    fn add(&mut self, name: &[u8], value: &[&[u8]]) {
        let slot = self.store(name, value);
        self.slots.push(Some(slot));
    }

    fn set(&mut self, index: usize, name: &[u8], value: &[u8]) {
        let stored = self.store(name, &[value]);
        if let Some(slot) = self.slots.get_mut(index) {
            *slot = Some(stored);
        }
    }

    /// Each slot's name and value (an unset slot's both empty).
    fn list(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        self.slots.iter().map(|slot| {
            let (start, name, value) = slot.unwrap_or_default();
            let field = self
                .bytes
                .get(start..start + name + value)
                .unwrap_or_default();
            field.split_at(name.min(field.len()))
        })
    }
}

type Streams<T = Stream> = IdMap<u32, T>;

/// FIFO of frames behind an active writer or responses awaiting `recv()`.
type Queue<T = Vec<u8>> = VecDeque<T>;

/// The socket's close hook (`socket_dtor`), over the conn `connect` gave it.
fn socket_closed(conn: &Conn) {
    conn.socket.set(None);
    conn.closed.set(true);
    conn.props(|props| {
        props.bool(c"connected", false);
        props.null(c"socket");
    });
    // Emptied before the socket object's reference goes.
    let zsocket = conn.zsocket.take();
    drop(zsocket);
}

impl Client {
    fn new(object: Weak<Data>, host: &[u8], port: i64, ssl: bool) -> Self {
        let conn = Rc::new(Conn {
            object,
            socket: Cell::new(None),
            zsocket: Cell::default(),
            closed: Cell::new(false),
        });
        let local = sw_rs_http2_default_settings();
        let reader = Channel::new();
        _ = reader.try_open(1);
        Self {
            reader,
            pending: Cell::default(),
            buffer_limit: Cell::new(64 * 1024 * 1024),
            last_promised: Cell::default(),
            acknowledged: Cell::default(),
            draining: Cell::default(),
            drain_timer: Cell::default(),
            preserve_error: Cell::default(),
            conn,
            host: Cell::new(host.to_vec()),
            port,
            ssl,
            stream_id: Cell::new(0),
            last_stream_id: Cell::new(0),
            continuation: Cell::default(),
            local,
            decoded_body_limit: Cell::new(swoole_rs_inflate::DEFAULT_BODY_LIMIT),
            remote: Cell::default(),
            remote_window: Cell::new(0),
            local_window: Cell::default(),
            streams: Cell::default(),
            headers: Cell::default(),
            queue: Cell::default(),
            hpack: Cell::new(None),
        }
    }

    /// The live socket, read fresh: the close hook may have cleared it.
    fn socket(&self) -> Option<Co> {
        self.conn.socket.get()
    }

    /// `SW_CLIENT_PRESERVE_SOCKET`: a reference to the socket object for the call.
    fn hold_socket(&self) -> Owned {
        self.conn.zsocket.with_taken(|socket| socket.copy())
    }

    /// `socket_dtor`'s release of what hung off the closed socket.
    fn reap(&self) {
        if !self.conn.closed.replace(false) {
            return;
        }
        // A client with unbounded I/O may never have initialized a timer.
        if let Some(timer) = self.drain_timer.take() {
            timer::cancel_held(timer);
        }
        self.queue.take();
        self.streams.take();
        self.hpack.take();
    }

    /// `php_swoole_socket_set_error_properties(zobject, code, message)`.
    fn update_error(&self, code: c_int, message: &[u8]) {
        swoole_rs_corebase::log::set_last_error(code);
        self.conn.props(|props| {
            props.long(c"errCode", i64::from(code));
            props.bytes(c"errMsg", message);
        });
    }

    /// `io_error`: the socket's errCode and errMsg.
    fn io_error(&self, socket: Co) {
        swoole_rs_phpclients::Co::from(socket)
            .with_error(|code, message| self.update_error(code, message.to_bytes()));
    }

    fn is_available(&self) -> bool {
        if !self.socket().is_some_and(Co::is_connected) {
            let message = swoole_rs_phpruntime::strerror(NO_CONNECTION);
            self.update_error(NO_CONNECTION, message.to_bytes());
            return false;
        }
        true
    }

    fn connect(&self) -> bool {
        self.reap();
        if self.socket().is_some() {
            self.update_error(libc::EISCONN, strerror(libc::EISCONN).as_bytes());
            return false;
        }
        // `php_swoole_create_socket(convert_to_type(host))`.
        let kind = self.host.with_taken(|host| {
            let kind = swoole_rs_corebase::reactor::host_type(host);
            let erase = kind.erase.min(host.len());
            host.drain(..erase);
            kind
        });
        // The conn takes the new object's reference.
        let Some(zsocket) = swoole_rs_phpclients::create_socket(kind.socket_type.raw()) else {
            if !swoole_rs_zend::bailout::pending() {
                let error = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                self.update_error(error, strerror(error).as_bytes());
            }
            return false;
        };
        // The new socket object's socket, which lives as long as it; the conn's
        // reference to the object keeps it live until the close hook clears this
        // handle.
        let Some(socket) =
            swoole_rs_phpclients::get_socket(&zsocket).map(swoole_rs_phpclients::Co::handle)
        else {
            return false;
        };
        self.conn.zsocket.set(zsocket);
        self.conn.socket.set(Some(socket));
        let conn = Rc::clone(&self.conn);
        set_close_hook(socket, Box::new(move |_| socket_closed(&conn)));
        socket.set_zero_copy(true);
        if self.ssl && !socket.enable_ssl() {
            return self.connect_failed(socket);
        }
        // HTTP/2 framing on the socket, then the settings.
        socket.set_http2(true);
        socket.set_open_length_check(true);
        let mut protocol = socket.protocol();
        protocol.package_length_size = swoole_rs_http2::FRAME_HEADER_SIZE;
        protocol.package_length_offset = 0;
        protocol.package_body_offset = 0;
        protocol.get_package_length = Some(swoole_rs_ports::http_routes::exports::http2_length);
        socket.set_protocol(protocol);
        if let Some(this) = self.conn.this()
            && let Some(setting) = this.property(c"setting")
            && !apply(socket, &setting, self)
        {
            self.close();
            return false;
        }
        if swoole_rs_zend::bailout::pending() {
            return false;
        }
        let host = self.host.with_taken(|host| host.clone());
        if !socket.connect_host(&host, c_int::try_from(self.port).unwrap_or(-1)) {
            return self.connect_failed(socket);
        }
        self.stream_id.set(1);
        self.continuation.set(None);
        self.pending.take();
        self.last_stream_id.set(0);
        self.draining.set(None);
        self.preserve_error.set(false);
        self.last_promised.set(0);
        self.acknowledged.set(false);
        let remote = swoole_rs_http2::INITIAL_PEER_SETTINGS;
        self.remote.set(remote);
        self.local_window
            .set(swoole_rs_http2::INITIAL_CONNECTION_WINDOW);
        self.remote_window.set(remote.init_window_size);
        let decoder = Decoder::new(MAX_DECODED_STRING);
        decoder.set_table_size(self.local.header_table_size.max(remote.header_table_size));
        self.hpack.replace(Some((
            decoder,
            hpack::Field::default(),
            Encoder::new(remote.header_table_size),
        )));
        if !self.send(HTTP2_PREFACE) || !self.send_setting() {
            return false;
        }
        let zsocket = self.hold_socket();
        self.conn.props(|props| {
            props.own().value(c"socket", &zsocket);
            props.bool(c"connected", true);
        });
        true
    }

    fn connect_failed(&self, socket: Co) -> bool {
        self.io_error(socket);
        self.close();
        false
    }

    fn close_with_socket_error(&self, socket: Co) {
        let (code, message) = swoole_rs_phpclients::Co::from(socket)
            .with_error(|code, message| (code, message.to_owned()));
        self.close();
        self.update_error(code, message.to_bytes());
    }

    fn close(&self) -> bool {
        let Some(socket) = self.socket() else {
            self.update_error(libc::EBADF, strerror(libc::EBADF).as_bytes());
            return false;
        };
        self.conn
            .props(|props| props.own().bool(c"connected", false));
        let _guard_socket = self.hold_socket();
        if !socket.close_stream(true) {
            self.io_error(socket);
            return false;
        }
        self.reap();
        true
    }

    fn can_open_stream(&self) -> bool {
        if self.draining.get().is_some() {
            return false;
        }
        if self.streams.with_taken(|streams| streams.len())
            >= self.remote.get().max_concurrent_streams as usize
        {
            self.update_error(
                swoole_rs_error::ErrorCode::SW_ERROR_HTTP2_TOO_MANY_STREAMS as c_int,
                b"HTTP/2 peer concurrent stream limit reached",
            );
            return false;
        }
        true
    }

    fn check_send_queue(&self) -> bool {
        let Some(socket) = self.socket() else {
            return false;
        };
        if socket.has_bound(Events::WRITE)
            && self.queue.with_taken(|queue| queue.len()) >= SEND_QUEUE_LIMIT
        {
            self.update_error(QUEUE_FULL, b"the send queue is full, try again later");
            return false;
        }
        true
    }

    fn send(&self, data: &[u8]) -> bool {
        self.send_part(data, true)
    }

    /// Flush queued writes only after the last part of the current frame.
    fn send_part(&self, data: &[u8], flush: bool) -> bool {
        let Some(socket) = self.socket() else {
            return false;
        };
        if socket.has_bound(Events::WRITE) {
            self.queue
                .with_taken(|queue| queue.push_back(data.to_vec()));
            return true;
        }
        if !Self::send_all(socket, data) {
            self.close_with_socket_error(socket);
            return false;
        }
        // Each frame is copied out: sending yields, and the queue is put back first.
        if !flush {
            return true;
        }
        while let Some(frame) = self.queue.with_taken(|queue| queue.front().cloned()) {
            if !Self::send_all(socket, &frame) {
                self.close_with_socket_error(socket);
                EXCEPTION.throw(c"failed to send control frame", SEND_CONTROL_FRAME_FAILED);
                return false;
            }
            self.queue.with_taken(Queue::pop_front);
        }
        true
    }

    fn send_all(socket: Co, data: &[u8]) -> bool {
        sw_rs_http2_send_complete(
            socket.send_all(data).map_or(-1, usize::cast_signed),
            data.len(),
        )
    }

    fn send_setting(&self) -> bool {
        let mut frame = [0_u8; swoole_rs_http2::SETTINGS_FRAME_SIZE];
        let length = sw_rs_http2_pack_settings(&mut frame, &self.local, false);
        if !self.send(frame.get(..length).unwrap_or(&frame)) {
            return false;
        }
        let initial = self.local.init_window_size;
        if initial > swoole_rs_http2::INITIAL_CONNECTION_WINDOW {
            if !self.send_window_update(0, initial - swoole_rs_http2::INITIAL_CONNECTION_WINDOW) {
                return false;
            }
            self.local_window.set(initial);
        }
        true
    }

    fn send_window_update(&self, stream: u32, size: u32) -> bool {
        let mut frame =
            frame_header(FrameType::WindowUpdate, WINDOW_UPDATE_SIZE, 0, stream).to_vec();
        frame.extend_from_slice(&size.to_be_bytes());
        self.send(&frame)
    }

    fn send_ping(&self) -> bool {
        let mut frame = frame_header(FrameType::Ping, PING_PAYLOAD, 0, 0).to_vec();
        frame.extend_from_slice(&[0; PING_PAYLOAD]);
        self.send(&frame)
    }

    fn credit(&self, id: u32) -> Option<u32> {
        self.streams.with_taken(|streams| {
            let stream = streams.get(&id)?;
            let credit = u32::try_from(stream.remote_window).unwrap_or(0);
            Some(credit.min(self.remote_window.get()))
        })
    }

    /// Reserve both windows before a send can yield. Only a nonempty DATA
    /// frame needs credit, and a SETTINGS decrease can leave a stream in debt.
    fn send_data(&self, id: u32, mut data: &[u8], flag: u32, upload: &Cell<Upload>) -> bool {
        let Some(socket) = self.socket() else {
            return false;
        };
        let deadline = Deadline::of_write(socket.timeout(TimeoutKind::WRITE));
        loop {
            match upload.get() {
                Upload::Active => {}
                Upload::Reset => {
                    self.update_error(
                        swoole_rs_error::ErrorCode::SW_ERROR_HTTP2_STREAM_NOT_FOUND as c_int,
                        b"stream reset while sending DATA",
                    );
                    return false;
                }
                Upload::Answered => {
                    self.update_error(
                        libc::ECANCELED,
                        b"peer reset stream after sending the response",
                    );
                    return false;
                }
                Upload::Refused => return false,
            }
            if self.socket() != Some(socket) {
                return false;
            }
            let Some(credit) = self.credit(id) else {
                return false;
            };
            if credit == 0 && !data.is_empty() {
                if matches!(
                    self.receive_frame(socket, deadline, false, Some(id)),
                    Frame::Fail
                ) {
                    if self.socket() == Some(socket) {
                        self.preserve_error.set(true);
                        self.close();
                    }
                    return false;
                }
                continue;
            }
            let max = send_frame_size(self.remote.get().max_frame_size).min(credit);
            let chunk = sw_rs_http2_chunk(data.len(), max, flag);
            let (part, rest) = data.split_at(chunk.length);
            let Ok(length) = u32::try_from(part.len()) else {
                return false;
            };
            self.remote_window.set(self.remote_window.get() - length);
            self.streams.with_taken(|streams| {
                if let Some(stream) = streams.get_mut(&id) {
                    stream.remote_window -= i64::from(length);
                }
            });
            let header = frame_header(FrameType::Data, part.len(), chunk.flags, id);
            if !self.send_part(&header, part.is_empty()) || (!part.is_empty() && !self.send(part)) {
                return false;
            }
            if rest.is_empty() && upload.get() == Upload::Active {
                return true;
            }
            data = rest;
        }
    }

    fn send_goaway(&self, error_code: i64, debug: &[u8]) -> bool {
        let max_frame = send_frame_size(self.remote.get().max_frame_size) as usize;
        if debug.len() > max_frame - GOAWAY_SIZE {
            warn(c"GOAWAY debug data exceeds the peer's maximum frame size");
            return false;
        }
        let code = error_code.c_cast::<u32>();
        let mut frame = frame_header(FrameType::Goaway, GOAWAY_SIZE + debug.len(), 0, 0).to_vec();
        frame.extend_from_slice(&self.last_stream_id.get().to_be_bytes());
        frame.extend_from_slice(&code.to_be_bytes());
        frame.extend_from_slice(debug);
        self.send(&frame)
    }

    /// `build_header`: a HEADERS frame whose first nine bytes are left for
    /// its header, then the request's HPACK block.
    fn build_header(&self, request: Request<'_>, socket: Co) -> Option<Vec<u8>> {
        let method_value = request.property(Field::Method);
        let path_value = request.property(Field::Path);
        let method = method_value
            .as_deref()
            .and_then(Value::bytes)
            .filter(|text| !text.is_empty());
        let path = path_value
            .as_deref()
            .and_then(Value::bytes)
            .filter(|text| !text.is_empty());
        let headers = request.array(Held::Headers);
        let cookies = request.array(Held::Cookies);
        // Converting a header value can run PHP code, which may build another request.
        self.headers.with_taken(|set| {
            set.clear();
            set.add(b":method", &[method.unwrap_or(b"GET")]);
            set.add(b":path", &[path.unwrap_or(b"/")]);
            set.add(b":scheme", &[if self.ssl { b"https" } else { b"http" }]);
            set.slots.push(None);
            let mut host = false;
            for (key, value) in entries(headers.as_ref()) {
                let Some(key) = key.filter(|key| key.first() != Some(&b':') && !value.is_null())
                else {
                    continue;
                };
                let value = value.string();
                if header_kind(HeaderRole::Client, key) == HeaderKind::Host {
                    set.set(AUTHORITY, b":authority", value.bytes());
                    host = true;
                } else {
                    set.add(key, &[value.bytes()]);
                }
            }
            if !host {
                let authority = self.host.with_taken(|host| {
                    if self.port == if self.ssl { 443 } else { 80 } {
                        host.clone()
                    } else {
                        let host = host.split(|&b| b == 0).next().unwrap_or_default();
                        [host, format!(":{}", self.port).as_bytes()].concat()
                    }
                });
                set.set(AUTHORITY, b":authority", &authority);
            }
            for (key, value) in entries(cookies.as_ref()) {
                let Some(key) = key.filter(|_| !value.is_null()) else {
                    continue;
                };
                let value = value.string();
                let encoded =
                    swoole_rs_phpclients::encode_request_cookie(key, value.bytes(), &EXCEPTION)?;
                set.add(b"cookie", &[key, b"=", encoded.bytes()]);
            }
            // Header and cookie conversions can open a stream or replace the connection.
            // Recheck before advancing the encoder on a request we may refuse.
            if !swoole_rs_zend::host::exception().is_null()
                || self.socket() != Some(socket)
                || !socket.is_connected()
                || !self.can_open_stream()
                || !self.check_send_queue()
            {
                return None;
            }
            let mut frame = vec![0_u8; FRAME_HEADER];
            self.hpack.with_taken(|hpack| {
                if let Some((_, _, encoder)) = hpack.as_mut() {
                    encoder.encode(set.list(), &mut frame);
                }
            });
            Some(frame)
        })
    }

    /// `send_request`: the new stream's id, or 0.
    fn send_request(&self, request: Request<'_>) -> u32 {
        let Some(socket) = self.socket() else {
            return 0;
        };
        if !self.can_open_stream() {
            return 0;
        }
        // The class declares every field, so a request has its data.
        let Some(data) = request.property(Field::Data) else {
            return 0;
        };
        // `headers` becomes an array, and a form's type is added to it.
        // A nonempty array can encode to zero bytes. Encode it once before
        // advancing HPACK or deciding whether HEADERS should end the stream.
        let form = if data.array().is_some() {
            let Some(encoded) = encode_form(&data) else {
                return 0;
            };
            Some(encoded)
        } else {
            None
        };
        if let Some(props) = request.props() {
            props.edit_array(c"headers", |headers| {
                if form.is_some() {
                    headers
                        .insert_bytes(b"content-type", Some(b"application/x-www-form-urlencoded"));
                }
            });
        }
        let truthy = |field| request.property(field).is_some_and(|value| value.truthy());
        let pipeline = truthy(Field::Pipeline);
        let use_pipeline_read = truthy(Field::UsePipelineRead);
        let empty = match &form {
            Some(encoded) => encoded.bytes().is_empty(),
            None => data
                .bytes()
                .map_or_else(|| !data.truthy(), <[u8]>::is_empty),
        };
        let Some(mut frame) = self.build_header(request, socket) else {
            return 0;
        };
        let header_length = frame.len() - FRAME_HEADER;
        if header_length > self.remote.get().max_frame_size as usize {
            self.close();
            EXCEPTION.throw(c"HTTP/2 header block is too large", INVALID_PARAMS);
            return 0;
        }
        let flags = sw_rs_http2_stream_flags(pipeline, use_pipeline_read);
        // The id is taken before a send yields or the body's conversion runs PHP
        // code. Once sent, a stream ID cannot be reused even after a reset.
        let id = self.stream_id.get();
        self.stream_id.set(id + 2);
        let upload = Rc::new(Cell::new(Upload::Active));
        let head = request
            .property(Field::Method)
            .as_deref()
            .and_then(Value::bytes)
            .is_some_and(|method| method.eq_ignore_ascii_case(b"HEAD"));
        self.create_stream(id, flags, &upload, head);
        let header_flags = sw_rs_http2_headers_flags(empty, true, flags);
        let header = frame_header(FrameType::Headers, header_length, header_flags, id);
        if let Some(head) = frame.first_chunk_mut::<FRAME_HEADER>() {
            *head = header;
        }
        let flag = if flags & swoole_rs_http2::stream_flag::PIPELINE_REQUEST != 0 {
            0
        } else {
            FLAG_END_STREAM
        };
        let sent = self.send(&frame)
            && (empty || {
                let body = form.unwrap_or_else(|| data.string());
                self.socket() == Some(socket) && self.send_data(id, body.bytes(), flag, &upload)
            });
        if !sent && (pipeline || upload.get() != Upload::Answered) {
            if self.socket() == Some(socket) {
                self.streams.with_taken(|streams| streams.remove(&id));
            }
            return 0;
        }
        if !pipeline && self.socket() == Some(socket) {
            self.finish_request(id);
        }
        id
    }

    fn finish_request(&self, id: u32) {
        self.streams.with_taken(|streams| {
            if let Some(stream) = streams.get_mut(&id) {
                stream.flags = sw_rs_http2_stream_update(stream.flags, true, false);
                if stream.response.is_none() {
                    streams.remove(&id);
                }
            }
        });
        self.finish_drain();
    }

    fn finish_response(streams: &mut Streams, id: u32) {
        if let Some(stream) = streams.get_mut(&id) {
            if stream.flags & swoole_rs_http2::stream_flag::REQUEST_END != 0 {
                streams.remove(&id);
            } else {
                stream.response = None;
                stream.buffer = None;
                stream.gzip = None;
            }
        }
    }

    fn create_stream(&self, id: u32, flags: u32, upload: &Rc<Cell<Upload>>, head: bool) {
        let stream = Stream {
            upload: Rc::downgrade(upload),
            response_bytes: 0,
            bodyless: head,
            flags,
            received_headers: false,
            buffer: Some(BoundedBytes::new(self.decoded_body_limit.get(), 0)),
            gzip: None,
            response: Some(Response::new(id)),
            remote_window: i64::from(self.remote.get().init_window_size),
            local_window: self.local.init_window_size,
        };
        let replaced = self
            .streams
            .with_taken(|streams| streams.insert(id, stream));
        drop(replaced);
    }

    /// `write_data`: more of a pipeline request's body.
    fn write_data(&self, id: u32, data: Option<&Value>, end: bool) -> bool {
        let socket = self.socket();
        let flags = self
            .streams
            .with_taken(|streams| streams.get(&id).map(|stream| stream.flags));
        if !sw_rs_http2_write_allowed(flags.is_some(), flags.unwrap_or(0)) {
            let message = format!("unable to found active pipeline stream#{id}");
            self.update_error(libc::EINVAL, message.as_bytes());
            return false;
        }
        if !self.check_send_queue() {
            return false;
        }
        let flag = if end { FLAG_END_STREAM } else { 0 };
        let Some(data) = data else {
            return false;
        };
        let body = if data.array().is_some() {
            let Some(encoded) = encode_form(data) else {
                return false;
            };
            encoded
        } else {
            data.string()
        };
        if self.socket() != socket {
            return false;
        }
        let upload = Rc::new(Cell::new(Upload::Active));
        if !self.streams.with_taken(|streams| {
            let Some(stream) = streams.get_mut(&id) else {
                return false;
            };
            if stream.upload.upgrade().is_some() {
                return false;
            }
            stream.upload = Rc::downgrade(&upload);
            true
        }) {
            self.update_error(libc::EBUSY, b"stream already has a writer");
            return false;
        }
        if !self.send_data(id, body.bytes(), flag, &upload) {
            return false;
        }
        if end && self.socket() == socket {
            self.finish_request(id);
        }
        true
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the recv/read PHP timeout may explicitly request an indefinite wait"
    )]
    fn recv(&self, call: &Call, timeout: f64, pipeline_read: bool) {
        if let Some((response, _)) = self.pending.with_taken(Queue::pop_front) {
            return call.set_owned(response);
        }
        if (self.socket().is_none() && self.preserve_error.get()) || !self.is_available() {
            return call.set_bool(false);
        }
        let Some(socket) = self.socket() else {
            return call.set_bool(false);
        };
        let deadline = Deadline::from_timeout(if timeout == 0.0 {
            socket.timeout(TimeoutKind::READ)
        } else {
            timeout
        });
        loop {
            match self.receive_frame(socket, deadline, pipeline_read, None) {
                Frame::Continue => {}
                Frame::Ready(response, _) => return call.set_owned(response),
                Frame::Fail => return call.set_bool(false),
            }
        }
    }

    /// Uploads may have to process peer frames while waiting for credit.
    /// Give other readers a turn after each frame, including control frames.
    fn receive_frame(
        &self,
        socket: Co,
        deadline: Deadline,
        pipeline: bool,
        upload: Option<u32>,
    ) -> Frame {
        let Some(lock) = self.reader.queue() else {
            return Frame::Fail;
        };
        if let Err(((), error)) = lock.clone().push((), deadline) {
            let code = if error == swoole_rs_corebase::coroutine::chan::ERROR_CANCELED {
                libc::ECANCELED
            } else {
                libc::ETIMEDOUT
            };
            self.update_error(code, strerror(code).as_bytes());
            return Frame::Fail;
        }
        let frame = self.read_locked(socket, deadline, pipeline, upload);
        _ = lock.pop(deadline);
        frame
    }

    fn read_locked(
        &self,
        socket: Co,
        deadline: Deadline,
        pipeline: bool,
        upload: Option<u32>,
    ) -> Frame {
        // Another reader may have satisfied this wait while we queued.
        if let Some(id) = upload {
            if self.credit(id) != Some(0) {
                return Frame::Continue;
            }
        } else if let Some((response, bytes)) = self.pending.with_taken(Queue::pop_front) {
            return Frame::Ready(response, bytes);
        }
        if self.socket() != Some(socket) {
            return Frame::Fail;
        }
        let timeout = deadline.remaining().map_or(-1.0, |time| time.as_secs_f64());
        if timeout == 0.0 {
            self.update_error(libc::ETIMEDOUT, strerror(libc::ETIMEDOUT).as_bytes());
            return Frame::Fail;
        }
        let packet = try_recv_packet(socket, timeout);
        let Ok(received @ 1..) = packet else {
            if socket.with_network(|net| net.read(SocketFields::close_deferred)) == Some(true) {
                // The closing coroutine owns cancellation and descriptor release.
                self.conn.props(|props| props.bool(c"connected", false));
            } else if self.socket() == Some(socket) {
                self.io_error(socket);
                if packet == Ok(0) && socket.err_code() == 0 {
                    self.close();
                }
            }
            return Frame::Fail;
        };
        let budget = if upload.is_some() {
            self.buffer_limit
                .get()
                .saturating_sub(self.buffered_bytes())
        } else {
            usize::MAX
        };
        let frame = self.parse_frame(socket, received, pipeline, budget);
        let frame = if upload.is_some() && !matches!(frame, Frame::Fail) {
            self.buffer_response(frame)
        } else {
            frame
        };
        self.finish_drain();
        frame
    }

    fn buffered_bytes(&self) -> usize {
        let queued = self.pending.with_taken(|queue| {
            queue
                .iter()
                .fold(0usize, |sum, (_, size)| sum.saturating_add(*size))
        });
        self.streams.with_taken(|streams| {
            streams.values().fold(queued, |sum, stream| {
                sum.saturating_add(stream.response_bytes)
            })
        })
    }

    fn buffer_response(&self, frame: Frame) -> Frame {
        let bytes = self.buffered_bytes();
        let full = match frame {
            Frame::Ready(response, size) => self.pending.with_taken(|queue| {
                if queue.len() >= RESPONSE_QUEUE_LIMIT
                    || bytes.saturating_add(size) > self.buffer_limit.get()
                {
                    true
                } else {
                    queue.push_back((response, size));
                    false
                }
            }),
            _ => bytes > self.buffer_limit.get(),
        };
        if full {
            return self.buffer_full();
        }
        Frame::Continue
    }

    fn buffer_full(&self) -> Frame {
        self.preserve_error.set(true);
        self.close();
        self.update_error(
            libc::ENOBUFS,
            b"HTTP/2 response buffering limit reached during upload",
        );
        Frame::Fail
    }

    fn finish_drain(&self) {
        if self.draining.get().is_some()
            && self.socket().is_some()
            && self.streams.with_taken(|streams| streams.is_empty())
        {
            self.close();
        }
    }

    fn reset(&self, id: u32, code: u32, refused: bool) -> Frame {
        let Some(stream) = self.streams.with_taken(|streams| streams.remove(&id)) else {
            return Frame::Continue;
        };
        if let Some(upload) = stream.upload.upgrade() {
            upload.set(if refused {
                Upload::Refused
            } else if code == 0 && stream.response.is_none() {
                Upload::Answered
            } else {
                Upload::Reset
            });
        }
        let Some(response) = stream.response else {
            return Frame::Continue;
        };
        if let Some(props) = response.props() {
            props.own().long(c"statusCode", SERVER_RESET);
            props.own().long(c"errCode", i64::from(code));
        }
        Frame::Ready(response.zval, stream.response_bytes)
    }

    fn goaway(&self, socket: Co, last: u32, code: u32, debug: &[u8]) -> Frame {
        let last = self
            .draining
            .get()
            .map_or(last, |previous| previous.min(last));
        self.preserve_error.set(true);
        self.conn.props(|props| {
            props.long(c"errCode", i64::from(code));
            props.bytes(c"errMsg", debug);
            props.long(c"serverLastStreamId", i64::from(last));
        });
        if code != 0 {
            self.close();
            return Frame::Fail;
        }
        let first = self.draining.replace(Some(last)).is_none();
        let mut refused = self.streams.with_taken(|streams| {
            streams
                .keys()
                .copied()
                .filter(|id| *id > last)
                .collect::<Vec<_>>()
        });
        // As in receive_goaway, each refused stream gets its own result,
        // even when the upload response queue has reached its limit.
        refused.sort_unstable();
        for id in refused {
            if let Frame::Ready(response, size) = self.reset(id, error_code::REFUSED_STREAM, true) {
                self.pending
                    .with_taken(|queue| queue.push_back((response, size)));
            }
        }
        if first && self.streams.with_taken(|streams| !streams.is_empty()) {
            let conn = Rc::downgrade(&self.conn);
            let max = f64::from(swoole_rs_corebase::constants::SW_SOCKET_DEFAULT_READ_TIMEOUT);
            let deadline = Deadline::of_read(socket.timeout(TimeoutKind::READ).min(max));
            self.drain_timer.set(deadline.add_fn(move || {
                let Some(this) = conn.upgrade().and_then(|conn| conn.this()) else {
                    return;
                };
                let Some(client) = this.custom::<Data>().and_then(|data| data.client.get()) else {
                    return;
                };
                client.drain_timer.take();
                if client.socket() == Some(socket) {
                    client.update_error(libc::ETIMEDOUT, strerror(libc::ETIMEDOUT).as_bytes());
                    client.close();
                }
            }));
        }
        Frame::Continue
    }

    fn apply_credit(&self, id: u32, payload: &[u8]) -> Result<Payload, FrameReadError> {
        let credit = swoole_rs_http2::window_increment(payload)
            .map_err(|_| FrameReadError::InvalidLength(b"invalid WINDOW_UPDATE length"))?
            & MAX_WINDOW;
        Ok(if id == 0 {
            if credit == 0 {
                return Err(FrameReadError::Protocol(b"zero connection WINDOW_UPDATE"));
            }
            let next = self.remote_window.get() + credit;
            if next > MAX_WINDOW {
                return Err(FrameReadError::Flow);
            }
            self.remote_window.set(next);
            Payload::Unread
        } else {
            self.streams.with_taken(|streams| {
                let Some(stream) = streams.get_mut(&id) else {
                    return Payload::Unread;
                };
                stream.remote_window += i64::from(credit);
                if credit == 0 {
                    Payload::Reject(id, error_code::PROTOCOL_ERROR)
                } else if stream.remote_window > i64::from(MAX_WINDOW) {
                    Payload::Reject(id, error_code::FLOW_CONTROL_ERROR)
                } else {
                    Payload::Unread
                }
            })
        })
    }

    /// What the frame at the front of `packet` holds, with everything its
    /// payload is needed for done: the read buffer is on loan to the caller, so
    /// nothing here yields or runs PHP code.
    fn read_frame(
        &self,
        packet: &[u8],
        budget: usize,
    ) -> Result<(Http2FrameFacts, Payload), FrameReadError> {
        let (mut facts, payload) = decode_packet(packet, self.last_stream_id.get(), true)
            .map_err(|_| FrameReadError::Short)?;
        let id = facts.stream_id;
        let continuation = self.continuation.get();
        let continued = facts.action == FrameAction::Continuation;
        if continued != continuation.is_some()
            || continuation.is_some_and(|block| block.stream_id != id)
        {
            return Err(FrameReadError::Protocol(
                b"invalid CONTINUATION frame sequence",
            ));
        }
        let idle = id == 0
            || if id & 1 == 1 {
                id >= self.stream_id.get()
            } else {
                id > self.last_promised.get()
            };
        let known = || {
            self.streams
                .with_taken(|streams| streams.get(&id).is_some_and(|s| s.response.is_some()))
        };
        let read = match facts.action {
            FrameAction::SettingsAck => {
                if !payload.is_empty() {
                    return Err(FrameReadError::InvalidLength(
                        b"invalid SETTINGS acknowledgment",
                    ));
                }
                if !self.acknowledged.replace(true) {
                    self.hpack.with_taken(|hpack| {
                        if let Some((decoder, _, _)) = hpack.as_ref() {
                            decoder.set_table_size(self.local.header_table_size);
                        }
                    });
                }
                Payload::Unread
            }
            FrameAction::Settings => {
                let (entries, &[]) = payload.as_chunks::<{ swoole_rs_http2::SETTING_BYTES }>()
                else {
                    return Err(FrameReadError::Short);
                };
                for entry in entries {
                    let (key, number) = swoole_rs_http2::sw_rs_http2_unpack_setting(entry);
                    if key == setting_id::MAX_FRAME_SIZE && send_frame_size(number) != number {
                        return Err(FrameReadError::InvalidMaxFrameSize(number));
                    }
                    self.apply_remote_setting(key, number)?;
                }
                Payload::Unread
            }
            FrameAction::WindowUpdate => self.apply_credit(id, payload)?,
            FrameAction::Reset => {
                Payload::Reset(u32::from_be_bytes(payload.try_into().map_err(|_| {
                    FrameReadError::InvalidLength(b"invalid RST_STREAM length")
                })?))
            }
            // RFC 9113 6.7: the ACK echoes the PING's eight payload bytes; any
            // other length is a FRAME_SIZE_ERROR.
            FrameAction::PingReply | FrameAction::PingAck => Payload::Ping(
                swoole_rs_http2::ping_payload(payload)
                    .map_err(|_| FrameReadError::InvalidLength(b"invalid PING frame length"))?,
            ),
            FrameAction::Goaway => {
                const SHORT_GOAWAY: FrameReadError =
                    FrameReadError::InvalidLength(b"invalid GOAWAY frame length");
                let (last, rest) = payload.split_first_chunk().ok_or(SHORT_GOAWAY)?;
                let (code, debug) = rest.split_first_chunk().ok_or(SHORT_GOAWAY)?;
                if id != 0 {
                    return Err(FrameReadError::Protocol(b"invalid GOAWAY stream ID"));
                }
                Payload::Goaway {
                    server_last: u32::from_be_bytes(*last) & MAX_WINDOW,
                    code: u32::from_be_bytes(*code),
                    debug: debug.to_vec(),
                }
            }
            FrameAction::Headers | FrameAction::Continuation | FrameAction::IgnorePush => {
                let push = facts.action == FrameAction::IgnorePush;
                if idle
                    || (push
                        && (id & 1 == 0
                            || !known()
                            || (self.acknowledged.get() && self.local.enable_push == 0)))
                {
                    return Err(FrameReadError::Protocol(b"invalid HTTP/2 headers stream"));
                }
                let mut promised = None;
                let mut block = continuation.unwrap_or_else(|| HeaderBlock {
                    stream_id: id,
                    end_stream: if push {
                        0
                    } else {
                        facts.flags & FLAG_END_STREAM
                    },
                    discard: push || !known(),
                    trailing: self.streams.with_taken(|streams| {
                        streams
                            .get(&id)
                            .is_some_and(|stream| stream.received_headers)
                    }),
                });
                let mut fragment = payload;
                if !continued {
                    fragment = unpadded(fragment, facts.flags)
                        .ok_or(FrameReadError::Protocol(b"invalid HEADERS frame padding"))?;
                    if push {
                        let (bytes, rest) = fragment
                            .split_first_chunk()
                            .ok_or(FrameReadError::InvalidLength(b"short PUSH_PROMISE"))?;
                        let stream = u32::from_be_bytes(*bytes) & MAX_WINDOW;
                        if stream & 1 != 0 || stream <= self.last_promised.get() {
                            return Err(FrameReadError::Protocol(b"invalid promised stream"));
                        }
                        self.last_promised.set(stream);
                        promised = Some(stream);
                        fragment = rest;
                    } else if facts.flags & FLAG_PRIORITY != 0 {
                        fragment = fragment.get(5..).ok_or(FrameReadError::InvalidLength(
                            b"invalid HEADERS frame length",
                        ))?;
                    }
                }
                let last = facts.flags & swoole_rs_http2::frame_flag::END_HEADERS != 0;
                if block.discard || !known() {
                    self.discard_headers(fragment, last)?;
                } else if let Some(error) = self.parse_header(&mut block, fragment, last) {
                    return Err(error);
                }
                self.continuation.set((!last).then_some(block));
                facts.action = FrameAction::Headers;
                facts.flags = block.end_stream;
                promised.map_or(Payload::Headers, |stream| Payload::Reject(stream, CANCEL))
            }
            FrameAction::Data if idle => {
                return Err(FrameReadError::Protocol(b"DATA on idle stream"));
            }
            FrameAction::Data => Payload::Data(
                payload.len(),
                self.streams.with_taken(|streams| {
                    self.buffer_stream(streams, id, facts.flags, payload, budget)
                })?,
            ),
            FrameAction::Other => Payload::Unread,
        };
        if facts.publish_last_id {
            self.last_stream_id.set(id);
        }
        Ok((facts, read))
    }

    /// The frame in the `received` bytes `recv_packet` left in the read buffer.
    fn parse_frame(
        &self,
        socket: Co,
        received: usize,
        pipeline_read: bool,
        budget: usize,
    ) -> Frame {
        // The packet `recv_packet` just returned starts the read buffer. It is
        // read under the buffer's loan; what sends or runs PHP code comes after.
        let read = socket.with_buffer(false, |buffer| {
            let buffered = buffer.view();
            self.read_frame(
                buffered.get(..received).ok_or(FrameReadError::Short)?,
                budget,
            )
        });
        let (facts, read) = match read {
            Ok(frame) => frame,
            Err(error) => {
                let invalid_value;
                let (code, message): (u32, &[u8]) = match error {
                    FrameReadError::Short => (error_code::FRAME_SIZE_ERROR, b"short HTTP/2 frame"),
                    FrameReadError::Protocol(message) => (error_code::PROTOCOL_ERROR, message),
                    FrameReadError::InvalidLength(message) => {
                        (error_code::FRAME_SIZE_ERROR, message)
                    }
                    FrameReadError::Compression => {
                        (COMPRESSION_ERROR, b"invalid HPACK header block")
                    }
                    FrameReadError::Flow => (
                        error_code::FLOW_CONTROL_ERROR,
                        b"invalid HTTP/2 flow control window",
                    ),
                    FrameReadError::InvalidMaxFrameSize(value) => {
                        invalid_value = format!("invalid SETTINGS_MAX_FRAME_SIZE value {value}");
                        (error_code::PROTOCOL_ERROR, invalid_value.as_bytes())
                    }
                };
                if !socket.has_bound(Events::WRITE) {
                    let _guard_timeout =
                        swoole_rs_hooks::TimeoutScope::new(socket, 0.1, TimeoutKind::WRITE);
                    self.send_goaway(i64::from(code), message);
                }
                if self.socket() == Some(socket) {
                    self.close();
                }
                self.update_error(code.cast_signed(), message);
                return Frame::Fail;
            }
        };
        let id = facts.stream_id;
        if let Payload::Reject(stream, code) = read {
            _ = self.reset(stream, code, false);
            let mut frame = frame_header(FrameType::RstStream, 4, 0, stream).to_vec();
            frame.extend_from_slice(&code.to_be_bytes());
            return if self.send(&frame) {
                Frame::Continue
            } else {
                Frame::Fail
            };
        }
        match facts.action {
            FrameAction::SettingsAck
            | FrameAction::PingAck
            | FrameAction::IgnorePush
            | FrameAction::WindowUpdate => {
                return Frame::Continue;
            }
            FrameAction::Settings => {
                if !self.send(&frame_header(FrameType::Settings, 0, FLAG_ACK, id)) {
                    return Frame::Fail;
                }
                return Frame::Continue;
            }
            FrameAction::PingReply => {
                let Payload::Ping(echo) = read else {
                    return Frame::Fail;
                };
                let mut frame = frame_header(FrameType::Ping, PING_PAYLOAD, FLAG_ACK, id).to_vec();
                frame.extend_from_slice(&echo);
                return if self.send(&frame) {
                    Frame::Continue
                } else {
                    Frame::Fail
                };
            }
            _ => {}
        }
        match read {
            Payload::Goaway {
                server_last,
                code,
                debug,
            } => return self.goaway(socket, server_last, code, &debug),
            Payload::Reset(code) => return self.reset(id, code, false),
            Payload::Headers if self.continuation.get().is_some() => return Frame::Continue,
            Payload::Data(length, buffered) => {
                if let Err(frame) = self.open_windows(id, length, buffered) {
                    return frame;
                }
                if let Buffered::Limit(limit, _) = buffered {
                    if facts.flags & FLAG_END_STREAM != 0 {
                        self.streams
                            .with_taken(|streams| Self::finish_response(streams, id));
                    }
                    self.update_error(
                        swoole_rs_error::ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE as c_int,
                        format!("decoded response exceeds {limit} bytes").as_bytes(),
                    );
                    return Frame::Fail;
                }
            }
            _ => {}
        }
        if facts.flags & FLAG_END_STREAM != 0
            && self.streams.with_taken(|streams| {
                streams.get(&id).is_some_and(|stream| {
                    !stream.bodyless && stream.gzip.as_ref().is_some_and(|gzip| !gzip.finished())
                })
            })
        {
            return self.invalid_gzip();
        }
        let ready = self.streams.with_taken(|streams| {
            let stream = streams.get_mut(&id)?;
            let Some(buffer) = &mut stream.buffer else {
                if facts.flags & FLAG_END_STREAM != 0
                    && matches!(facts.action, FrameAction::Data | FrameAction::Headers)
                {
                    Self::finish_response(streams, id);
                }
                return None;
            };
            let plan = sw_rs_http2_response(facts.action, facts.flags, stream.flags, pipeline_read);
            if !plan.ready {
                return None;
            }
            // Only this client has seen the response so far: no user code runs
            // on these writes.
            let response = stream.response.take()?;
            let bytes = std::mem::take(&mut stream.response_bytes);
            if let Some(response) = response.props()
                && !buffer.as_ref().is_empty()
            {
                response.bytes(c"data", buffer.as_ref());
            }
            buffer.clear();
            // The return value takes the stream's response; a pipeline stream
            // goes on with a fresh one.
            if plan.end {
                Self::finish_response(streams, id);
            } else {
                if let Some(props) = response.props() {
                    props.bool(c"pipeline", true);
                }
                stream.response = Some(Response::new(id));
            }
            Some(Frame::Ready(response.zval, bytes))
        });
        ready.unwrap_or(Frame::Continue)
    }

    fn invalid_gzip(&self) -> Frame {
        self.close();
        self.update_error(
            swoole_rs_error::ErrorCode::SW_ERROR_HTTP_INVALID_PROTOCOL as c_int,
            b"invalid gzip response",
        );
        Frame::Fail
    }

    fn apply_remote_setting(&self, key: u16, number: u32) -> Result<(), FrameReadError> {
        let mut remote = self.remote.get();
        if key == setting_id::INIT_WINDOW_SIZE {
            if number > MAX_WINDOW {
                return Err(FrameReadError::Flow);
            }
            let delta = i64::from(number) - i64::from(remote.init_window_size);
            self.streams.with_taken(|streams| {
                for stream in streams.values_mut() {
                    stream.remote_window += delta;
                    if stream.remote_window > i64::from(MAX_WINDOW) {
                        return Err(FrameReadError::Flow);
                    }
                }
                Ok(())
            })?;
        }
        let old = match key {
            setting_id::HEADER_TABLE_SIZE => remote.header_table_size,
            setting_id::MAX_HEADER_LIST_SIZE => remote.max_header_list_size,
            _ => 0,
        };
        let plan = sw_rs_http2_setting_plan(u32::from(key), number, old, false, false);
        if plan.set_value {
            let field = match plan.field {
                0 => &mut remote.header_table_size,
                1 => &mut remote.enable_push,
                2 => &mut remote.max_concurrent_streams,
                3 => &mut remote.init_window_size,
                4 => &mut remote.max_frame_size,
                _ => &mut remote.max_header_list_size,
            };
            *field = number;
            self.remote.set(remote);
        }

        if plan.change_deflater {
            self.hpack.with_taken(|hpack| {
                if let Some((_, _, encoder)) = hpack.as_mut() {
                    encoder.set_table_size(number);
                }
            });
        }
        Ok(())
    }

    /// Charge the full DATA payload to the receive window and append its unpadded body.
    fn buffer_stream(
        &self,
        streams: &mut Streams,
        id: u32,
        flags: u32,
        payload: &[u8],
        budget: usize,
    ) -> Result<Buffered, FrameReadError> {
        let payload_len = payload.len();
        let payload = unpadded(payload, flags)
            .ok_or(FrameReadError::Protocol(b"invalid DATA frame padding"))?;
        let length = u32::try_from(payload_len).map_err(|_| FrameReadError::Flow)?;
        if length > self.local_window.get() {
            return Err(FrameReadError::Flow);
        }
        let Some(stream) = streams
            .get_mut(&id)
            .filter(|stream| stream.response.is_some())
        else {
            return Ok(Buffered::Nothing);
        };
        stream.flags = sw_rs_http2_stream_update(stream.flags, flags & FLAG_END_STREAM != 0, true);
        if length > stream.local_window {
            return Ok(Buffered::ExceededWindow);
        }
        if length == 0 {
            return Ok(Buffered::Nothing);
        }
        stream.local_window -= length;
        let credit = receive_window(stream.local_window, self.local.init_window_size);
        if payload.is_empty() {
            return Ok(Buffered::Window(credit));
        }
        if let Some(buffer) = &mut stream.buffer {
            let bytes = match &mut stream.gzip {
                Some(gzip) => gzip.decode_with_limit(payload, budget),
                None if payload.len() > budget => return Ok(Buffered::UploadLimit),
                None => Ok(payload),
            };
            match bytes.and_then(|bytes| {
                stream.response_bytes = stream.response_bytes.saturating_add(bytes.len());
                buffer.append(bytes).map_err(DecodeError::Limit)
            }) {
                Ok(()) => {}
                Err(DecodeError::Limit(limit)) if limit == budget => {
                    return Ok(Buffered::UploadLimit);
                }
                Err(DecodeError::Limit(limit)) => {
                    stream.buffer = None;
                    stream.gzip = None;
                    return Ok(Buffered::Limit(limit, credit));
                }
                Err(DecodeError::Codec(_)) => return Ok(Buffered::Failed),
            }
        }
        Ok(Buffered::Window(credit))
    }

    /// The window updates a buffered DATA frame of `length` bytes calls for.
    fn open_windows(&self, id: u32, length: usize, buffered: Buffered) -> Result<(), Frame> {
        let initial = self.local.init_window_size;
        let stream_window = match buffered {
            Buffered::Nothing => Http2WindowPlan {
                value: 0,
                increment: 0,
            },
            Buffered::ExceededWindow => {
                self.close();
                self.update_error(
                    error_code::FLOW_CONTROL_ERROR.cast_signed(),
                    b"response DATA exceeded receive window",
                );
                return Err(Frame::Fail);
            }
            Buffered::Failed => return Err(self.invalid_gzip()),
            Buffered::UploadLimit => return Err(self.buffer_full()),
            Buffered::Window(window) | Buffered::Limit(_, window) => window,
        };
        let target = initial.max(swoole_rs_http2::INITIAL_CONNECTION_WINDOW);
        let connection = receive_window(
            self.local_window.get() - u32::try_from(length).map_err(|_| Frame::Fail)?,
            target,
        );
        self.local_window.set(connection.value);
        if connection.increment != 0 {
            if !self.send_window_update(0, connection.increment) {
                return Err(Frame::Fail);
            }
            self.local_window.set(target);
        }
        if stream_window.increment != 0 {
            if !self.send_window_update(id, stream_window.increment) {
                return Err(Frame::Fail);
            }
            self.streams.with_taken(|streams| {
                if let Some(stream) = streams.get_mut(&id) {
                    stream.local_window = initial;
                }
            });
        }
        Ok(())
    }

    /// Headers on closed streams still mutate the connection's HPACK table.
    fn discard_headers(&self, mut input: &[u8], last: bool) -> Result<(), FrameReadError> {
        self.hpack.with_taken(|hpack| {
            let (decoder, field, _) = hpack.as_mut().ok_or(FrameReadError::Compression)?;
            loop {
                let step = decoder
                    .decode(input, last, field)
                    .map_err(|_| FrameReadError::Compression)?;
                input = input.get(step.read..).ok_or(FrameReadError::Compression)?;
                if step.done {
                    decoder.end_headers();
                    return Ok(());
                }
                if !last && input.is_empty() {
                    return Ok(());
                }
            }
        })
    }

    /// HPACK-decode a HEADERS block onto the stream's response.
    /// Its failure is the caller's to report.
    fn parse_header(
        &self,
        block: &mut HeaderBlock,
        input: &[u8],
        last: bool,
    ) -> Option<FrameReadError> {
        let response = self.streams.with_taken(|streams| {
            streams
                .get(&block.stream_id)
                .and_then(|stream| stream.response.as_ref())
                .map(|response| response.zval.copy())
        })?;
        let props = response.props(Some(&RESPONSE))?;
        props
            .edit_array(c"headers", |headers| {
                props.edit_array(c"cookies", |cookies| {
                    props.edit_array(c"set_cookie_headers", |set_cookie_headers| {
                        self.hpack.with_taken(|hpack| {
                            let (decoder, field, _) = hpack.as_mut()?;
                            self.decode_block(
                                (decoder, field),
                                block,
                                (input, last),
                                props,
                                (headers, cookies, set_cookie_headers),
                            )
                        })
                    })
                })
            })
            .flatten()
            .flatten()
            .flatten()
    }

    fn decode_block(
        &self,
        (decoder, field): (&Decoder, &mut hpack::Field),
        block: &mut HeaderBlock,
        (mut input, last): (&[u8], bool),
        props: Props<'_>,
        (headers, cookies, set_cookie_headers): (&mut ArrayMut, &mut ArrayMut, &mut ArrayMut),
    ) -> Option<FrameReadError> {
        loop {
            let Ok(step) = decoder.decode(input, last, field) else {
                break Some(FrameReadError::Compression);
            };
            let Some(rest) = input.get(step.read..) else {
                break Some(FrameReadError::Compression);
            };
            input = rest;
            if let Some((name, text)) = step.header {
                self.streams.with_taken(|streams| {
                    if let Some(stream) = streams.get_mut(&block.stream_id) {
                        stream.response_bytes = stream
                            .response_bytes
                            .saturating_add(name.len() + text.len() + 32);
                    }
                });
                let kind = header_kind(HeaderRole::Response, name);
                if name.first() == Some(&b':') {
                    if kind == HeaderKind::Status {
                        let Some(status) = swoole_rs_http2::parse_status_code(text) else {
                            return Some(FrameReadError::Protocol(
                                b"invalid HTTP/2 response status",
                            ));
                        };
                        props.own().long(c"statusCode", i64::from(status));
                        block.trailing = false;
                        self.streams.with_taken(|streams| {
                            if let Some(stream) = streams.get_mut(&block.stream_id) {
                                stream.received_headers = true;
                                stream.bodyless |= matches!(status, 204 | 304);
                            }
                        });
                    }
                } else {
                    if !block.trailing
                        && kind == HeaderKind::ContentEncoding
                        && media_kind(text) == Media::Gzip
                    {
                        self.streams.with_taken(|streams| {
                            if let Some(stream) = streams.get_mut(&block.stream_id)
                                && let Some(buffer) = &stream.buffer
                            {
                                stream
                                    .gzip
                                    .get_or_insert_with(|| Inflate::gzip_only(buffer.limit()));
                            }
                        });
                    } else if kind == HeaderKind::SetCookie {
                        swoole_rs_phpclients::parse_set_cookies(text, cookies, set_cookie_headers);
                    }
                    headers.insert_bytes(name, Some(text));
                    if block.trailing {
                        props.edit_array(c"trailers", |trailers| {
                            trailers.insert_bytes(name, Some(text));
                        });
                    }
                }
            }
            if step.done {
                decoder.end_headers();
                break None;
            }
            if !last && input.is_empty() {
                break None;
            }
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if self.socket().is_some() {
            self.close();
        }
        self.reap();
        self.streams.get_mut().clear();
        // Emptied first, as the close hook does, in case releasing it runs the hook.
        let zsocket = self.conn.zsocket.take();
        drop(zsocket);
    }
}

/// `php_swoole_error(E_WARNING, "%s", message)`.
fn warn(message: &CStr) {
    use swoole_rs_phpruntime::{Report, report};
    swoole_rs_zend::bailout::defer(report(Report::Swoole, swoole_rs_zend::E_WARNING, message));
}

/// `rust_fold_header`: at most 33 bytes, lowercased.
fn fold(bytes: &[u8]) -> ([u8; 33], usize) {
    let mut folded = [0_u8; 33];
    let n = bytes.len().min(folded.len());
    for (slot, byte) in folded.iter_mut().zip(bytes) {
        *slot = byte.to_ascii_lowercase();
    }
    (folded, n)
}

fn header_kind(role: HeaderRole, name: &[u8]) -> HeaderKind {
    let (folded, n) = fold(name);
    sw_rs_http2_header_plan(role, folded.get(..n).unwrap_or_default(), name.len(), false).kind
}

fn media_kind(value: &[u8]) -> Media {
    let (folded, n) = fold(value);
    sw_rs_http2_media_kind(folded.get(..n).unwrap_or_default())
}

/// Zend allocates no query string when every form field is omitted.
fn encode_form(data: &Value) -> Option<ZString> {
    let encoded = data.http_build_query();
    swoole_rs_zend::host::exception()
        .is_null()
        .then(|| encoded.unwrap_or_else(ZString::empty))
}

/// A table of no methods, as `register_object` takes one.
static NO_METHODS: swoole_rs_zend::arginfo::Methods<1> =
    swoole_rs_zend::arginfo::Methods::new([swoole_rs_zend::arginfo::END]);

/// `SW_REGISTER_LONG_CONSTANT`s of the frame types and error codes.
const CONSTANTS: [(&CStr, i64); 24] = [
    (c"SWOOLE_HTTP2_TYPE_DATA", 0),
    (c"SWOOLE_HTTP2_TYPE_HEADERS", 1),
    (c"SWOOLE_HTTP2_TYPE_PRIORITY", 2),
    (c"SWOOLE_HTTP2_TYPE_RST_STREAM", 3),
    (c"SWOOLE_HTTP2_TYPE_SETTINGS", 4),
    (c"SWOOLE_HTTP2_TYPE_PUSH_PROMISE", 5),
    (c"SWOOLE_HTTP2_TYPE_PING", 6),
    (c"SWOOLE_HTTP2_TYPE_GOAWAY", 7),
    (c"SWOOLE_HTTP2_TYPE_WINDOW_UPDATE", 8),
    (c"SWOOLE_HTTP2_TYPE_CONTINUATION", 9),
    (c"SWOOLE_HTTP2_ERROR_NO_ERROR", error_code::NO_ERROR as i64),
    (
        c"SWOOLE_HTTP2_ERROR_PROTOCOL_ERROR",
        error_code::PROTOCOL_ERROR as i64,
    ),
    (
        c"SWOOLE_HTTP2_ERROR_INTERNAL_ERROR",
        error_code::INTERNAL_ERROR as i64,
    ),
    (
        c"SWOOLE_HTTP2_ERROR_FLOW_CONTROL_ERROR",
        error_code::FLOW_CONTROL_ERROR as i64,
    ),
    (c"SWOOLE_HTTP2_ERROR_SETTINGS_TIMEOUT", 4),
    (c"SWOOLE_HTTP2_ERROR_STREAM_CLOSED", 5),
    (
        c"SWOOLE_HTTP2_ERROR_FRAME_SIZE_ERROR",
        error_code::FRAME_SIZE_ERROR as i64,
    ),
    (c"SWOOLE_HTTP2_ERROR_REFUSED_STREAM", 7),
    (c"SWOOLE_HTTP2_ERROR_CANCEL", 8),
    (c"SWOOLE_HTTP2_ERROR_COMPRESSION_ERROR", 9),
    (c"SWOOLE_HTTP2_ERROR_CONNECT_ERROR", 10),
    (c"SWOOLE_HTTP2_ERROR_ENHANCE_YOUR_CALM", 11),
    (c"SWOOLE_HTTP2_ERROR_INADEQUATE_SECURITY", 12),
    (c"SWOOLE_HTTP2_ERROR_HTTP_1_1_REQUIRED", 13),
];

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_http2_client_coro___construct, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client___construct, z::ZEND_ACC_PUBLIC;
        c"__destruct" => zim_swoole_http2_client_coro___destruct, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client___destruct, z::ZEND_ACC_PUBLIC;
        c"set" => zim_swoole_http2_client_coro_set, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_set, z::ZEND_ACC_PUBLIC;
        c"connect" => zim_swoole_http2_client_coro_connect, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_connect, z::ZEND_ACC_PUBLIC;
        c"stats" => zim_swoole_http2_client_coro_stats, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_stats, z::ZEND_ACC_PUBLIC;
        c"isStreamExist" => zim_swoole_http2_client_coro_isStreamExist, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_isStreamExist, z::ZEND_ACC_PUBLIC;
        c"send" => zim_swoole_http2_client_coro_send, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_send, z::ZEND_ACC_PUBLIC;
        c"write" => zim_swoole_http2_client_coro_write, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_write, z::ZEND_ACC_PUBLIC;
        c"recv" => zim_swoole_http2_client_coro_recv, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_recv, z::ZEND_ACC_PUBLIC;
        c"read" => zim_swoole_http2_client_coro_read, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_read, z::ZEND_ACC_PUBLIC;
        c"goaway" => zim_swoole_http2_client_coro_goaway, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_goaway, z::ZEND_ACC_PUBLIC;
        c"ping" => zim_swoole_http2_client_coro_ping, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_ping, z::ZEND_ACC_PUBLIC;
        c"close" => zim_swoole_http2_client_coro_close, &http2_client_coro::arginfo_class_Swoole_Coroutine_Http2_Client_close, z::ZEND_ACC_PUBLIC;
    ];
}

/// MINIT, as `php_swoole_http2_client_coro_minit` did.
pub fn client_minit(args: &swoole_rs_phpswoole::MinitArgs) {
    let minit = args.minit;
    if let Err(error) = register(minit, args.shortname) {
        error.defer();
    }
}

fn register(minit: &Minit, shortname: bool) -> Result<(), swoole_rs_zend::bailout::Bailout> {
    minit.register_object::<Data>(c"Swoole\\Coroutine\\Http2\\Client", METHODS.table(), 0);
    if shortname {
        minit.alias(&CLIENT, c"Co\\Http2\\Client")?;
    }
    let exception = minit.parent(swoole_rs_phpswoole::exception());
    minit.register_child(
        &EXCEPTION,
        c"Swoole\\Coroutine\\Http2\\Client\\Exception",
        swoole_rs_zend::arginfo::Table::NONE,
        exception,
        |_, _| {},
    );
    if shortname {
        minit.alias(&EXCEPTION, c"Co\\Http2\\Client\\Exception")?;
    }
    minit.register_object::<Plain<0>>(REQUEST_NAME, NO_METHODS.table(), 0);
    minit.register_object::<Plain<1>>(c"Swoole\\Http2\\Response", NO_METHODS.table(), 0);
    let public = ZEND_ACC_PUBLIC;
    minit.property_long(&CLIENT, c"errCode", 0, public);
    minit.property_string(&CLIENT, c"errMsg", c"", public);
    minit.property_long(&CLIENT, c"sock", -1, public);
    minit.property_long(&CLIENT, c"type", 0, public);
    minit.property_null(&CLIENT, c"setting", public);
    minit.property_null(&CLIENT, c"socket", public);
    minit.property_bool(&CLIENT, c"connected", false, public);
    minit.property_null(&CLIENT, c"host", public);
    minit.property_long(&CLIENT, c"port", 0, public);
    minit.property_bool(&CLIENT, c"ssl", false, public);
    minit.property_long(&CLIENT, c"serverLastStreamId", 0, public);
    minit.property_string(&REQUEST, c"path", c"/", public);
    minit.property_string(&REQUEST, c"method", c"GET", public);
    minit.property_null(&REQUEST, c"headers", public);
    minit.property_null(&REQUEST, c"cookies", public);
    minit.property_string(&REQUEST, c"data", c"", public);
    minit.property_bool(&REQUEST, c"pipeline", false, public);
    minit.property_bool(&REQUEST, c"usePipelineRead", false, public);
    for name in [c"streamId", c"errCode", c"statusCode"] {
        minit.property_long(&RESPONSE, name, 0, public);
    }
    minit.property_bool(&RESPONSE, c"pipeline", false, public);
    for name in [
        c"headers",
        c"trailers",
        c"set_cookie_headers",
        c"cookies",
        c"data",
    ] {
        minit.property_null(&RESPONSE, name, public);
    }
    for (name, number) in CONSTANTS {
        minit.long_constant(name, number);
    }
    Ok(())
}

/// `$this`'s client, none before its constructor.
fn this<'c>(call: &'c Call<'_>) -> Option<&'c Client> {
    call.custom::<Data>()?.client.get()
}

/// `http2_client_coro_get_client`: the constructed client; a fatal error if not.
fn client<'c>(call: &'c Call<'_>) -> Option<&'c Client> {
    let Some(client) = this(call) else {
        swoole_rs_zend::bailout::defer(swoole_rs_phpswoole::swoole_fatal_error(
            swoole_rs_error::ErrorCode::SW_ERROR_WRONG_OPERATION as c_int,
            c"must call constructor first",
        ));
        return None;
    };
    client.reap();
    Some(client)
}

/// `__construct(string $host, int $port = 80, bool $ssl = false)`.
fn construct(call: &Call) {
    let parsed = call.arity(1, 3).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.long(2, 80)?,
            call.bool(3, false)?,
        ))
    });
    let Ok((host, port, ssl)) = parsed else {
        return call.set_bool(false);
    };
    if this(call).is_some() {
        call.throw_constructed_twice();
        return call.set_bool(false);
    }
    if host.is_empty() {
        call.throw(&EXCEPTION, c"host is empty", INVALID_PARAMS);
        return call.set_bool(false);
    }
    if port != 0
        && !(1..=65535).contains(&port.c_cast::<i32>())
        && !swoole_rs_corebase::reactor::host_type(host)
            .socket_type
            .is_local()
    {
        call.throw(&EXCEPTION, c"The port is invalid", INVALID_PARAMS);
        return call.set_bool(false);
    }
    let Some(object) = call.this_value().and_then(Weak::of) else {
        return call.set_bool(false);
    };
    let client = Client::new(object, host, port, ssl);
    if let Some(props) = call.props(Some(&CLIENT)) {
        props.bytes(c"host", host);
        props.long(c"port", port);
        props.bool(c"ssl", ssl);
    }
    if let Some(data) = call.custom::<Data>()
        && data.client.set(client).is_err()
    {
        call.throw_constructed_twice();
    }
}

fn destruct(_call: &Call) {}

/// `set(array $settings): bool`.
fn set(call: &Call) {
    let Some(client) = client(call) else { return };
    let Ok(settings) = call.arity(1, 1).and_then(|()| call.array(1)) else {
        return call.set_bool(false);
    };
    if let Some(socket) = client.socket()
        && !apply(socket, settings, client)
    {
        swoole_rs_phpswoole::invalid_setting(c"failed to apply HTTP/2 client settings");
        return;
    }
    if let Some(props) = call.props(Some(&CLIENT)) {
        props.merge(c"setting", settings);
    }
    call.set_bool(true);
}

fn connect(call: &Call) {
    let Some(client) = client(call) else { return };
    let result = client.connect();
    call.set_bool(result);
}

fn close(call: &Call) {
    let Some(client) = client(call) else { return };
    client.pending.take();
    let result = client.close();
    call.set_bool(result);
}

/// `Swoole\Http2\Request` arguments. Outside this module a request's
/// `headers` and `cookies` are readable only held ([`Request::array`]).
mod request {
    use std::ffi::CStr;
    use swoole_rs_zend::{HeldArray, Owned, Props, Value};

    /// A `Swoole\Http2\Request` argument, live for the call.
    #[derive(Clone, Copy)]
    pub(super) struct Request<'a>(&'a Value);

    /// The request properties read in place: none is a header array.
    #[derive(Clone, Copy)]
    pub(super) enum Field {
        Method,
        Path,
        Data,
        Pipeline,
        UsePipelineRead,
    }

    /// The request's header arrays, which [`Request::array`] reads only held.
    #[derive(Clone, Copy)]
    pub(super) enum Held {
        Headers,
        Cookies,
    }

    impl<'a> Request<'a> {
        /// `object` holds an instance of the request class.
        pub(super) fn new(object: &'a Value) -> Self {
            Self(object)
        }

        /// Property writes, under the request class.
        pub(super) fn props(self) -> Option<Props<'a>> {
            self.0.props(Some(&super::REQUEST))
        }

        /// The slot of a property the request class declares.
        fn slot(self, name: &CStr) -> Option<Owned> {
            self.0.property(name)
        }

        pub(super) fn property(self, field: Field) -> Option<Owned> {
            self.slot(match field {
                Field::Method => c"method",
                Field::Path => c"path",
                Field::Data => c"data",
                Field::Pipeline => c"pipeline",
                Field::UsePipelineRead => c"usePipelineRead",
            })
        }

        /// `headers` or `cookies` with a reference of its own: converting a
        /// value may replace or unset the property while
        /// [`entries`] walks it.
        pub(super) fn array(self, which: Held) -> Option<HeldArray> {
            self.slot(match which {
                Held::Headers => c"headers",
                Held::Cookies => c"cookies",
            })?
            .into_held_array()
        }
    }
}

/// The name `Swoole\Http2\Request` is registered under.
const REQUEST_NAME: &CStr = c"Swoole\\Http2\\Request";

/// `Z_PARAM_OBJECT_OF_CLASS(.., Swoole\Http2\Request)` of the first argument.
fn request_arg<'c>(call: &'c Call<'_>) -> Option<Request<'c>> {
    let arg = call.value(1)?;
    if arg.instance_of(&REQUEST) {
        return Some(Request::new(arg));
    }
    call.wrong_class(1, REQUEST_NAME, arg);
    None
}

/// `send(Swoole\Http2\Request $request): int|false`.
fn send(call: &Call) {
    let Some(client) = client(call) else { return };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let Some(request) = call.arity(1, 1).ok().and_then(|()| request_arg(call)) else {
        return call.set_bool(false);
    };
    let _guard_socket = client.hold_socket();
    match client.send_request(request) {
        0 => call.set_bool(false),
        id => call.set_long(i64::from(id)),
    }
}

/// `recv(float $timeout = 0)` and `read(float $timeout = 0)`.
fn receive(call: &Call, pipeline_read: bool) {
    let Some(client) = client(call) else { return };
    let Ok(timeout) = call.arity(0, 1).and_then(|()| call.double(1, 0.0)) else {
        return call.set_bool(false);
    };
    // Closing can resume a writer that releases the connection’s socket reference.
    let _guard_socket = client.hold_socket();
    client.recv(call, timeout, pipeline_read);
}

fn recv(call: &Call) {
    receive(call, false);
}

fn read(call: &Call) {
    receive(call, true);
}

/// `write(int $streamId, mixed $data, bool $end = false): bool`.
fn write(call: &Call) {
    let Some(client) = client(call) else { return };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let parsed = call
        .arity(2, 3)
        .and_then(|()| Ok((call.long(1, 0)?, call.bool(3, false)?)));
    let Ok((id, end)) = parsed else {
        return call.set_bool(false);
    };
    if id < 0 {
        return call.set_bool(false);
    }
    let _guard_socket = client.hold_socket();
    let result = client.write_data(id.c_cast::<u32>(), call.value(2), end);
    call.set_bool(result);
}

fn ping(call: &Call) {
    let Some(client) = client(call) else { return };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let _guard_socket = client.hold_socket();
    let result = client.send_ping();
    call.set_bool(result);
}

/// `goaway(int $error_code = NO_ERROR, string $debug_data = ''): bool`.
fn goaway(call: &Call) {
    let Some(client) = client(call) else { return };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let parsed = call.arity(0, 2).and_then(|()| {
        Ok((
            call.long(1, i64::from(error_code::NO_ERROR))?,
            call.string(2, b"")?,
        ))
    });
    let Ok((code, debug)) = parsed else {
        return call.set_bool(false);
    };
    let _guard_socket = client.hold_socket();
    let result = client.send_goaway(code, debug);
    call.set_bool(result);
}

/// `isStreamExist(int $stream_id): bool`.
fn is_stream_exist(call: &Call) {
    let Ok(id) = call.arity(1, 1).and_then(|()| call.long(1, 0)) else {
        return call.set_bool(false);
    };
    if id < 0 {
        return call.set_bool(false);
    }
    let Some(client) = client(call) else { return };
    if client.socket().is_none() {
        return call.set_bool(false);
    }
    if id == 0 {
        return call.set_bool(true);
    }
    let exists = u32::try_from(id).is_ok_and(|id| {
        client
            .streams
            .with_taken(|streams| streams.contains_key(&id))
    });
    call.set_bool(exists);
}

fn settings_array(settings: &Http2Settings) -> Owned {
    let mut array = OwnedArray::default();
    for (name, number) in [
        (&b"header_table_size"[..], settings.header_table_size),
        (b"init_window_size", settings.init_window_size),
        (b"max_concurrent_streams", settings.max_concurrent_streams),
        (b"max_frame_size", settings.max_frame_size),
        (b"max_header_list_size", settings.max_header_list_size),
    ] {
        array.insert_long(name, i64::from(number));
    }
    array.into_owned()
}

/// `stats(string $key = ''): array|int`.
fn stats(call: &Call) {
    let Some(client) = client(call) else { return };
    let Ok(key) = call.arity(0, 1).and_then(|()| call.string(1, b"")) else {
        return call.set_bool(false);
    };
    let active =
        i64::try_from(client.streams.with_taken(|streams| streams.len())).unwrap_or(i64::MAX);
    let (stream_id, last_stream_id) = (client.stream_id.get(), client.last_stream_id.get());
    let remote = client.remote.get();
    if !key.is_empty() {
        match key {
            b"current_stream_id" => call.set_long(i64::from(stream_id)),
            b"last_stream_id" => call.set_long(i64::from(last_stream_id)),
            b"local_settings" => call.set_owned(settings_array(&client.local)),
            b"remote_settings" => call.set_owned(settings_array(&remote)),
            b"active_stream_num" => call.set_long(active),
            _ => {}
        }
        return;
    }
    let mut array = OwnedArray::default();
    array.insert_long(b"current_stream_id", i64::from(stream_id));
    array.insert_long(b"last_stream_id", i64::from(last_stream_id));
    array.insert(b"local_settings", settings_array(&client.local));
    array.insert(b"remote_settings", settings_array(&remote));
    array.insert_long(b"active_stream_num", active);
    call.set_owned(array.into_owned());
}

swoole_rs_zend::handlers! {
    zim_swoole_http2_client_coro___construct => construct;
    zim_swoole_http2_client_coro___destruct => destruct;
    zim_swoole_http2_client_coro_set => set;
    zim_swoole_http2_client_coro_connect => connect;
    zim_swoole_http2_client_coro_stats => stats;
    zim_swoole_http2_client_coro_isStreamExist => is_stream_exist;
    zim_swoole_http2_client_coro_send => send;
    zim_swoole_http2_client_coro_write => write;
    zim_swoole_http2_client_coro_recv => recv;
    zim_swoole_http2_client_coro_read => read;
    zim_swoole_http2_client_coro_ping => ping;
    zim_swoole_http2_client_coro_goaway => goaway;
    zim_swoole_http2_client_coro_close => close;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_lowercase_names_into_one_arena() {
        let mut set = Headers::default();
        set.add(b":method", &[b"GET"]);
        set.slots.push(None);
        set.add(b"X-Token", &[b"a", b"=", b"b"]);
        set.set(1, b":authority", b"host:8080");
        let list: Vec<_> = set.list().collect();
        assert_eq!(
            list,
            [
                (&b":method"[..], &b"GET"[..]),
                (b":authority", b"host:8080"),
                (b"x-token", b"a=b"),
            ],
            "the reserved slot set, names lowercased, values joined"
        );
        set.slots.push(None);
        assert_eq!(
            set.list().last(),
            Some((&b""[..], &b""[..])),
            "an unset slot"
        );
    }

    #[test]
    fn stream_ids_hash_apart() {
        let mut streams = Streams::<u32>::default();
        for id in (1..200).step_by(2) {
            streams.insert(id, id);
        }
        assert_eq!(streams.len(), 100, "distinct ids");
        assert!(streams.contains_key(&199), "lookup");
    }
}
