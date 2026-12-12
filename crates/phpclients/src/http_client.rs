//! Registration and state for `Swoole\Coroutine\Http\Client`, including connection reuse,
//! multipart requests, response parsing, decompression, downloads and WebSocket upgrades.
use crate::{
    http_native as native,
    http_request::{self as request, Compress},
    native::{Co, swoole_rs_php_error},
    net::nonnegative_file_argument,
    socket::Sock,
    websocket::{CLOSE_NORMAL, ClientWebSocket, FLAG_FIN, FLAGS_ALL, PushError},
};
use libc::c_int;
use std::{
    borrow::Cow,
    cell::{Cell, OnceCell},
    ffi::{CStr, CString},
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
};
use swoole_rs_corebase::CellExt;
use swoole_rs_corebase::buffer::BoundedBytes;
use swoole_rs_corebase::reactor::{Events, SocketFields, TimeoutKind};
use swoole_rs_corebase::{CCast, microtime};
use swoole_rs_http::llhttp::{self, Callbacks, EndOfInput, Flow, Parser};
use swoole_rs_http::status::{
    BAD_GATEWAY, NO_CONTENT, NOT_MODIFIED, SERVICE_UNAVAILABLE, SWITCHING_PROTOCOLS,
};
use swoole_rs_inflate::{DecodeError, Inflate, brotli, zstd};
use swoole_rs_phpstubs::http_client_coro;
use swoole_rs_phpswoole::{nonnegative_setting, setting_callable, setting_ok};
use swoole_rs_websocket::{ENCODED_KEY_LEN, KEY_LEN, Opcode};
use swoole_rs_zend::{
    Array, ArrayMut, Call, Class, Custom, CustomClass, Minit, Owned, OwnedArray, Props, Value,
    Weak, ZStr, ZString,
    bailout::{self, Bailout},
    host::callable::Callable,
    sys::ZEND_ACC_PUBLIC,
};
use swoole_rs_zend::{method_table, sys as z};

/// `swHttpErrorStatusCode`: the negative `statusCode` a failed request leaves.
#[derive(Clone, Copy)]
enum ErrorStatus {
    ConnectFailed = -1,
    RequestTimeout = -2,
    ServerReset = -3,
    SendFailed = -4,
}

impl ErrorStatus {
    const ALL: [(Self, &'static CStr); 4] = [
        (
            Self::ConnectFailed,
            c"SWOOLE_HTTP_CLIENT_ESTATUS_CONNECT_FAILED",
        ),
        (
            Self::RequestTimeout,
            c"SWOOLE_HTTP_CLIENT_ESTATUS_REQUEST_TIMEOUT",
        ),
        (
            Self::ServerReset,
            c"SWOOLE_HTTP_CLIENT_ESTATUS_SERVER_RESET",
        ),
        (Self::SendFailed, c"SWOOLE_HTTP_CLIENT_ESTATUS_SEND_FAILED"),
    ];

    const fn code(self) -> i64 {
        self as i64
    }
}
/// `SW_ERROR_*`.
const INVALID_PARAMS: c_int = swoole_rs_error::ErrorCode::SW_ERROR_INVALID_PARAMS as c_int;
const NO_CONNECTION: c_int = swoole_rs_error::ErrorCode::SW_ERROR_CLIENT_NO_CONNECTION as c_int;
const CO_HAS_BEEN_BOUND: c_int = swoole_rs_error::ErrorCode::SW_ERROR_CO_HAS_BEEN_BOUND as c_int;
const INVALID_PROTOCOL: c_int = swoole_rs_error::ErrorCode::SW_ERROR_HTTP_INVALID_PROTOCOL as c_int;
const HANDSHAKE_FAILED: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_WEBSOCKET_HANDSHAKE_FAILED as c_int;
const PACK_FAILED: c_int = swoole_rs_error::ErrorCode::SW_ERROR_WEBSOCKET_PACK_FAILED as c_int;
/// `SW_WEBSOCKET_EXTENSION_DEFLATE`.
const DEFLATE_EXTENSION: &CStr =
    c"permessage-deflate; client_no_context_takeover; server_no_context_takeover";
/// `SW_HTTP_RESPONSE_INIT_SIZE`.
const BODY_SIZE: usize = swoole_rs_corebase::constants::SW_HTTP_RESPONSE_INIT_SIZE as usize;

/// Which compression Swoole was built with (1 zlib, 2 brotli, 4 zstd).
static FEATURES: AtomicU32 = AtomicU32::new(0);
static CLIENT: CustomClass<Data> = CustomClass::new();
static EXCEPTION: Class = Class::new();

/// `struct HttpClientObject { Client *client; zend_object std; }`: the client
/// the constructor makes. Methods, and the PHP code they run (`write_func`,
/// or another coroutine while one yields), share it, so it is only ever
/// borrowed shared and its mutable state is in cells.
#[derive(Default)]
pub(crate) struct Data {
    client: OnceCell<Client>,
}

impl Custom for Data {
    fn class() -> &'static CustomClass<Self> {
        &CLIENT
    }
    fn new() -> Self {
        Self::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Response {
    Idle,
    Pending,
    /// The application now reads a close-delimited event stream directly.
    HandedOff,
}

/// What the socket's close hook changes, shared with the hook apart from the
/// client so the hook never writes through a live `&mut Client`.
struct Conn {
    /// The client object, which a conn must not keep alive.
    object: Weak<Data>,
    socket: Cell<Option<Co>>,
    response: Cell<Response>,
    zsocket: Cell<Owned>,
    /// The write buffer the closed socket left (`tmp_write_buffer`).
    written: Cell<native::HttpBuffer>,
    /// Moved out while receiving: PHP callbacks cannot reach the parser's bytes.
    input: Cell<native::HttpBuffer>,
}

/// Upstream's `swoole::coroutine::http::Client`. Every method takes `&self`:
/// a `&mut` would stay live across `write_func` and socket yields, while the
/// PHP code they run calls the client's methods.
struct Client {
    conn: Rc<Conn>,
    host: Vec<u8>,
    /// The default Host header is constant across requests and reconnects.
    host_header: Vec<u8>,
    request_buffer: Cell<Vec<u8>>,
    socket_type: i64,
    port: u16,
    ssl: bool,
    use_default_port: bool,
    connect_timeout: Cell<f64>,
    response_timeout: Cell<f64>,
    max_retries: Cell<u8>,
    defer: Cell<bool>,
    keep_alive: Cell<bool>,
    collect_stats: Cell<bool>,
    stats_begin: Cell<f64>,
    http_compression: Cell<bool>,
    body_decompression: Cell<bool>,
    /// Where the client is in a WebSocket upgrade ([`Client::websocket`]).
    websocket: Cell<Upgrade>,
    accept_websocket_compression: Cell<bool>,
    ws: ClientWebSocket,
    /// Cloned out before each call, so `set()` from the callback can replace it.
    write_func: Cell<Option<Rc<Callable>>>,
    basic_auth: Cell<Vec<u8>>,
    head: Cell<bool>,
    /// The resolve context, shared with the socket, whose connects take it and put
    /// it back; `exec` resets it before it connects.
    resolve: swoole_rs_hooks::co_socket::SharedResolve,
    /// The last response's status, which `exec` and `upgrade` read.
    status: Cell<u16>,
    executing_request: Cell<bool>,
    body: Cell<BoundedBytes>,
    compress: Cell<Compress>,
    package_max_length: Cell<Option<usize>>,
    decoder: Cell<Option<Decoder>>,
    request_connection_close: Cell<bool>,
    in_callback: Cell<bool>,
    /// The response parser; whoever takes it out owns the socket's receive.
    parser: Cell<Option<Parser>>,
    has_upload_files: Cell<bool>,
    in_stream_request: Cell<bool>,
    stream_length: Cell<Option<(i64, i64)>>,
    download_name: Cell<Option<ZString>>,
    download_offset: Cell<i64>,
    /// The open download's descriptor.
    download_file: Cell<Option<c_int>>,
    /// The `write_func` callback bailed out; unwind and re-raise.
    bailout: Cell<bool>,
}

/// One response's parser, with the client it reports to, shared: the callbacks
/// can run `write_func`.
struct Hooks<'a> {
    parser: &'a mut Parser,
    client: &'a Client,
    /// The client object's properties, found once for the response.
    props: Props<'a>,
    body_limit_hit: Option<usize>,
    write_aborted: bool,
    can_retry_download: bool,
    saw_encoding: bool,
}

/// One parse call's callbacks: the response's hooks and the header name they
/// last saw, a span of the call's input.
struct Spans<'h, 'a, 'i> {
    hooks: &'h mut Hooks<'a>,
    field: &'i [u8],
}

fn informational(status: u16) -> bool {
    matches!(status, 100 | 102..=199)
}

impl<'i> Callbacks<'i> for Spans<'_, '_, 'i> {
    fn parser(&mut self) -> &mut Parser {
        self.hooks.parser
    }

    fn on_header_field(&mut self, data: &'i [u8]) -> Flow {
        self.field = data;
        Flow::Go
    }

    fn on_header_value(&mut self, data: &[u8]) -> Flow {
        on_header_value(self.hooks, self.field, data)
    }

    fn on_headers_complete(&mut self) -> Flow {
        let hooks = &self.hooks;
        let status = hooks.parser.status_code;
        if informational(status) {
            return Flow::Go;
        }
        hooks.props.long(c"statusCode", i64::from(status));
        if hooks.client.collect_stats.get() {
            hooks.props.edit_array(c"stats", |stats| {
                let length = if hooks.parser.flags & llhttp::F_CONTENT_LENGTH == 0 {
                    -1.0
                } else {
                    hooks.parser.content_length.c_cast()
                };
                stats.insert_double(b"download_content_length", length);
                stats.insert_long(
                    b"http_version",
                    if hooks.parser.http_minor == 0 { 1 } else { 2 },
                );
            });
        }
        if hooks.client.head.get() || i32::from(status) == NO_CONTENT {
            return Flow::SkipBody;
        }
        if matches!(i32::from(status), NOT_MODIFIED | SWITCHING_PROTOCOLS) {
            return Flow::Go;
        }
        let unframed = status == 200
            && hooks.parser.flags
                & (llhttp::F_CONTENT_LENGTH | llhttp::F_TRANSFER_ENCODING | llhttp::F_SKIPBODY)
                == 0;
        // Only decoding and close-delimited event streams need the merged fields.
        if !hooks.saw_encoding && !unframed {
            return Flow::Go;
        }
        let headers = property(hooks.props, c"headers");
        let Some(headers) = headers.array() else {
            return Flow::Go;
        };
        let encoding = headers.find(b"content-encoding");
        if hooks.client.body_decompression.get()
            && features() != 0
            && let Some(value) = encoding
        {
            let fields = value.bytes().into_iter().chain(
                value
                    .array()
                    .into_iter()
                    .flat_map(Array::entries)
                    .filter_map(|(_, field)| field.bytes()),
            );
            let Some(method) = request::decoding(fields, features()) else {
                return Flow::Fail;
            };
            hooks.client.compress.set(method);
        }
        // A callback, download or framed response still belongs to this parser.
        if unframed
            && headers
                .find(b"content-type")
                .and_then(Value::bytes)
                .is_some_and(|value| {
                    value.split(|&b| b == b';').next().is_some_and(|media| {
                        media
                            .trim_ascii_end()
                            .eq_ignore_ascii_case(b"text/event-stream")
                    })
                })
            && encoding.is_none_or(|value| {
                value
                    .bytes()
                    .is_some_and(|v| v.is_empty() || v.eq_ignore_ascii_case(b"identity"))
            })
            && hooks
                .client
                .write_func
                .with_taken(|callback| callback.is_none())
            && hooks.client.download_name.with_taken(|name| name.is_none())
        {
            hooks.client.conn.response.set(Response::HandedOff);
            return Flow::Pause;
        }
        Flow::Go
    }

    fn on_body(&mut self, data: &[u8]) -> Flow {
        match on_body(self.hooks, data) {
            Ok(flow) => flow,
            Err(limit) => {
                self.hooks.body_limit_hit = Some(limit);
                Flow::Fail
            }
        }
    }

    fn on_message_complete(&mut self) -> Flow {
        on_message_complete(self.hooks)
    }
}

impl<'a> Hooks<'a> {
    /// The callbacks for one call, with no header name seen yet.
    fn spans<'i>(&mut self) -> Spans<'_, 'a, 'i> {
        Spans {
            hooks: self,
            field: &[],
        }
    }

    /// `swoole_llhttp_parser_execute`: how many bytes parsed; a pause resumes.
    fn parse(&mut self, data: &[u8]) -> usize {
        let result = llhttp::execute(&mut self.spans(), data);
        if result.is_ok() {
            return data.len();
        }
        let parsed = self.parser.error_pos();
        self.parser.resume();
        self.parser.resume_after_upgrade();
        parsed
    }
}

fn features() -> u32 {
    FEATURES.load(Ordering::Relaxed)
}

/// `swoole_strerror(code)`.
fn strerror(code: c_int) -> Cow<'static, CStr> {
    swoole_rs_phpruntime::strerror(code)
}

fn c_bytes(bytes: &[u8]) -> CString {
    CString::new(bytes.split(|&b| b == 0).next().unwrap_or_default()).unwrap_or_default()
}

/// `php_swoole_error(E_WARNING, ...)`, or with `fatal` `php_swoole_fatal_error`.
fn warn(fatal: bool, message: &CStr) {
    swoole_rs_php_error(swoole_rs_zend::E_WARNING, fatal, message);
}

/// `php_swoole_sys_error(E_WARNING, "%s", message)`.
fn sys_error(message: &[u8]) {
    swoole_rs_phpswoole::sys_warning(message);
}

/// Property access on a client object.
mod props {
    use super::{CLIENT, Call};
    use swoole_rs_zend::Props;

    /// Writes on `$this`, a client method's object, under the client class;
    /// None in a static call.
    pub(super) fn this<'c>(call: &'c Call<'_>) -> Option<Props<'c>> {
        call.props(Some(&CLIENT))
    }
}

/// The property `name`, which the client class declares.
fn property(props: Props<'_>, name: &CStr) -> Owned {
    let slot = props.slot(name);
    slot.unwrap_or_else(|| swoole_rs_corebase::fatal("an undeclared client property"))
}

/// `sw_zend_read_property_not_null_ex`: the declared property `name` unless it
/// is null (or undefined), read from its slot as [`property`] reads the others.
fn not_null(props: Props<'_>, name: &CStr) -> Option<Owned> {
    props
        .slot(name)
        .filter(|value| !matches!(value.kind(), z::IS_NULL | z::IS_UNDEF))
}

/// Multipart uploads cannot share a request with a stream body.
fn allows_multipart(body: &Value) -> bool {
    if body.referred().kind() == z::IS_RESOURCE {
        swoole_rs_zend::value_error(
            c"A request body stream cannot be combined with addFile() or addData()",
        );
        return false;
    }
    true
}

fn readable_body(data: &Value) -> bool {
    let data = data.referred();
    if data.kind() != z::IS_RESOURCE {
        return true;
    }
    match data.stream_readable() {
        Some(false) => {
            swoole_rs_zend::value_error(c"Request body stream must be readable");
            false
        }
        result => result.unwrap_or(false),
    }
}

fn has_uploads(props: Props<'_>) -> bool {
    property(props, c"uploadFiles")
        .referred()
        .array()
        .is_some_and(|files| files.count() > 0)
}

fn set_request_body(client: &Client, data: &Value, length: Option<i64>) -> bool {
    let props = client.props();
    let data = data.dereferenced();
    if !readable_body(&data) {
        return false;
    }
    if data.kind() == z::IS_RESOURCE && has_uploads(props) {
        return allows_multipart(&data);
    }
    if length.is_some() && data.kind() != z::IS_RESOURCE {
        swoole_rs_zend::argument_value_error(2, c"can only be specified for a stream resource");
        return false;
    }
    client
        .stream_length
        .set(length.map(|n| (data.resource_handle(), n)));
    props.value(c"requestBody", &data);
    true
}

struct StreamBody {
    source: Owned,
    length: usize,
    offset: Option<i64>,
}

/// Keep the original upload across coroutine yields and 502/503 retries.
struct MultipartBody {
    fields: Option<Owned>,
    files: Owned,
}

impl MultipartBody {
    fn capture(props: Props) -> Result<Option<Self>, ()> {
        let value = property(props, c"uploadFiles");
        let files = value.dereferenced();
        if files.array().is_none_or(|files| files.count() == 0) {
            return Ok(None);
        }
        let fields = property(props, c"requestBody");
        let fields = fields.dereferenced();
        if !allows_multipart(&fields) {
            return Err(());
        }
        // User conversions may yield or mutate the request. Keep their result
        // for both sizing and sending, including subsequent attempts.
        let fields = if let Some(array) = fields.array() {
            let mut snapshot = OwnedArray::default();
            for (key, value) in array.entries() {
                if let Some(key) = key
                    && !value.is_null()
                {
                    snapshot.insert(key, Owned::string(value.try_string().ok_or(())?));
                }
            }
            Some(snapshot.into_owned())
        } else {
            (!fields.is_null()).then(|| fields.into_owned())
        };
        Ok(Some(Self {
            fields,
            files: files.into_owned(),
        }))
    }
}

/// `php_swoole_socket_set_error_properties(zobject, code, message)`.
fn set_error_properties(props: Props, code: c_int, message: &CStr) {
    swoole_rs_corebase::log::set_last_error(code);
    props.long(c"errCode", i64::from(code));
    props.bytes(c"errMsg", message.to_bytes());
}

/// `php_swoole_socket_set_error_properties(zobject, socket)`.
fn socket_error_properties(props: Props, socket: Co) -> c_int {
    socket.with_error(|code, message| {
        set_error_properties(props, code, message);
        code
    })
}

/// Fill `rv` as `RETURN_ZVAL(property, 1, 0)` does.
fn return_property(call: &Call, name: &CStr) {
    if let Some(property) = call.this_value().and_then(|this| this.property(name)) {
        call.set_owned(property.dereferenced().into_owned());
    }
}

/// The socket's close hook (`Client::socket_dtor`): keep the written bytes,
/// drop the socket and say so on the object.
fn socket_closed(conn: &Conn, socket: Co) {
    // The buffer the conn took from its last socket goes.
    drop(conn.written.replace(socket.take_write_buffer()));
    conn.socket.set(None);
    conn.response.set(Response::Idle);
    drop(conn.input.take());
    // Nothing to say once the object is gone, or while it is freed.
    if let Some(this) = conn.this()
        && let Some(props) = this.props(Some(&CLIENT))
    {
        props.bool(c"connected", false);
        props.null(c"socket");
    }
    // Emptied before the socket object's reference goes.
    let zsocket = conn.zsocket.take();
    drop(zsocket);
}

/// `php_swoole_http_parse_set_cookies`: one `Set-Cookie` value into the
/// `cookies` map (URL-decoded) and the raw `set_cookie_headers` list.
pub fn parse_set_cookies(bytes: &[u8], cookies: &mut ArrayMut, set_cookie_headers: &mut ArrayMut) {
    let plan = swoole_rs_clients::cookie(bytes);
    let end = plan.value_offset + plan.value_length;
    let value = bytes.get(plan.value_offset..end).unwrap_or_default();
    let cookie = Owned::from(if value.is_empty() {
        ZString::empty()
    } else {
        ZString::url_decode(value)
    });
    if plan.key_length == 0 {
        cookies.push(cookie);
    } else {
        cookies.insert(bytes.get(..plan.key_length).unwrap_or_default(), cookie);
    }
    set_cookie_headers.push_bytes(bytes);
}

impl Conn {
    /// The client object, while it lives and this is its client's conn.
    fn this(&self) -> Option<Owned> {
        let this = self.object.get()?;
        let conn = &this.custom::<Data>()?.client.get()?.conn;
        std::ptr::eq(Rc::as_ptr(conn), self).then_some(this)
    }
}

/// Encode a request cookie after checking the pinned size limit for the raw pair.
pub fn encode_request_cookie(key: &[u8], value: &[u8], exception: &Class) -> Option<ZString> {
    const SW_HTTP_COOKIE_MAX_SIZE: usize = 4096;
    if key.len() + value.len() + 1 > SW_HTTP_COOKIE_MAX_SIZE {
        exception.throw(
            c"HTTP cookie header is too large",
            i64::from(INVALID_PARAMS),
        );
        return None;
    }
    Some(ZString::url_encode(value))
}

impl Client {
    /// Writes on the client object, whose data holds this client.
    fn props(&self) -> Props<'_> {
        // Never none: `Client::new` takes a constructor's `$this`, and the client
        // is in its data.
        let object = self.conn.object.owner(self);
        let object =
            object.unwrap_or_else(|| swoole_rs_corebase::fatal("a client without its object"));
        Props::of(Some(&*CLIENT), object)
    }

    /// The property `name`, which the client class declares.
    fn property(&self, name: &CStr) -> Owned {
        property(self.props(), name)
    }

    /// `callable($client, $data)` inside `zend_try`: whether the call succeeded, or
    /// its bailout.
    fn call_write(
        &self,
        callable: &Callable,
        data: &[u8],
        retval: &Value,
    ) -> Result<bool, Bailout> {
        // The string argument's reference, released when it drops.
        let data = Owned::string(ZString::new(data));
        // The object outlives its client, so the call; it is borrowed for the
        // call as upstream's `ZVAL_OBJ`.
        self.props().object().with_value(|this| {
            swoole_rs_zend::Zvals::with([this, &data], |args| {
                callable.call(args, Some(retval), false)
            })
        })
    }

    /// `zval_get_long` of a declared property of the client object.
    fn get_long(&self, name: &CStr) -> i64 {
        self.property(name).long()
    }

    fn new(object: Weak<Data>, host: &[u8], port: i64, ssl: bool) -> Self {
        let use_default_port = port == 0;
        let port = if use_default_port {
            if ssl { 443 } else { 80 }
        } else {
            port
        };
        let conn = Rc::new(Conn {
            object,
            socket: Cell::new(None),
            response: Cell::new(Response::Idle),
            zsocket: Cell::default(),
            written: Cell::default(),
            input: Cell::default(),
        });
        let mut host = host.to_vec();
        let port = port.c_cast::<u16>();
        let socket_type = request::socket_type(&mut host);
        let mut host_header = Vec::with_capacity(host.len() + 14);
        request::header(
            &mut host_header,
            b"Host",
            &request::host_value(&host, port, ssl),
        );
        Self {
            conn,
            socket_type,
            host_header,
            request_buffer: Cell::default(),
            host,
            port,
            ssl,
            use_default_port,
            connect_timeout: Cell::new(0.0),
            response_timeout: Cell::new(0.0),
            max_retries: Cell::new(0),
            defer: Cell::new(false),
            keep_alive: Cell::new(true),
            collect_stats: Cell::new(false),
            stats_begin: Cell::new(0.0),
            http_compression: Cell::new(true),
            body_decompression: Cell::new(true),
            websocket: Cell::new(Upgrade::Http),
            accept_websocket_compression: Cell::new(false),
            ws: ClientWebSocket::default(),
            write_func: Cell::default(),
            basic_auth: Cell::default(),
            head: Cell::new(false),
            resolve: Rc::default(),
            status: Cell::new(0),
            executing_request: Cell::new(false),
            body: Cell::new(BoundedBytes::new(0, 0)),
            compress: Cell::new(Compress::None),
            package_max_length: Cell::new(None),
            decoder: Cell::default(),
            request_connection_close: Cell::new(false),
            in_callback: Cell::new(false),
            parser: Cell::new(Some(Parser::new(llhttp::Kind::Response))),
            has_upload_files: Cell::new(false),
            in_stream_request: Cell::new(false),
            stream_length: Cell::new(None),
            download_name: Cell::default(),
            download_offset: Cell::new(0),
            download_file: Cell::new(None),
            bailout: Cell::new(false),
        }
    }

    /// The live socket, read fresh: the close hook may have cleared it.
    fn co(&self) -> Option<Co> {
        self.conn.socket.get()
    }

    /// A reference to the socket object for the rest of a call
    /// (`SW_CLIENT_PRESERVE_SOCKET`), so a close inside it cannot free the socket.
    fn hold(&self) -> Option<Owned> {
        self.conn
            .zsocket
            .with_taken(|zsocket| zsocket.object().map(|_| zsocket.copy()))
    }

    fn set_error(&self, code: c_int, message: &CStr, status: i64) {
        self.props().long(c"errCode", i64::from(code));
        self.props().bytes(c"errMsg", message.to_bytes());
        self.props().long(c"statusCode", status);
    }

    fn set_status(&self, status: ErrorStatus) {
        self.props().long(c"statusCode", status.code());
    }

    fn set_socket_error(&self, socket: Co, status: ErrorStatus) {
        socket.with_error(|code, message| self.set_error(code, message, status.code()));
    }

    /// `is_available`: connected, else errCode says no connection.
    fn is_available(&self) -> bool {
        if !self.co().is_some_and(Co::is_connected) {
            set_error_properties(self.props(), NO_CONNECTION, &strerror(NO_CONNECTION));
            return false;
        }
        true
    }

    fn apply_setting(&self, settings: &Value, check_all: bool) -> bool {
        let Some(array) = settings.array().filter(|array| array.count() > 0) else {
            return true;
        };
        if check_all {
            let get = |key: &[u8]| array.get(key);
            let truthy = Value::truthy;
            for (key, destination) in [
                (b"connect_timeout".as_slice(), &self.connect_timeout),
                (b"timeout".as_slice(), &self.response_timeout),
            ] {
                if let Some(found) = get(key) {
                    let timeout = found.double();
                    if !setting_ok() {
                        return false;
                    }
                    destination.set(timeout);
                }
            }
            if let Some(found) = get(b"max_retries") {
                let Some(retries) = nonnegative_setting(c"max_retries", found.long()) else {
                    return false;
                };
                self.max_retries
                    .set(u8::try_from(retries).unwrap_or(u8::MAX));
            }
            if let Some(found) = get(b"defer") {
                self.defer.set(truthy(found));
            }
            if let Some(found) = get(b"collect_stats") {
                self.collect_stats.set(truthy(found));
            }
            if let Some(found) = get(b"keep_alive") {
                self.keep_alive.set(truthy(found));
            }
            if let Some(found) = get(b"http_compression") {
                self.http_compression.set(truthy(found));
            }
            if let Some(found) = get(b"body_decompression") {
                self.body_decompression.set(truthy(found));
            }
            if let Some(found) = get(b"write_func") {
                let Some(callback) = setting_callable(found) else {
                    return false;
                };
                drop(self.write_func.replace(Some(callback)));
                if !setting_ok() {
                    return false;
                }
            }
            self.ws.apply(array);
            if !setting_ok() {
                return false;
            }
        }
        if let Some(socket) = self.co() {
            if !crate::socket_options::apply(
                socket,
                array,
                swoole_rs_phpswoole::SocketSettings::All,
            ) || !setting_ok()
            {
                return false;
            }
            if array.get(b"package_max_length").is_some() {
                self.package_max_length
                    .set(Some(socket.handle().protocol().package_max_length as usize));
            }
            socket.skip_proxy_handshake();
        }
        setting_ok()
    }

    fn set_basic_auth(&self, username: &[u8], password: &[u8]) {
        let input = [username, b":", password].concat();
        let mut encoded = vec![0_u8; input.len().div_ceil(3) * 4 + 1];
        let written = swoole_rs_base64::encode(&input, &mut encoded);
        let encoded = encoded.get(..written).unwrap_or(&encoded);
        self.basic_auth
            .set([b"Basic ".as_slice(), encoded].concat());
    }

    fn connect(&self) -> bool {
        if self.co().is_some() {
            return true;
        }
        let zsocket = match native::swoole_http_client_coro_create_socket(self.socket_type) {
            Ok(zsocket) => zsocket,
            Err(error) => {
                if !bailout::pending() {
                    self.set_error(error, &strerror(error), ErrorStatus::ConnectFailed.code());
                }
                return false;
            }
        };
        let Some(socket) = Sock::of(&zsocket).and_then(Sock::co) else {
            return false;
        };
        let published = zsocket.copy();
        drop(self.conn.zsocket.replace(zsocket));
        self.conn.socket.set(Some(socket));
        let conn = Rc::clone(&self.conn);
        swoole_rs_hooks::socket_extra::set_close_hook(
            socket.handle(),
            Box::new(move |_| socket_closed(&conn, socket)),
        );
        if self.ssl && !socket.enable_ssl() {
            self.set_socket_error(socket, ErrorStatus::ConnectFailed);
            self.close(true);
            return false;
        }
        let settings = self.property(c"setting");
        if !self.apply_setting(&settings, false) {
            self.close(true);
            return false;
        }
        if let WebSocket::Open(open) = self.websocket() {
            open.end();
        }
        self.ws.reset_message();
        self.accept_websocket_compression.set(false);
        socket
            .handle()
            .set_resolve_context(Some(Rc::clone(&self.resolve)));
        socket.configure_http(self.connect_timeout.get());
        if !socket.connect_http(&self.host, c_int::from(self.port)) {
            if self.collect_stats.get()
                && let Some(result) = socket
                    .with_net(|net| {
                        swoole_rs_corebase::tls::Ssl::of(net).map(|ssl| ssl.get().verify_result())
                    })
                    .flatten()
            {
                self.props().edit_array(c"stats", |stats| {
                    stats.insert_long(b"ssl_verify_result", result);
                });
            }
            self.set_socket_error(socket, ErrorStatus::ConnectFailed);
            self.close(true);
            return false;
        }
        self.props().value(c"socket", &published);
        self.props().bool(c"connected", true);
        true
    }

    fn keep_liveness(&self) -> bool {
        if !self.co().is_some_and(Co::check_liveness) {
            if let Some(socket) = self.co() {
                socket.check_bound(Events::RDWR);
                self.set_socket_error(socket, ErrorStatus::ServerReset);
                self.close(false);
            }
            let mut attempt = 0;
            while attempt < u32::from(self.max_retries.get()) + 1 && !bailout::pending() {
                if self.connect() {
                    return true;
                }
                attempt += 1;
            }
            return false;
        }
        true
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's send_request, in its order"
    )]
    fn send_request(
        &self,
        path: &[u8],
        stream: &mut Option<StreamBody>,
        multipart: &mut Option<MultipartBody>,
    ) -> bool {
        if path.is_empty() {
            set_error_properties(self.props(), INVALID_PARAMS, &strerror(INVALID_PARAMS));
            return false;
        }
        let props = self.props();
        props.null(c"headers");
        props.null(c"set_cookie_headers");
        props.bytes(c"body", b"");
        if !self.keep_liveness() {
            return false;
        }
        props.long(c"errCode", 0);
        props.bytes(c"errMsg", b"");
        props.long(c"statusCode", 0);
        let Some(socket) = self.co() else {
            return false;
        };
        let _guard_socket = self.hold();
        if !self.prepare_connected_stream(socket, stream) {
            return false;
        }
        if self.collect_stats.get() {
            props.edit_array(c"stats", |stats| {
                stats.insert_double(b"pretransfer_time", microtime() - self.stats_begin.get());
                if let Some((ip, port)) = socket.getpeername() {
                    stats.insert_bytes(b"primary_ip", Some(ip.to_bytes()));
                    stats.insert_long(b"primary_port", port.into());
                }
                if socket.getsockname() {
                    let (ip, port) = socket.address();
                    stats.insert_bytes(b"local_ip", Some(ip.to_bytes()));
                    stats.insert_long(b"local_port", port.into());
                }
            });
        }
        socket.check_bound(Events::WRITE);
        swoole_rs_corebase::log::set_last_error(0);
        self.with_body(|body| {
            let limit = self.buffered_body_limit();
            if body.limit() == limit {
                body.clear();
            } else {
                *body = BoundedBytes::new(limit, BODY_SIZE);
            }
        });

        let stream = stream.as_ref();
        let method = not_null(props, c"requestMethod");
        let headers_value = property(props, c"requestHeaders");
        let headers = headers_value.array();
        if stream.is_none() && multipart.is_none() {
            let Ok(current) = MultipartBody::capture(props) else {
                return false;
            };
            *multipart = current;
        }
        if let Some(stream) = stream
            && (multipart.is_some() || has_uploads(props))
        {
            return allows_multipart(&stream.source);
        }
        let ordinary_body;
        let (body, files) = if let Some(stream) = stream {
            (Some(&*stream.source), None)
        } else if let Some(multipart) = multipart {
            (multipart.fields.as_deref(), multipart.files.array())
        } else {
            ordinary_body = not_null(props, c"requestBody");
            (ordinary_body.as_deref(), None)
        };
        let cookies_value = property(props, c"cookies");
        let cookies = cookies_value.array();
        let download = not_null(props, c"downloadFile");

        let host_header = headers
            .and_then(|headers| headers.find(b"Host").or_else(|| headers.find(b"host")))
            .map(Value::string);
        if let Some(download) = download {
            self.download_name.set(Some(download.string()));
            self.download_offset
                .set(property(props, c"downloadOffset").long());
        }

        self.request_connection_close.set(false);
        let mut out = self.request_buffer.take();
        out.reserve(256);
        let method = method.as_deref().map(Value::string);
        let method_name: &[u8] = match &method {
            Some(method) => method.bytes(),
            None if body.is_some() => b"POST",
            None => b"GET",
        };
        self.head.set(method_name.eq_ignore_ascii_case(b"HEAD"));
        out.extend_from_slice(method_name);
        out.push(b' ');

        if socket.proxied() {
            let host = host_header.as_ref().map_or(&self.host[..], ZString::bytes);
            request::proxy_uri(&mut out, host, path, self.port);
        } else {
            out.extend_from_slice(path);
        }
        out.extend_from_slice(b" HTTP/1.1\r\n");

        match host_header {
            Some(host) => request::header(&mut out, b"Host", host.bytes()),
            None => out.extend_from_slice(&self.host_header),
        }

        let compression = request::accept_encoding(features());
        let (mut has_length, mut has_connection, mut has_encoding) = (false, false, false);
        if let Some(headers) = headers {
            for (key, value) in headers.entries() {
                let Some(key) = key.filter(|_| !value.is_null()) else {
                    continue;
                };
                if key.eq_ignore_ascii_case(b"Host") {
                    continue;
                }
                if key.eq_ignore_ascii_case(b"Content-Length") {
                    has_length = true;
                    continue;
                }
                if key.eq_ignore_ascii_case(b"Transfer-Encoding") {
                    swoole_rs_zend::value_error(
                        c"Transfer-Encoding is not supported for HTTP request bodies",
                    );
                    return false;
                }
                if key.eq_ignore_ascii_case(b"Accept-Encoding") {
                    if compression.is_none() {
                        warn(
                            false,
                            c"Missing a compression package, 'Accept-Encoding' is ignored",
                        );
                        continue;
                    }
                    has_encoding = true;
                }
                let text = value.string();
                request::header(&mut out, key, text.bytes());
                if key.eq_ignore_ascii_case(b"Connection") {
                    has_connection = true;
                    if request::token_list_contains(text.bytes(), b"close") {
                        self.request_connection_close.set(true);
                    }
                }
            }
        }
        if let Some(auth) = socket.proxy_authorization() {
            request::header(&mut out, b"Proxy-Authorization", &auth);
        }
        self.basic_auth.with_taken(|auth| {
            if !auth.is_empty() {
                request::header(&mut out, b"Authorization", auth);
            }
        });
        if !has_connection {
            let value: &[u8] = if self.keep_alive.get() {
                b"keep-alive"
            } else {
                b"close"
            };
            request::header(&mut out, b"Connection", value);
        }
        if let Some(encoding) = compression.filter(|_| self.http_compression.get() && !has_encoding)
        {
            request::header(&mut out, b"Accept-Encoding", encoding);
        }

        if let Some(cookies) = cookies {
            out.extend_from_slice(b"Cookie: ");
            let count = cookies.count();
            let mut index = 0;
            for (key, value) in cookies.entries() {
                index += 1;
                let Some(key) = key else { continue };
                let text = value.string();
                if text.bytes().is_empty() {
                    continue;
                }
                let Some(encoded) = encode_request_cookie(key, text.bytes(), &EXCEPTION) else {
                    return false;
                };
                out.extend_from_slice(key);
                out.push(b'=');
                out.extend_from_slice(encoded.bytes());
                if index < count {
                    out.extend_from_slice(b"; ");
                }
            }
            out.extend_from_slice(b"\r\n");
        }

        self.has_upload_files.set(files.is_some());
        if let Some(stream) = stream {
            return self.send_stream(socket, out, stream);
        }
        if let Some(files) = files {
            return self.send_multipart(out, body, files);
        }
        self.send_body(socket, out, body, has_length)
    }

    fn send_body(
        &self,
        socket: Co,
        mut out: Vec<u8>,
        body: Option<&Value>,
        has_length: bool,
    ) -> bool {
        let payload = match body.and_then(Value::array) {
            Some(fields) => {
                request::header(
                    &mut out,
                    b"Content-Type",
                    b"application/x-www-form-urlencoded",
                );
                if fields.count() > 0 {
                    let Some(query) = body.and_then(Value::http_build_query) else {
                        warn(false, c"http_build_query failed");
                        return false;
                    };
                    Some(query)
                } else {
                    None
                }
            }
            None => body.map(Value::string),
        };
        let data = payload.as_ref().map_or(&[][..], ZString::bytes);
        let length = (body.is_some() || has_length).then_some(data.len());
        if let Some(length) = length {
            self.content_length(&mut out, length);
        } else {
            out.extend_from_slice(b"\r\n");
        }
        if self.header_too_large(&out) {
            return false;
        }
        if !socket.send_buffered(&out, data) {
            return self.send_failed();
        }
        self.sent_request(out.len(), data.len());
        // Keep a small scratch buffer for the next request, never a large upload.
        if out.capacity() <= swoole_rs_corebase::constants::SW_BUFFER_SIZE_STD as usize {
            out.clear();
            self.request_buffer.set(out);
        }
        true
    }

    /// `send_request`'s multipart/form-data branch, from the headers so far.
    fn send_multipart(&self, mut out: Vec<u8>, body: Option<&Value>, files: &Array) -> bool {
        let boundary = request::boundary();
        request::multipart_type(&mut out, &boundary);
        let fields = body.and_then(Value::array);
        let field_entries = || {
            fields
                .into_iter()
                .flat_map(Array::entries)
                .filter_map(|(key, value)| key.filter(|_| !value.is_null()).map(|key| (key, value)))
        };
        let mut length = 0_usize;
        for (key, value) in field_entries() {
            let text = value.string();
            length = length.wrapping_add(request::field_length(key.len(), text.bytes().len()));
        }
        for (_, file) in files.entries() {
            let Some(part) = FilePart::sizes(file) else {
                continue;
            };
            length = length.wrapping_add(part);
        }
        let length = request::multipart_length(length);
        self.content_length(&mut out, length);
        let header_size = out.len();
        if self.header_too_large(&out) {
            return false;
        }
        for (key, value) in field_entries() {
            let text = value.string();
            request::field_header(&mut out, &boundary, key);
            out.extend_from_slice(text.bytes());
            out.extend_from_slice(b"\r\n");
        }
        if !self.send(&out) {
            return self.send_failed();
        }
        for (_, file) in files.entries() {
            let Some(part) = FilePart::read(file) else {
                continue;
            };
            let header = request::file_header(&boundary, part.name, part.filename, part.kind);
            let sent = match part.source {
                Source::Memory(content) => self.co().is_some_and(|socket| {
                    if content.is_empty() {
                        socket.send_vectors([&header, b"\r\n"])
                    } else {
                        socket.send_vectors([&header, content, b"\r\n"])
                    }
                }),
                Source::Disk(path, offset) => {
                    self.send_raw(&header)
                        && self.sendfile(path, offset, part.size)
                        && self.send_raw(b"\r\n")
                }
            };
            if !sent {
                return self.send_failed();
            }
        }
        if !self.send_raw(&request::closing(&boundary)) {
            return self.send_failed();
        }
        self.sent_request(header_size, length);
        true
    }

    fn content_length(&self, out: &mut Vec<u8>, length: usize) {
        request::content_length(out, length);
        if self.collect_stats.get() {
            self.props().edit_array(c"stats", |stats| {
                stats.insert_long(b"upload_content_length", length.c_cast());
            });
        }
    }

    fn sent_request(&self, header_size: usize, length: usize) {
        if self.collect_stats.get() {
            self.props().edit_array(c"stats", |stats| {
                stats.insert_long(b"size_upload", length.c_cast());
                stats.insert_long(b"request_size", (header_size + length).c_cast());
            });
        }
        self.conn.response.set(Response::Pending);
    }

    fn header_too_large(&self, header: &[u8]) -> bool {
        if header.len() <= swoole_rs_corebase::constants::SW_HTTP_HEADER_MAX_SIZE as usize {
            return false;
        }
        EXCEPTION.throw(
            c"HTTP/1 header block is too large",
            i64::from(INVALID_PARAMS),
        );
        self.close(true);
        true
    }

    fn send(&self, data: &[u8]) -> bool {
        self.co()
            .is_some_and(|socket| socket.send_buffered(data, &[]))
    }

    fn send_raw(&self, data: &[u8]) -> bool {
        self.co().is_some_and(|socket| socket.send_all(data))
    }

    fn sendfile(&self, path: &[u8], offset: i64, size: i64) -> bool {
        self.co()
            .is_some_and(|socket| socket.sendfile(path, offset, size))
    }

    fn send_failed(&self) -> bool {
        if let Some(socket) = self.co() {
            self.set_socket_error(socket, ErrorStatus::SendFailed);
        }
        self.close(true);
        false
    }

    // Connection setup can yield before the caller selects the stream.
    fn prepare_connected_stream(&self, socket: Co, stream: &mut Option<StreamBody>) -> bool {
        if stream.is_none() {
            let Ok(current) = self.prepare_stream() else {
                return false;
            };
            *stream = current;
        }
        if !socket.is_connected() {
            self.set_error(
                libc::ECONNRESET,
                c"Connection closed while preparing request body stream",
                ErrorStatus::SendFailed.code(),
            );
            return false;
        }
        true
    }

    fn prepare_stream(&self) -> Result<Option<StreamBody>, ()> {
        let value = self.property(c"requestBody");
        let body = value.dereferenced();
        if body.kind() != z::IS_RESOURCE {
            return Ok(None);
        }
        self.in_stream_request.set(true);
        if !readable_body(&body) {
            return Err(());
        }
        if has_uploads(self.props()) {
            allows_multipart(&body);
            return Err(());
        }
        let length = self
            .stream_length
            .get()
            .filter(|(id, _)| *id == body.resource_handle())
            .map(|(_, n)| n);
        let extent = body.stream_extent();
        if bailout::pending() || !swoole_rs_zend::host::exception().is_null() {
            return Err(());
        }
        let available = extent.and_then(|(offset, stat)| {
            let stat = stat?;
            (stat.size >= 0
                && u64::from(stat.mode) & u64::from(libc::S_IFMT) == u64::from(libc::S_IFREG))
            .then(|| (stat.size - offset).max(0))
        });
        let Some(selected) = length.or(available) else {
            swoole_rs_zend::value_error(c"Cannot determine the remaining request body stream length; specify $length in setData()");
            return Err(());
        };
        if available.is_some_and(|max| selected > max) {
            swoole_rs_zend::value_error(
                c"Request body stream length exceeds the remaining stream size",
            );
            return Err(());
        }
        let length = usize::try_from(selected).map_err(|_| {
            swoole_rs_zend::value_error(c"Request body stream length exceeds the supported size");
        })?;
        Ok(Some(StreamBody {
            source: body.into_owned(),
            length,
            offset: extent.map(|(offset, _)| offset),
        }))
    }

    fn send_stream(&self, socket: Co, mut headers: Vec<u8>, body: &StreamBody) -> bool {
        self.content_length(&mut headers, body.length);
        if self.header_too_large(&headers) {
            return false;
        }
        if !socket.send_buffered(&headers, &[]) {
            return self.send_failed();
        }
        let mut timeout =
            socket.timeout(socket.get_timeout(TimeoutKind::WRITE), TimeoutKind::WRITE);
        let mut remaining = body.length;
        let mut buffer = vec![0; remaining.min(64 * 1024)];
        while remaining > 0 {
            if body.source.stream().is_null() {
                self.set_error(
                    libc::EBADF,
                    c"Request body stream was closed during upload",
                    ErrorStatus::SendFailed.code(),
                );
                self.close(true);
                return false;
            }
            buffer.truncate(remaining);
            let read = match body.source.read_stream(&mut buffer) {
                Ok(chunk) => chunk,
                Err(bailout) => {
                    // Close before deferring: deferred bailouts suppress Zend property updates.
                    self.close(true);
                    bailout.defer();
                    return false;
                }
            };
            let Some(chunk) = read
                .filter(|chunk| !chunk.is_empty() && swoole_rs_zend::host::exception().is_null())
            else {
                self.set_error(
                    libc::EIO,
                    c"Failed to read the complete request body stream",
                    ErrorStatus::SendFailed.code(),
                );
                self.close(true);
                return false;
            };
            if self
                .co()
                .is_none_or(|current| current.as_ptr() != socket.as_ptr())
                || !socket.is_connected()
            {
                self.set_error(
                    libc::ECONNRESET,
                    c"Connection closed during request body stream upload",
                    ErrorStatus::SendFailed.code(),
                );
                return false;
            }
            if timeout.timed_out(TimeoutKind::WRITE) || !socket.send_all(chunk) {
                return self.send_failed();
            }
            remaining -= chunk.len();
        }
        self.sent_request(headers.len(), body.length);
        true
    }

    /// Check before changing the method, body or download target.
    fn can_start_request(&self) -> bool {
        if self.in_stream_request.get() {
            swoole_rs_zend::throw_error(
                c"The HTTP client is already sending a request body stream",
            );
            return false;
        }
        if self.executing_request.get() || self.conn.response.get() != Response::Idle {
            set_error_properties(
                self.props(),
                libc::EBUSY,
                c"The HTTP client already has a request in progress",
            );
            return false;
        }
        true
    }

    /// `exec`: send, and unless deferred receive, retrying 502 and 503.
    fn exec(&self, path: &[u8]) -> bool {
        self.executing_request.set(true);
        self.in_stream_request.set(true);
        let result = self
            .receiving(|parser| {
                self.resolve.with_taken(|resolve| {
                    crate::resolver::swoole_name_resolver_context_reset(
                        resolve,
                        self.use_default_port,
                    );
                });
                if self.collect_stats.get() {
                    self.stats_begin.set(microtime());
                    self.props().null(c"stats");
                }
                let Ok(mut multipart) = MultipartBody::capture(self.props()) else {
                    self.reset_download();
                    return false;
                };
                let Ok(mut stream) = self.prepare_stream() else {
                    self.reset_download();
                    return false;
                };
                self.in_stream_request.set(stream.is_some());
                let mut attempt = 0;
                while attempt < u32::from(self.max_retries.get()) + 1 {
                    if !self.send_request(path, &mut stream, &mut multipart) {
                        self.reset_download();
                        return false;
                    }
                    if self.defer.get() {
                        return true;
                    }
                    let retry_download = self.download_name.with_taken(|name| {
                        name.as_ref()
                            .filter(|_| {
                                attempt < u32::from(self.max_retries.get())
                                    && stream.as_ref().is_none_or(|source| source.offset.is_some())
                            })
                            .map(|name| (name.clone(), self.download_offset.get()))
                    });
                    if !self.recv_response(parser, 0.0, retry_download.is_some())
                        || self.bailout.get()
                    {
                        return false;
                    }
                    let status = self.status.get();
                    if self.max_retries.get() > 0
                        && matches!(i32::from(status), BAD_GATEWAY | SERVICE_UNAVAILABLE)
                    {
                        self.close(true);
                        if let Some(stream) = &stream {
                            let Some(offset) = stream.offset else {
                                return true;
                            };
                            if attempt < u32::from(self.max_retries.get())
                                && (!stream.source.seek_stream(offset)
                                    || !swoole_rs_zend::host::exception().is_null())
                            {
                                self.set_error(
                                    libc::EIO,
                                    c"Failed to rewind request body stream for retry",
                                    ErrorStatus::SendFailed.code(),
                                );
                                return false;
                            }
                        }
                        if let Some((name, offset)) = retry_download {
                            self.props().value(c"downloadFile", &Owned::string(name));
                            self.props().long(c"downloadOffset", offset);
                        }
                        attempt += 1;
                        continue;
                    }
                    return true;
                }
                false
            })
            .inspect(|_| {
                if self.collect_stats.get() {
                    self.props().edit_array(c"stats", |stats| {
                        stats.insert_double(b"total_time", microtime() - self.stats_begin.get());
                    });
                }
            })
            .unwrap_or(false);
        self.in_stream_request.set(false);
        self.executing_request.set(false);
        result
    }

    /// `receive` with the response parser, taken out for a whole request or
    /// `recv()`, HTTP or WebSocket, and put back after. While another has it, a
    /// coroutine reading or writing the socket raises the bound-socket error;
    /// otherwise (`write_func`, which runs inside the parse) the caller gets
    /// none and fails.
    fn receiving<R>(&self, receive: impl FnOnce(&mut Parser) -> R) -> Option<R> {
        let received = self
            .parser
            .with_taken(|parser| parser.as_mut().map(receive));
        if received.is_none() {
            if let Some(socket) = self.co() {
                socket.check_bound(Events::RDWR);
            }
            set_error_properties(
                self.props(),
                CO_HAS_BEEN_BOUND,
                &strerror(CO_HAS_BEEN_BOUND),
            );
        }
        received
    }

    fn recv_response(&self, parser: &mut Parser, timeout: f64, can_retry_download: bool) -> bool {
        if self.conn.response.get() != Response::Pending {
            return false;
        }
        let Some(_guard) = self.hold() else {
            return false;
        };
        let mut input = self.conn.input.take();
        let result = self.recv_response_into(parser, timeout, input.input(), can_retry_download);
        if self.co().is_some() {
            self.conn.input.set(input);
        }
        result
    }

    fn record_first_byte(&self, props: Props<'_>) {
        props.edit_array(c"stats", |stats| {
            if stats
                .array()
                .and_then(|stats| stats.find(b"starttransfer_time"))
                .is_none()
            {
                stats.insert_double(b"starttransfer_time", microtime() - self.stats_begin.get());
            }
        });
    }

    fn recv_response_into(
        &self,
        parser: &mut Parser,
        timeout: f64,
        input: &mut swoole_rs_corebase::buffer::string::StringBuffer,
        can_retry_download: bool,
    ) -> bool {
        input.clear();
        let Some(socket) = self.co() else {
            return false;
        };
        let mut header_completed = false;
        let mut header_offset = 0_usize;
        let mut buffered = None;
        parser.reset();
        let mut hooks = Hooks {
            parser,
            client: self,
            props: self.props(),
            body_limit_hit: None,
            write_aborted: false,
            can_retry_download,
            saw_encoding: false,
        };
        let timeout = if timeout == 0.0 {
            self.response_timeout.get()
        } else {
            timeout
        };
        let mut controller = socket.read_timeout(timeout);
        let success = loop {
            if controller.timed_out(swoole_rs_corebase::reactor::TimeoutKind::READ) {
                break false;
            }
            let received = buffered.take().or_else(|| socket.recv_input(input));
            let (length, size) = (input.len(), input.size());
            let Some(mut count) = received.filter(|&n| n > 0) else {
                if received == Some(0) {
                    socket.set_err(libc::ECONNRESET);
                    break match hooks.spans().end_of_input() {
                        EndOfInput::Complete | EndOfInput::CompleteAtEof => true,
                        EndOfInput::Truncated => false,
                    };
                }
                break false;
            };
            if !header_completed {
                if self.collect_stats.get() && header_offset == 0 {
                    self.record_first_byte(hooks.props);
                }
                let unparsed = input.view().get(header_offset..).unwrap_or_default();
                let Some(end) = swoole_rs_http::header_delimiter(unparsed) else {
                    if length == size {
                        // The pinned client parses headers in the socket's read buffer.
                        // Packet reads on the exported socket may already have enlarged it.
                        let capacity = socket.with_input(|buffer| buffer.size());
                        if capacity <= size {
                            socket.set_err(INVALID_PROTOCOL);
                            break false;
                        }
                        input.reserve_exact(capacity);
                    }
                    header_offset = length.saturating_sub(4);
                    continue;
                };
                if self.collect_stats.get() {
                    add_stat(hooks.props, b"header_size", header_offset + end + 4);
                }
                header_completed = true;
                header_offset = 0;
                count = length;
            }
            let parsed = hooks.parse(input.view());
            self.status.set(hooks.parser.status_code);
            if self.bailout.get() {
                return false;
            }
            if self.co().is_none() || hooks.write_aborted {
                socket.set_err(libc::ECANCELED);
                break false;
            }
            if socket
                .with_net(|net| net.read(SocketFields::close_deferred))
                .unwrap_or(false)
            {
                break false;
            }
            if let Some(limit) = hooks.body_limit_hit {
                socket.set_error(
                    swoole_rs_error::ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE as c_int,
                    format!("response body exceeds {limit} bytes").as_bytes(),
                );
                break false;
            }
            if hooks.parser.error != llhttp::HPE_OK {
                socket.set_err(INVALID_PROTOCOL);
                break false;
            }
            if informational(hooks.parser.status_code) && hooks.parser.message_complete() {
                input.reduce(i64::try_from(parsed).unwrap_or(i64::MAX));
                buffered = (!input.view().is_empty()).then_some(input.len());
                header_completed = false;
                hooks.parser.reset();
                continue;
            }
            let handoff = self.conn.response.get() == Response::HandedOff;
            if handoff || hooks.parser.message_complete() {
                if (handoff || hooks.parser.upgrade) && count > parsed {
                    // Preserve even the first byte of a split WebSocket header.
                    input.reduce(i64::try_from(parsed).unwrap_or(i64::MAX));
                    socket.with_input(|buffer| {
                        buffer.clear();
                        buffer.append(input.view());
                    });
                }
                if handoff {
                    self.reset();
                    return true;
                }
                break true;
            }
            input.clear();
        };
        drop(controller);
        if !success {
            let code = socket_error_properties(self.props(), socket);
            let status = if code == libc::ETIMEDOUT {
                ErrorStatus::RequestTimeout
            } else {
                ErrorStatus::ServerReset
            };
            self.set_status(status);
            self.close(true);
            return false;
        }
        let open = matches!(self.websocket(), WebSocket::Open(_));
        if open {
            if !self.verify_handshake() {
                self.set_error(
                    HANDSHAKE_FAILED,
                    c"websocket handshake failed: invalid Upgrade/Connection/Sec-WebSocket-Accept headers",
                    ErrorStatus::ServerReset.code(),
                );
                self.close(true);
                return false;
            }
            socket.websocket_protocol();
        }
        if !open
            && (!self.keep_alive.get()
                || self.request_connection_close.get()
                || parser.flags & llhttp::F_CONNECTION_CLOSE != 0)
        {
            self.close(true);
        } else {
            self.reset();
        }
        true
    }

    /// `websocket_verify_server_handshake`.
    fn verify_handshake(&self) -> bool {
        fn text<'a>(array: &'a Array, key: &[u8]) -> Option<&'a [u8]> {
            array.find(key).and_then(Value::bytes)
        }
        let request_value = self.property(c"requestHeaders");
        let request = request_value.array();
        let response_value = self.property(c"headers");
        let response = response_value.array();
        let (Some(request), Some(response)) = (request, response) else {
            return false;
        };
        let Some(key) = text(request, b"Sec-WebSocket-Key").filter(|key| !key.is_empty()) else {
            return false;
        };
        let upgrade = text(response, b"upgrade");
        if upgrade.is_none_or(|value| !request::token_list_contains(value, b"websocket")) {
            return false;
        }
        let connection = text(response, b"connection");
        if connection.is_none_or(|value| !request::token_list_contains(value, b"Upgrade")) {
            return false;
        }
        let Some(accept) =
            text(response, b"sec-websocket-accept").filter(|accept| !accept.is_empty())
        else {
            return false;
        };
        swoole_rs_clients::ws::accept_valid(key, accept)
    }

    fn upgrade(&self, path: &[u8]) -> bool {
        self.defer.set(false);
        self.props().bytes(c"requestMethod", b"GET");
        let token = request::token::<KEY_LEN>();
        let mut key = [0_u8; ENCODED_KEY_LEN + 1];
        let written = swoole_rs_base64::encode(&token, &mut key);
        self.props().edit_array(c"requestHeaders", |headers| {
            headers.insert_bytes(b"Connection", Some(b"Upgrade"));
            headers.insert_bytes(b"Upgrade", Some(b"websocket"));
            headers.insert_bytes(b"Sec-WebSocket-Version", Some(b"13"));
            headers.insert_bytes(
                b"Sec-WebSocket-Key",
                Some(key.get(..written).unwrap_or(&key)),
            );
            if features() & 1 != 0 && self.ws.compression() {
                headers.insert_bytes(
                    b"Sec-Websocket-Extensions",
                    Some(DEFLATE_EXTENSION.to_bytes()),
                );
            }
        });
        if let WebSocket::Http(http) = self.websocket() {
            http.upgrade();
        }
        let sent = self.exec(path);
        let open = match self.websocket() {
            WebSocket::Open(_) => true,
            WebSocket::Handshaking(handshaking) => {
                handshaking.fail();
                false
            }
            WebSocket::Http(_) => false,
        };
        if !sent {
            return false;
        }
        let status = self.status.get();
        if i32::from(status) != SWITCHING_PROTOCOLS || !open {
            self.set_error(
                HANDSHAKE_FAILED,
                c"websocket handshake failed: expected HTTP 101 with valid WebSocket upgrade headers",
                i64::from(status),
            );
            self.close(true);
            return false;
        }
        true
    }

    /// The client's place in a WebSocket upgrade, read once.
    fn websocket(&self) -> WebSocket<'_> {
        match self.websocket.get() {
            Upgrade::Http => WebSocket::Http(Http(self)),
            Upgrade::Handshaking => WebSocket::Handshaking(Handshaking(self)),
            Upgrade::Open => WebSocket::Open(Open(self)),
        }
    }

    /// The response is a 101 naming `websocket`: the socket carries frames from
    /// here on, whatever the state, as upstream sets `websocket` on any request's
    /// response. [`Self::recv_response`] then verifies the handshake and closes
    /// the socket if it fails.
    fn switched(&self) {
        self.websocket.set(Upgrade::Open);
    }

    /// A frame operation on the open WebSocket, or upstream's refusal when the
    /// client isn't open: false, with the handshake error.
    fn with_open(&self, frame: impl FnOnce(Open<'_>) -> bool) -> bool {
        if let WebSocket::Open(open) = self.websocket() {
            return frame(open);
        }
        swoole_rs_corebase::log::set_last_error(HANDSHAKE_FAILED);
        warn(true, c"websocket handshake failed, cannot push data");
        let last = swoole_rs_corebase::log::last_error();
        self.props().long(c"errCode", i64::from(last));
        self.props()
            .bytes(c"errMsg", b"websocket handshake failed, cannot push data");
        self.set_status(ErrorStatus::ConnectFailed);
        false
    }
}

/// [`Client::websocket`]'s stored state: upstream's `websocket` flag (`Open`),
/// with the upgrade request in between.
#[derive(Clone, Copy)]
enum Upgrade {
    Http,
    Handshaking,
    Open,
}

/// Where a client is in a WebSocket upgrade ([`Client::websocket`]).
enum WebSocket<'a> {
    /// Requests and responses are HTTP: it can only send an upgrade request.
    Http(Http<'a>),
    /// `upgrade()` sent its request and awaits the 101, which opens it.
    Handshaking(Handshaking<'a>),
    /// A 101 named `websocket`: the socket carries frames.
    Open(Open<'a>),
}

/// A client speaking HTTP.
struct Http<'a>(&'a Client);

/// A client whose upgrade request awaits its 101.
struct Handshaking<'a>(&'a Client);

/// An open WebSocket client: the only one with frames.
#[derive(Clone, Copy)]
struct Open<'a>(&'a Client);

impl Http<'_> {
    /// `upgrade()` sends its request.
    fn upgrade(self) {
        self.0.websocket.set(Upgrade::Handshaking);
    }
}

impl Handshaking<'_> {
    /// The request failed, or its response wasn't a 101 naming `websocket`.
    fn fail(self) {
        self.0.websocket.set(Upgrade::Http);
    }
}

impl Open<'_> {
    /// The client connects again: its frames ended with the old socket.
    fn end(self) {
        self.0.websocket.set(Upgrade::Http);
    }

    /// `recv()`: the next frame.
    fn recv(self, call: &Call, timeout: f64) {
        let client = self.0;
        let Some(socket) = client.co() else {
            return call.set_bool(false);
        };
        let frame = client.ws.recv(socket, timeout);
        let kind = frame.kind();
        let empty = frame.bytes().is_some_and(<[u8]>::is_empty);
        call.set_owned(frame);
        if bailout::pending() {
            return;
        }
        if empty {
            client.close(true);
            return;
        }
        if kind == swoole_rs_zend::sys::IS_FALSE {
            let code = socket_error_properties(client.props(), socket);
            client.set_status(ErrorStatus::ServerReset);
            if code != libc::ETIMEDOUT {
                client.close(true);
            }
            return;
        }
        if kind == swoole_rs_zend::sys::IS_NULL {
            call.set_bool(false);
        }
    }

    /// `disconnect()`'s close frame.
    fn close(self, code: i64, reason: &Value) -> bool {
        self.push(
            reason,
            i64::from(Opcode::Close.code()),
            i64::from(FLAG_FIN),
            code,
        )
    }

    fn push(self, data: &Value, opcode: i64, flags: i64, code: i64) -> bool {
        let client = self.0;
        let Some(socket) = client.co() else {
            return false;
        };
        let result = client.ws.push(
            socket,
            data,
            opcode,
            flags,
            code,
            client.accept_websocket_compression.get(),
        );
        match result {
            Ok(()) => true,
            Err(PushError::Pack) if bailout::pending() => false,
            Err(PushError::Pack) => {
                swoole_rs_corebase::log::set_last_error(PACK_FAILED);
                let last = swoole_rs_corebase::log::last_error();
                client.props().long(c"errCode", i64::from(last));
                client
                    .props()
                    .bytes(c"errMsg", b"websocket frame pack failed");
                false
            }
            Err(PushError::Send) => {
                socket_error_properties(client.props(), socket);
                client.set_status(ErrorStatus::ServerReset);
                client.close(true);
                false
            }
        }
    }
}

impl Client {
    fn reset(&self) {
        if self.conn.response.get() == Response::Pending {
            self.conn.response.set(Response::Idle);
        }
        self.compress.set(Compress::None);
        drop(self.decoder.take());
        if self.has_upload_files.get() {
            self.props().null(c"uploadFiles");
        }
        if self.download_file.get().is_some()
            || self.download_name.with_taken(|name| name.is_some())
        {
            self.reset_download();
        }
    }

    fn reset_download(&self) {
        let fd = self.download_file.take();
        drop(self.download_name.take());
        self.download_offset.set(0);
        self.props().null(c"downloadFile");
        self.props().long(c"downloadOffset", 0);
        // Closing can yield, so detach the file before closing it.
        if let Some(fd) = fd {
            native::swoole_http_client_coro_file_close(fd);
        }
    }

    /// `close`: the socket's members must not be read after its close, which
    /// can free it (the close hook clears `socket`).
    fn close(&self, should_be_reset: bool) -> bool {
        let Some(socket) = self.co() else {
            return false;
        };
        if self.in_callback.get() {
            socket.with_net(|net| net.edit(SocketFields::defer_close));
            return true;
        }
        // The close hook may release the client's reference while another
        // coroutine is still returning through the socket's close barrier.
        let Some(_guard) = self.hold() else {
            return false;
        };
        self.props().bool(c"connected", false);
        if !socket.handle().close_stream(true) {
            socket_error_properties(self.props(), socket);
            return false;
        }
        if should_be_reset {
            self.reset();
        }
        true
    }

    /// Upstream's `send_yield` PHPT buffers a 64 MiB uncompressed response.
    fn buffered_body_limit(&self) -> usize {
        self.package_max_length.get().unwrap_or(64 * 1024 * 1024)
    }

    /// Temporarily move the response buffer out while PHP callbacks or file I/O can re-enter.
    fn with_body<R>(&self, f: impl FnOnce(&mut BoundedBytes) -> R) -> R {
        let mut body = self
            .body
            .replace(BoundedBytes::new(self.buffered_body_limit(), 0));
        let result = f(&mut body);
        self.body.set(body);
        result
    }

    /// `decompress_response`: decode a body chunk onto `body`.
    fn decompress(&self, input: &[u8]) -> Result<bool, usize> {
        if input.is_empty() {
            return Ok(false);
        }
        self.decoder
            .with_taken(|decoder| self.decode(decoder, input))
    }

    /// [`decompress`](Self::decompress) with the decoder, made here if none is.
    fn decode(&self, decoder: &mut Option<Decoder>, input: &[u8]) -> Result<bool, usize> {
        if decoder.is_none() {
            let compress = self.compress.get();
            let limit = self
                .package_max_length
                .get()
                .unwrap_or(swoole_rs_inflate::DEFAULT_BODY_LIMIT);
            let made = match compress {
                Compress::Gzip | Compress::Deflate => Ok(Decoder::Zlib(Inflate::new(
                    compress == Compress::Gzip,
                    limit,
                ))),
                Compress::Br => brotli::Decoder::new(limit).map(Decoder::Brotli),
                Compress::Zstd => zstd::Decoder::new(limit).map(Decoder::Zstd),
                Compress::None => Err(format!(
                    "HttpClient::decompress_response unknown compress method [{}]",
                    compress as c_int
                )),
            };
            match made {
                Ok(made) => *decoder = Some(made),
                Err(message) => {
                    native::swoole_http_client_coro_inflate_warning(&message);
                    return Ok(false);
                }
            }
        }
        let output = match decoder.as_mut() {
            Some(Decoder::Zlib(inflate)) => inflate.decode(input),
            Some(Decoder::Brotli(decoder)) => decoder.decode(input),
            Some(Decoder::Zstd(decoder)) => decoder.decode(input),
            None => return Ok(false),
        };
        match output {
            Ok(output) => {
                self.with_body(|body| body.append(output))?;
                Ok(true)
            }
            Err(DecodeError::Limit(limit)) => Err(limit),
            Err(DecodeError::Codec(_)) => Ok(false),
        }
    }
}

/// A response's decoder, made on its first compressed chunk.
enum Decoder {
    Zlib(Inflate),
    Brotli(brotli::Decoder),
    Zstd(zstd::Decoder),
}

impl Decoder {
    fn finished(&self) -> bool {
        match self {
            Self::Zlib(stream) => stream.finished(),
            Self::Brotli(stream) => stream.finished(),
            Self::Zstd(stream) => stream.finished(),
        }
    }
}

impl Drop for Client {
    /// Runs to the end even when a destructor the callable's release runs
    /// bails out; that bailout stays pending for the `free` handler to raise.
    fn drop(&mut self) {
        // `close(true)` without its property writes: Zend frees the object, which
        // no longer finds it (`Weak::owner`), and nothing reads them again.
        if let Some(socket) = self.co() {
            if self.in_callback.get() {
                socket.with_net(|net| net.edit(SocketFields::defer_close));
            } else {
                socket.close();
            }
        }
        drop(self.write_func.take());
        if let Some(fd) = self.download_file.take() {
            native::swoole_http_client_coro_file_close(fd);
        }
        // Emptied first, as the close hook does, in case releasing it runs the
        // hook; the conn, with its saved write buffer, goes with the client.
        let zsocket = self.conn.zsocket.take();
        drop(zsocket);
    }
}

/// An upload file's part: from memory (`addData`) or disk (`addFile`).
enum Source<'a> {
    Memory(&'a [u8]),
    Disk(&'a [u8], i64),
}

struct FilePart<'a> {
    name: &'a [u8],
    filename: &'a [u8],
    kind: &'a [u8],
    size: i64,
    source: Source<'a>,
}

impl<'a> FilePart<'a> {
    /// `name`, `filename`, `size` and `type` of an upload entry, as the first
    /// pass reads them: its part's size.
    fn sizes(file: &'a Value) -> Option<usize> {
        let file = file.array()?;
        let name = Self::field(file, b"name")?;
        let filename = Self::field(file, b"filename")?;
        let size = Self::field(file, b"size")?;
        let kind = Self::field(file, b"type")?;
        Some(request::file_length(
            Self::text(name).len(),
            Self::text(filename).len(),
            Self::text(kind).len(),
            Self::number(size),
        ))
    }

    /// The second pass's reading: content, or path and offset, then size and type.
    fn read(file: &'a Value) -> Option<Self> {
        let file = file.array()?;
        let name = Self::text(Self::field(file, b"name")?);
        let filename = Self::text(Self::field(file, b"filename")?);
        let source = if let Some(content) = Self::field(file, b"content") {
            Source::Memory(Self::text(content))
        } else {
            let path = Self::field(file, b"path")?;
            let offset = Self::field(file, b"offset")?;
            Source::Disk(Self::text(path), Self::number(offset))
        };
        let size = Self::number(Self::field(file, b"size")?);
        let kind = Self::text(Self::field(file, b"type")?);
        Some(Self {
            name,
            filename,
            kind,
            size,
            source,
        })
    }

    fn field(file: &'a Array, key: &[u8]) -> Option<&'a Value> {
        file.find(key)
    }

    /// `Z_STRVAL_P`/`Z_STRLEN_P`, which upstream assumes; a non-string is empty.
    fn text(value: &'a Value) -> &'a [u8] {
        value.bytes().unwrap_or_default()
    }

    /// `Z_LVAL_P`, which upstream assumes; a non-int is 0.
    fn number(value: &Value) -> i64 {
        if value.kind() == swoole_rs_zend::sys::IS_LONG {
            value.long()
        } else {
            0
        }
    }
}

fn on_header_value(hooks: &mut Hooks, name: &[u8], data: &[u8]) -> Flow {
    if informational(hooks.parser.status_code) {
        return Flow::Go;
    }
    let client = hooks.client;
    let mut scratch = [0; 64];
    let long;
    let name: &[u8] = if let Some(short) = scratch.get_mut(..name.len()) {
        short.copy_from_slice(name);
        short.make_ascii_lowercase();
        short
    } else {
        long = name.to_ascii_lowercase();
        &long
    };
    let end = data.iter().rposition(|byte| !matches!(byte, b' ' | b'\t'));
    let data = end.and_then(|last| data.get(..=last)).unwrap_or_default();
    hooks.props.edit_array(c"headers", |headers| {
        headers.merge(name, Owned::from(ZString::new(data)));
    });
    let status = hooks.parser.status_code;
    if name == b"content-encoding" {
        hooks.saw_encoding = true;
    } else if i32::from(status) == SWITCHING_PROTOCOLS && name == b"upgrade" {
        if request::token_list_contains(data, b"websocket") {
            client.switched();
        }
    } else if name == b"sec-websocket-extensions"
        && features() & 1 != 0
        && matches!(client.websocket(), WebSocket::Open(_))
        && client.ws.compression()
    {
        if request::contains_ignore_case(data, b"permessage-deflate") {
            client.accept_websocket_compression.set(true);
        }
    } else if name == b"set-cookie" {
        let props = hooks.props;
        props.edit_array(c"cookies", |cookies| {
            props.edit_array(c"set_cookie_headers", |headers| {
                parse_set_cookies(data, cookies, headers);
            })
        });
    }
    Flow::Go
}

fn add_stat(props: Props<'_>, key: &[u8], count: usize) {
    props.edit_array(c"stats", |stats| {
        let previous = stats
            .array()
            .and_then(|a| a.find(key))
            .and_then(Value::as_long)
            .unwrap_or_default();
        stats.insert_long(key, previous.saturating_add(count.c_cast()));
    });
}

fn on_body(hooks: &mut Hooks, data: &[u8]) -> Result<Flow, usize> {
    let client = hooks.client;
    if client.collect_stats.get() {
        add_stat(hooks.props, b"size_download", data.len());
    }
    let decoded = client.body_decompression.get() && client.compress.get() != Compress::None;
    if decoded
        && !client.decompress(data).inspect_err(|limit| {
            native::swoole_http_client_coro_inflate_warning(&format!(
                "decoded response exceeds {limit} bytes"
            ));
        })?
    {
        return Ok(Flow::Fail);
    }
    let callable = client.write_func.with_taken(|callable| callable.clone());
    if let Some(callable) = callable {
        let retval = Owned::default();
        let write = |chunk: &[u8]| {
            client.in_callback.set(true);
            client.call_write(&callable, chunk, &retval)
        };
        let result = if decoded {
            // Nested calls see an empty body while the callback consumes this chunk.
            let Some(result) = client.with_body(|body| {
                let result = (!body.as_ref().is_empty()).then(|| write(body.as_ref()));
                body.clear();
                result
            }) else {
                return Ok(Flow::Go);
            };
            result
        } else {
            let result = write(data);
            client.with_body(BoundedBytes::clear);
            result
        };
        client.in_callback.set(false);
        if result.is_err() {
            client.bailout.set(true);
        }
        hooks.write_aborted = retval.kind() == z::IS_FALSE;
        return Ok(if matches!(result, Ok(true)) && !hooks.write_aborted {
            Flow::Go
        } else {
            Flow::Fail
        });
    }
    if client.download_name.with_taken(|name| name.is_none()) {
        if !decoded {
            client.with_body(|body| body.append(data))?;
        }
        return Ok(Flow::Go);
    }
    if hooks.can_retry_download
        && matches!(
            i32::from(hooks.parser.status_code),
            BAD_GATEWAY | SERVICE_UNAVAILABLE
        )
    {
        // Validate intermediate responses but never write them into the target.
        client.with_body(BoundedBytes::clear);
        return Ok(Flow::Go);
    }
    // A plain download can write the parser's slice directly.
    let written = if decoded {
        client.with_body(|body| {
            let written = body.as_ref().is_empty() || write_download(client, body.as_ref());
            if written {
                body.clear();
            }
            written
        })
    } else {
        data.is_empty() || write_download(client, data)
    };
    Ok(if written { Flow::Go } else { Flow::Fail })
}

/// Append a body chunk to the download, opening its file first: whether it was written.
fn write_download(client: &Client, body: &[u8]) -> bool {
    if client.download_file.get().is_none() {
        let path = client
            .download_name
            .with_taken(|name| c_bytes(name.as_ref().map_or(&[][..], ZString::bytes)));
        let offset = client.download_offset.get();
        client
            .download_file
            .set(native::swoole_http_client_coro_file_open(&path, offset));
    }
    client
        .download_file
        .get()
        .is_some_and(|fd| native::swoole_http_client_coro_file_write(fd, body))
}

fn on_message_complete(hooks: &mut Hooks) -> Flow {
    if informational(hooks.parser.status_code) {
        return Flow::Pause;
    }
    let client = hooks.client;
    if client.body_decompression.get()
        && client.compress.get() != Compress::None
        && !client.head.get()
        && !matches!(
            i32::from(hooks.parser.status_code),
            NO_CONTENT | NOT_MODIFIED
        )
        && !client
            .decoder
            .with_taken(|state| state.as_ref().is_some_and(Decoder::finished))
    {
        return Flow::Fail;
    }
    if hooks.parser.upgrade && !matches!(client.websocket(), WebSocket::Open(_)) {
        hooks.parser.upgrade = false;
        return Flow::Pause;
    }
    let props = hooks.props;
    if client.download_file.get().is_none() {
        // Out of the client while the write can run PHP code.
        client.with_body(|body| props.bytes(c"body", body.as_ref()));
    } else {
        drop(client.download_name.take());
    }
    Flow::Pause
}

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_http_client_coro___construct, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client___construct, z::ZEND_ACC_PUBLIC;
        c"__destruct" => zim_swoole_http_client_coro___destruct, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client___destruct, z::ZEND_ACC_PUBLIC;
        c"set" => zim_swoole_http_client_coro_set, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_set, z::ZEND_ACC_PUBLIC;
        c"getDefer" => zim_swoole_http_client_coro_getDefer, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getDefer, z::ZEND_ACC_PUBLIC;
        c"setDefer" => zim_swoole_http_client_coro_setDefer, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_setDefer, z::ZEND_ACC_PUBLIC;
        c"setMethod" => zim_swoole_http_client_coro_setMethod, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_setMethod, z::ZEND_ACC_PUBLIC;
        c"setHeaders" => zim_swoole_http_client_coro_setHeaders, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_setHeaders, z::ZEND_ACC_PUBLIC;
        c"setBasicAuth" => zim_swoole_http_client_coro_setBasicAuth, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_setBasicAuth, z::ZEND_ACC_PUBLIC;
        c"setCookies" => zim_swoole_http_client_coro_setCookies, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_setCookies, z::ZEND_ACC_PUBLIC;
        c"setData" => zim_swoole_http_client_coro_setData, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_setData, z::ZEND_ACC_PUBLIC;
        c"addFile" => zim_swoole_http_client_coro_addFile, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_addFile, z::ZEND_ACC_PUBLIC;
        c"addData" => zim_swoole_http_client_coro_addData, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_addData, z::ZEND_ACC_PUBLIC;
        c"execute" => zim_swoole_http_client_coro_execute, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_execute, z::ZEND_ACC_PUBLIC;
        c"getpeername" => zim_swoole_http_client_coro_getpeername, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getpeername, z::ZEND_ACC_PUBLIC;
        c"getsockname" => zim_swoole_http_client_coro_getsockname, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getsockname, z::ZEND_ACC_PUBLIC;
        c"get" => zim_swoole_http_client_coro_get, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_get, z::ZEND_ACC_PUBLIC;
        c"post" => zim_swoole_http_client_coro_post, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_post, z::ZEND_ACC_PUBLIC;
        c"download" => zim_swoole_http_client_coro_download, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_download, z::ZEND_ACC_PUBLIC;
        c"getBody" => zim_swoole_http_client_coro_getBody, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getBody, z::ZEND_ACC_PUBLIC;
        c"getHeaders" => zim_swoole_http_client_coro_getHeaders, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getHeaders, z::ZEND_ACC_PUBLIC;
        c"getCookies" => zim_swoole_http_client_coro_getCookies, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getCookies, z::ZEND_ACC_PUBLIC;
        c"getStatusCode" => zim_swoole_http_client_coro_getStatusCode, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getStatusCode, z::ZEND_ACC_PUBLIC;
        c"getHeaderOut" => zim_swoole_http_client_coro_getHeaderOut, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getHeaderOut, z::ZEND_ACC_PUBLIC;
        c"getPeerCert" => zim_swoole_http_client_coro_getPeerCert, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_getPeerCert, z::ZEND_ACC_PUBLIC;
        c"upgrade" => zim_swoole_http_client_coro_upgrade, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_upgrade, z::ZEND_ACC_PUBLIC;
        c"push" => zim_swoole_http_client_coro_push, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_push, z::ZEND_ACC_PUBLIC;
        c"recv" => zim_swoole_http_client_coro_recv, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_recv, z::ZEND_ACC_PUBLIC;
        c"close" => zim_swoole_http_client_coro_close, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_close, z::ZEND_ACC_PUBLIC;
        c"ping" => zim_swoole_http_client_coro_ping, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_ping, z::ZEND_ACC_PUBLIC;
        c"disconnect" => zim_swoole_http_client_coro_disconnect, &http_client_coro::arginfo_class_Swoole_Coroutine_Http_Client_disconnect, z::ZEND_ACC_PUBLIC;
    ];
}

/// MINIT, as `php_swoole_http_client_coro_minit` did: the class (and short
/// name), the `SensitiveParameter` on `setBasicAuth`'s password, the
/// properties, the exception class and the error-status constants.
/// # Errors
/// A registration bailed out.
pub fn http_client_minit(minit: &Minit) -> Result<(), Bailout> {
    let shortname = swoole_rs_phpswoole::globals().use_shortname.get();
    FEATURES.store(swoole_rs_phpswoole::codecs(), Ordering::Relaxed);
    minit.register_object::<Data>(c"Swoole\\Coroutine\\Http\\Client", METHODS.table(), 0);
    if shortname {
        minit.alias(&CLIENT, c"Co\\Http\\Client")?;
    }
    minit.sensitive_parameter(Some(&CLIENT), c"setbasicauth", 1);
    let public = ZEND_ACC_PUBLIC;
    minit.property_null(&CLIENT, c"socket", public);
    minit.property_long(&CLIENT, c"errCode", 0, public);
    minit.property_string(&CLIENT, c"errMsg", c"", public);
    minit.property_bool(&CLIENT, c"connected", false, public);
    minit.property_string(&CLIENT, c"host", c"", public);
    minit.property_long(&CLIENT, c"port", 0, public);
    minit.property_bool(&CLIENT, c"ssl", false, public);
    for name in [
        c"setting",
        c"requestMethod",
        c"requestHeaders",
        c"requestBody",
        c"uploadFiles",
        c"downloadFile",
        c"stats",
    ] {
        minit.property_null(&CLIENT, name, public);
    }
    minit.property_long(&CLIENT, c"downloadOffset", 0, public);
    minit.property_long(&CLIENT, c"statusCode", 0, public);
    for name in [c"headers", c"set_cookie_headers", c"cookies"] {
        minit.property_null(&CLIENT, name, public);
    }
    minit.property_string(&CLIENT, c"body", c"", public);
    minit.register_child(
        &EXCEPTION,
        c"Swoole\\Coroutine\\Http\\Client\\Exception",
        swoole_rs_zend::arginfo::Table::NONE,
        minit.parent(swoole_rs_phpswoole::exception()),
        |_, _| {},
    );
    if shortname {
        minit.alias(&EXCEPTION, c"Co\\Http\\Client\\Exception")?;
    }
    for (status, name) in ErrorStatus::ALL {
        minit.long_constant(name, status.code());
    }
    Ok(())
}

/// `http_client_coro_get_client`: the constructed client; else Swoole's fatal
/// error, and the method returns.
fn client<'c>(call: &'c Call<'_>) -> Option<&'c Client> {
    let client = call.custom::<Data>().and_then(|data| data.client.get());
    if client.is_none() {
        crate::native::unconstructed();
    }
    client
}

/// `__construct(string $host, int $port = 0, bool $ssl = false)`.
fn construct(call: &Call) {
    let parsed = call
        .arity(1, 3)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?, call.bool(3, false)?)));
    let Ok((host, port, ssl)) = parsed else {
        return call.set_bool(false);
    };
    let object = call.this_value().and_then(Weak::of);
    let (Some(data), Some(object)) = (call.custom::<Data>(), object) else {
        return call.set_bool(false);
    };
    if data.client.get().is_some() {
        call.throw_constructed_twice();
        return call.set_bool(false);
    }
    if let Some(props) = props::this(call) {
        props.bytes(c"host", host);
        props.bool(c"ssl", ssl);
    }
    if host.is_empty() {
        call.throw(&EXCEPTION, c"host is empty", i64::from(libc::EINVAL));
        return call.set_bool(false);
    }
    if !host.starts_with(b"unix:/") && u16::try_from(port).is_err() {
        call.throw(
            &EXCEPTION,
            c"The port is invalid",
            i64::from(INVALID_PARAMS),
        );
        return call.set_bool(false);
    }
    let client = Client::new(object, host, port, ssl);
    let port = i64::from(client.port);
    drop(data.client.set(client));
    if let Some(props) = props::this(call) {
        props.long(c"port", port);
    }
}

fn destruct(_call: &Call) {}

/// `set(array $settings): bool`.
fn set(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let Ok(settings) = call.arity(1, 1).and_then(|()| call.array(1)) else {
        return call.set_bool(false);
    };
    // Kept to the end: the destructor of a `write_func` this replaces may call set()
    // again, and finds this one complete.
    let _replaced = client.write_func.with_taken(|callable| callable.clone());
    if !client.apply_setting(settings, true) {
        swoole_rs_phpswoole::invalid_setting(c"failed to apply HTTP client settings");
        return;
    }
    crate::net::merge_setting(call, &CLIENT, settings);
    call.set_bool(true);
}

fn get_defer(call: &Call) {
    if let Some(client) = client(call) {
        call.set_bool(client.defer.get());
    }
}

/// `setDefer(bool $defer = true): bool`.
fn set_defer(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let Ok(defer) = call.arity(0, 1).and_then(|()| call.bool(1, true)) else {
        return call.set_bool(false);
    };
    client.defer.set(defer);
    call.set_bool(true);
}

/// `setMethod(string $method): bool`.
fn set_method(call: &Call) {
    let Ok(method) = call.arity(1, 1).and_then(|()| call.string(1, b"")) else {
        return call.set_bool(false);
    };
    if let Some(props) = props::this(call) {
        props.bytes(c"requestMethod", method);
    }
    call.set_bool(true);
}

/// `Z_PARAM_ARRAY_EX(.., 0, 1)` then a property update: the stored array is
/// the argument, separated.
fn set_array_property(call: &mut Call, name: &CStr) {
    if call.arity(1, 1).and_then(|()| call.array(1)).is_err()
        || call.edit_arg_array(1, |array| array.separate().is_some()) != Some(true)
    {
        return call.set_bool(false);
    }
    if let (Some(props), Some(array)) = (props::this(call), call.value(1)) {
        props.value(name, array);
    }
    call.set_bool(true);
}

fn set_headers(call: &mut Call) {
    set_array_property(call, c"requestHeaders");
}

fn set_cookies(call: &mut Call) {
    set_array_property(call, c"cookies");
}

/// `setBasicAuth(string $username, string $password): void`.
fn set_basic_auth(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let parsed = call
        .arity(2, 2)
        .and_then(|()| Ok((call.string(1, b"")?, call.string(2, b"")?)));
    let Ok((username, password)) = parsed else {
        return call.set_bool(false);
    };
    client.set_basic_auth(username, password);
}

/// Set the request body after checking its PHP type.
fn set_data(call: &Call) {
    let Some(data) = call.arity(1, 2).ok().and(call.value(1)) else {
        return call.set_bool(false);
    };
    let Ok(length) = call.long_or_null(2) else {
        return;
    };
    let data = data.referred();
    if !matches!(data.kind(), z::IS_ARRAY | z::IS_STRING | z::IS_RESOURCE) {
        let message = format!(
            "must be of type array|string|resource, {} given",
            data.type_name().to_string_lossy()
        );
        return call.argument_type_error(1, &CString::new(message).unwrap_or_default());
    }
    if length.is_some_and(|n| n < 0) {
        return call.argument_value_error(2, c"must be greater than or equal to 0");
    }
    call.set_bool(client(call).is_some_and(|client| set_request_body(client, data, length)));
}

/// The upload entry `addFile` and `addData` append.
fn add_upload(call: &Call, entry: &[(&CStr, Upload<'_>)]) {
    let mut file = OwnedArray::default();
    for (key, item) in entry {
        match item {
            Upload::String(text) => file.insert(key.to_bytes(), Owned::string((*text).to_owned())),
            Upload::Text(text) => file.insert_bytes(key.to_bytes(), Some(text)),
            Upload::Number(number) => file.insert_long(key.to_bytes(), *number),
        }
    }
    let Some(props) = props::this(call) else {
        return call.set_bool(false);
    };
    // The next-index insert fails once the array's next key would pass
    // `ZEND_LONG_MAX`; upstream returns false then.
    let count = |files: &ArrayMut| files.array().map_or(0, Array::count);
    let added = props.edit_array(c"uploadFiles", |files| {
        let before = count(files);
        files.push(file.into_owned());
        count(files) > before
    });
    call.set_bool(added.unwrap_or(false));
}

enum Upload<'a> {
    String(&'a ZStr),
    Text(&'a [u8]),
    Number(i64),
}

/// `addFile(string $path, string $name, ?string $type = null, ?string $filename = null, int $offset = 0, int $length = 0): bool`.
fn add_file(call: &Call) {
    let parsed = call.arity(2, 6).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.string(2, b"")?,
            call.string(3, b"")?,
            (call.num_args() >= 4)
                .then(|| call.string(4, b""))
                .transpose()?,
            call.long(5, 0)?,
            call.long(6, 0)?,
        ))
    });
    let Ok((path, name, mut kind, filename, offset, mut length)) = parsed else {
        return call.set_bool(false);
    };
    if props::this(call).is_some_and(|props| !allows_multipart(&property(props, c"requestBody"))) {
        return;
    }
    if !nonnegative_file_argument("offset", offset) || !nonnegative_file_argument("length", length)
    {
        return call.set_bool(false);
    }
    let c_path = c_bytes(path);
    let Some(stat) = swoole_rs_corebase::sys::stat(&c_path) else {
        let message = [&b"stat("[..], c_path.to_bytes(), b") failed"].concat();
        sys_error(&message);
        return call.set_bool(false);
    };
    let size = stat.st_size;
    if size == 0 {
        let shown = filename.map_or(&b"(null)"[..], |filename| filename);
        let message = [&b"cannot send empty file["[..], shown, b"]"].concat();
        sys_error(&message);
        return call.set_bool(false);
    }
    if size <= offset {
        let message = format!("parameter $offset[{offset}] exceeds the file size");
        warn(false, &CString::new(message).unwrap_or_default());
        return call.set_bool(false);
    }
    if length > size - offset {
        let message = format!("parameter $length[{length}] exceeds the file size");
        sys_error(message.as_bytes());
        return call.set_bool(false);
    }
    if length == 0 {
        length = size - offset;
    }
    let guessed;
    if kind.is_empty() {
        guessed = swoole_rs_phpswoole::mime_type(c_path.to_bytes());
        kind = &guessed;
    }
    let filename = if let Some(filename) = filename.filter(|filename| !filename.is_empty()) {
        filename
    } else {
        let path = c_path.to_bytes();
        path.iter()
            .rposition(|&b| b == b'/')
            .and_then(|slash| path.get(slash + 1..))
            .unwrap_or(path)
    };
    add_upload(
        call,
        &[
            (c"path", Upload::Text(path)),
            (c"name", Upload::Text(name)),
            (c"filename", Upload::Text(filename)),
            (c"type", Upload::Text(kind)),
            (c"size", Upload::Number(length)),
            (c"offset", Upload::Number(offset)),
        ],
    );
}

/// `addData(string $data, string $name, ?string $type = null, ?string $filename = null): bool`.
fn add_data(call: &Call) {
    let parsed = call.arity(2, 4).and_then(|()| {
        Ok((
            call.zstr(1)?,
            call.string(2, b"")?,
            call.string(3, b"")?,
            call.string(4, b"")?,
        ))
    });
    let Ok((Some(data), name, kind, filename)) = parsed else {
        return call.set_bool(false);
    };
    if props::this(call).is_some_and(|props| !allows_multipart(&property(props, c"requestBody"))) {
        return;
    }
    let kind = if kind.is_empty() {
        &b"application/octet-stream"[..]
    } else {
        kind
    };
    let filename = if filename.is_empty() { name } else { filename };
    let size = i64::try_from(data.bytes().len()).unwrap_or(i64::MAX);
    add_upload(
        call,
        &[
            (c"content", Upload::String(data)),
            (c"name", Upload::Text(name)),
            (c"filename", Upload::Text(filename)),
            (c"type", Upload::Text(kind)),
            (c"size", Upload::Number(size)),
        ],
    );
}

/// The result of a method that can run `write_func`: whether it bailed out.
fn finish(client: &Client, call: &Call, result: bool) -> bool {
    let bailout = client.bailout.take();
    if !bailout {
        call.set_bool(result);
    }
    bailout
}

/// The path argument of `execute`, `get`, `upgrade`.
fn path_arg<'c>(call: &'c Call<'_>) -> Option<&'c [u8]> {
    let path = call.arity(1, 1).and_then(|()| call.string(1, b"")).ok();
    if path.is_none() {
        call.set_bool(false);
    }
    path
}

/// The last step of a method that can run PHP: a bailout its `write_func`
/// callback left goes on, as any other deferred bailout, once the handler's
/// frames are gone.
fn settle(bailed: bool) {
    if bailed {
        Bailout.defer();
    }
}

fn execute(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let Some(path) = path_arg(call) else {
        return;
    };
    if !client.can_start_request() {
        return call.set_bool(false);
    }
    let result = client.exec(path);
    settle(finish(client, call, result));
}

fn get(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let Some(path) = path_arg(call) else {
        return;
    };
    if !client.can_start_request() {
        return call.set_bool(false);
    }
    client.props().bytes(c"requestMethod", b"GET");
    let result = client.exec(path);
    settle(finish(client, call, result));
}

/// `post(string $path, mixed $data): bool`.
fn post(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let Ok(path) = call.arity(2, 2).and_then(|()| call.string(1, b"")) else {
        call.set_bool(false);
        return;
    };
    if !client.can_start_request() {
        return call.set_bool(false);
    }
    client.props().bytes(c"requestMethod", b"POST");
    if let Some(data) = call.value(2)
        && !set_request_body(client, data, None)
    {
        return;
    }
    let result = client.exec(path);
    settle(finish(client, call, result));
}

/// `download(string $path, string $file, int $offset = 0): bool`.
fn download(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let parsed = call
        .arity(2, 3)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(3, 0)?)));
    let Ok((path, offset)) = parsed else {
        call.set_bool(false);
        return;
    };
    if !nonnegative_file_argument("offset", offset) || !client.can_start_request() {
        return call.set_bool(false);
    }
    if let Some(file) = call.value(2) {
        client.props().value(c"downloadFile", file);
    }
    client.props().long(c"downloadOffset", offset);
    let result = client.exec(path);
    settle(finish(client, call, result));
}

fn upgrade(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let Some(path) = path_arg(call) else {
        return;
    };
    if !client.can_start_request() {
        return call.set_bool(false);
    }
    let result = client.upgrade(path);
    settle(finish(client, call, result));
}

/// `recv(float $timeout = 0)`: a WebSocket frame, or the deferred response.
fn recv(call: &Call) {
    settle(receive(call));
}

/// [`recv`]: whether `write_func` bailed out.
fn receive(call: &Call) -> bool {
    let Some(client) = client(call) else {
        return false;
    };
    if !client.is_available() {
        call.set_bool(false);
        return false;
    }
    let Ok(timeout) = call.arity(0, 1).and_then(|()| call.double(1, 0.0)) else {
        call.set_bool(false);
        return false;
    };
    let _hold = client.hold();
    let received = client.receiving(|parser| {
        if let WebSocket::Open(open) = client.websocket() {
            open.recv(call, timeout);
            return None;
        }
        Some(client.recv_response(parser, timeout, false))
    });
    match received {
        Some(None) => false,
        Some(Some(result)) => finish(client, call, result),
        None => finish(client, call, false),
    }
}

/// `push(mixed $data, int $opcode = TEXT, int $flags = FIN): bool`.
fn push(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let parsed = call
        .arity(1, 3)
        .and_then(|()| call.long(2, i64::from(Opcode::Text.code())));
    let Ok(opcode) = parsed else {
        return call.set_bool(false);
    };
    let flags = call
        .value(3)
        .filter(|flags| !flags.is_null())
        .map_or(i64::from(FLAG_FIN), Value::long);
    let Some(data) = call.value(1) else {
        return call.set_bool(false);
    };
    let _hold = client.hold();
    let result = client.with_open(|open| open.push(data, opcode, flags & FLAGS_ALL, CLOSE_NORMAL));
    call.set_bool(result);
}

/// `close(): bool`.
fn close(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    let Some(_hold) = client.hold() else {
        // A failed request already closed its socket; keep its error.
        if client.get_long(c"errCode") == 0 {
            set_error_properties(client.props(), NO_CONNECTION, &strerror(NO_CONNECTION));
        }
        return call.set_bool(false);
    };
    let result = client.close(true);
    call.set_bool(result);
}

fn get_body(call: &Call) {
    return_property(call, c"body");
}

fn get_headers(call: &Call) {
    return_property(call, c"headers");
}

fn get_cookies(call: &Call) {
    return_property(call, c"cookies");
}

fn get_status_code(call: &Call) {
    return_property(call, c"statusCode");
}

/// `getHeaderOut(): string|false`: the request head last written.
fn get_header_out(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    // The buffer the socket's close left, which the conn keeps until the next close.
    let respond = |data: &[u8]| match swoole_rs_http::header_delimiter(data) {
        Some(end) if end > 0 => call.set_bytes(data.get(..end).unwrap_or(data)),
        _ => call.set_bool(false),
    };
    client
        .conn
        .written
        .with_taken(|written| match (client.co(), written.buffer()) {
            (Some(socket), _) => socket.with_write_buffer(|buffer| respond(buffer.view())),
            (None, Some(buffer)) => respond(buffer.view()),
            (None, None) => call.set_bool(false),
        });
}

/// `getsockname(): array|false`.
fn getsockname(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let Some(socket) = client.co() else {
        return call.set_bool(false);
    };
    if !socket.getsockname() {
        socket_error_properties(client.props(), socket);
        return call.set_bool(false);
    }
    let (address, port) = socket.address();
    set_endpoint(call, &address, port);
}

fn set_endpoint(call: &Call, address: &CStr, port: c_int) {
    let mut endpoint = OwnedArray::default();
    endpoint.insert_bytes(b"address", Some(address.to_bytes()));
    endpoint.insert_long(b"port", i64::from(port));
    call.set_owned(endpoint.into_owned());
}

/// `getpeername(): array|false`.
fn getpeername(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let Some(socket) = client.co() else {
        return call.set_bool(false);
    };
    let Some((address, port)) = socket.getpeername() else {
        socket_error_properties(client.props(), socket);
        return call.set_bool(false);
    };
    set_endpoint(call, &address, port);
}

/// `getPeerCert(): string|false`.
fn get_peer_cert(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    if !client.is_available() {
        return call.set_bool(false);
    }
    let Some(socket) = client.co() else {
        return call.set_bool(false);
    };
    let cert = socket.peer_cert_pem();
    if cert.is_empty() {
        socket_error_properties(client.props(), socket);
        return call.set_bool(false);
    }
    call.set_bytes(&cert);
}

/// The payload of `ping` and `disconnect`: the argument, or the empty string.
fn payload(data: Option<&ZStr>) -> Owned {
    Owned::from(data.map_or_else(|| ZString::new(b""), ZStr::to_owned))
}

/// `ping(string $data = ''): bool`.
fn ping(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    if !client.is_available() || !matches!(client.websocket(), WebSocket::Open(_)) {
        return call.set_bool(false);
    }
    let Ok(data) = call.arity(0, 1).and_then(|()| call.zstr(1)) else {
        return call.set_bool(false);
    };
    let result = client.with_open(|open| {
        open.push(
            &payload(data),
            i64::from(Opcode::Ping.code()),
            i64::from(FLAG_FIN),
            CLOSE_NORMAL,
        )
    });
    call.set_bool(result);
}

/// `disconnect(int $code = 1000, string $reason = ''): bool`: push a close
/// frame, then close regardless.
fn disconnect(call: &Call) {
    let Some(client) = client(call) else {
        return;
    };
    if !client.is_available() || !matches!(client.websocket(), WebSocket::Open(_)) {
        return call.set_bool(false);
    }
    let parsed = call
        .arity(0, 2)
        .and_then(|()| Ok((call.long(1, CLOSE_NORMAL)?, call.zstr(2)?)));
    let Ok((code, reason)) = parsed else {
        return call.set_bool(false);
    };
    let result = client.with_open(|open| open.close(code, &payload(reason)));
    call.set_bool(result);
    client.close(true);
}

swoole_rs_zend::handlers! {
    zim_swoole_http_client_coro___construct => construct;
    zim_swoole_http_client_coro_execute => execute;
    zim_swoole_http_client_coro_get => get;
    zim_swoole_http_client_coro_post => post;
    zim_swoole_http_client_coro_download => download;
    zim_swoole_http_client_coro_upgrade => upgrade;
    zim_swoole_http_client_coro_recv => recv;
    zim_swoole_http_client_coro___destruct => destruct;
    zim_swoole_http_client_coro_set => set;
    zim_swoole_http_client_coro_getDefer => get_defer;
    zim_swoole_http_client_coro_setDefer => set_defer;
    zim_swoole_http_client_coro_setMethod => set_method;
    zim_swoole_http_client_coro_setHeaders => set_headers;
    zim_swoole_http_client_coro_setBasicAuth => set_basic_auth;
    zim_swoole_http_client_coro_setCookies => set_cookies;
    zim_swoole_http_client_coro_setData => set_data;
    zim_swoole_http_client_coro_addFile => add_file;
    zim_swoole_http_client_coro_addData => add_data;
    zim_swoole_http_client_coro_getsockname => getsockname;
    zim_swoole_http_client_coro_getpeername => getpeername;
    zim_swoole_http_client_coro_getBody => get_body;
    zim_swoole_http_client_coro_getHeaders => get_headers;
    zim_swoole_http_client_coro_getCookies => get_cookies;
    zim_swoole_http_client_coro_getStatusCode => get_status_code;
    zim_swoole_http_client_coro_getHeaderOut => get_header_out;
    zim_swoole_http_client_coro_getPeerCert => get_peer_cert;
    zim_swoole_http_client_coro_push => push;
    zim_swoole_http_client_coro_close => close;
    zim_swoole_http_client_coro_ping => ping;
    zim_swoole_http_client_coro_disconnect => disconnect;
}
