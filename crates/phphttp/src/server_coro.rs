//! `Swoole\Coroutine\Http\Server`: registration, the object and upstream's
//! `swoole::coroutine::HttpServer` (handlers, connections, settings),
//! `__construct`, `set`, `handle`, `start`, `shutdown`, the per-connection
//! request loop (`onAccept`), HTTP/2 on a connection and its request
//! dispatch, over the coroutine sockets through `phpruntime::co`.
use crate::{
    context::{self, CompressionTypes, Ctx, Hold},
    host,
    parse::{self, Key, Property, add_field, add_protocol, parse_request},
    server::{Callable, NO_THEN, call_handler},
    websocket,
};
use std::{
    cell::{Cell, OnceCell},
    ffi::{CString, c_int},
    rc::Rc,
};
use swoole_rs_corebase::buffer::string::StringBuffer as Buffer;
use swoole_rs_corebase::constants::{
    HTTP2_PREFACE, SW_COMPRESSION_MIN_LENGTH_DEFAULT, SW_HTTP_100_CONTINUE_PACKET, SW_Z_BEST_SPEED,
};
use swoole_rs_corebase::reactor::Events;
use swoole_rs_corebase::{CCast, CellExt};
use swoole_rs_hooks::{co_socket::Co, packet::recv_packet, socket_members::Receive};
use swoole_rs_http::llhttp::{HPE_OK, HPE_PAUSED_H2_UPGRADE};
use swoole_rs_http::status::{BAD_REQUEST, NOT_FOUND, REQUEST_ENTITY_TOO_LARGE};
use swoole_rs_http2::FRAME_HEADER_SIZE as HTTP2_FRAME_HEADER_SIZE;
use swoole_rs_httpbindings::Setting;
use swoole_rs_phpclients::{NewSocket, get_socket, is_socket_closed, socket_settings};
use swoole_rs_phpstubs::http_server_coro;
use swoole_rs_phpswoole::SocketSettings;
use swoole_rs_phpswoole::{MinitArgs, invalid_setting, nonnegative_setting, setting_ok};
use swoole_rs_zend::{
    Array, ArrayMut, Call, Custom, CustomClass, Key as ArrayKey, Minit, Owned, OwnedArray, Props,
    Value, ZString, Zvals, bailout, handlers,
    host::callable::FrameCallable,
    method_table,
    sys::{self as z, ZEND_ACC_FINAL, ZEND_ACC_PUBLIC, zend_long},
};

static SERVER: CustomClass<Data> = CustomClass::new();

/// The server created by `__construct` and dropped with the PHP object.
struct Data(OnceCell<HttpServer>);

impl Custom for Data {
    // SAFETY: trace visits the client array and each exclusively held callable once.
    const TRACE: Option<swoole_rs_zend::GcTrace<Self>> =
        Some(unsafe { swoole_rs_zend::GcTrace::new(Self::trace) });

    fn class() -> &'static CustomClass<Self> {
        &SERVER
    }

    fn new() -> Self {
        Self(OnceCell::new())
    }
}

impl Data {
    fn trace(&self, roots: &mut swoole_rs_zend::GcRoots) {
        use swoole_rs_zend::Refs as _;
        if let Some(server) = self.0.get() {
            server.clients.with_taken(|clients| roots.owned(clients));
            server.default_handler.trace(roots);
            server.handlers.with_taken(|handlers| {
                for (_, handler) in handlers {
                    handler.trace(roots);
                }
            });
        }
    }
}

/// Upstream's `swoole::coroutine::HttpServer`. Its connections' coroutines
/// share it, so every field that changes is a cell; one that isn't `Copy` is
/// taken out and put back around code that neither yields nor runs PHP.
struct HttpServer {
    /// The listening coroutine socket.
    socket: Co,
    /// The same socket, which the server owns, as crates/phpclients' handle:
    /// for its accept and its length callable, and freed in the drop.
    listener: Option<NewSocket>,
    /// `handlers`, by pattern, in the order they were first set. Upstream's
    /// `std::unordered_map` leaves the order among overlapping prefixes to
    /// the standard library's hashing; registration order is ours.
    handlers: Cell<Vec<(Vec<u8>, Rc<Callable>)>>,
    /// `default_handler`: the `/` handler.
    default_handler: Cell<Option<Rc<Callable>>>,
    running: Cell<bool>,
    /// The connections, by the coroutine serving each.
    clients: Cell<Owned>,
    parse_cookie: Cell<bool>,
    parse_post: Cell<bool>,
    parse_files: Cell<bool>,
    compression: Cell<bool>,
    compression_level: Cell<i8>,
    compression_min_length: Cell<u32>,
    /// `http_compression_types`, once set.
    compression_types: Cell<Option<CompressionTypes>>,
    /// `WebSocketSettings` (`websocket::` bits): `start` always applies them,
    /// so the contexts see a server's.
    websocket_settings: Cell<u8>,
    upload_tmp_dir: Cell<Rc<CString>>,
    /// `connection_max_memory` (ours, #6022): the bytes one connection's HTTP/2
    /// session and streams may hold together, as the server ports' setting.
    connection_max_memory: Cell<u32>,
}

impl HttpServer {
    /// Each connection's memory budget (`connection_max_memory`).
    fn connection_budget(&self) -> swoole_rs_corebase::buffer::Budget {
        swoole_rs_corebase::buffer::Budget::new(self.connection_max_memory.get())
    }

    fn new(listener: NewSocket) -> Self {
        Self {
            socket: listener.co().handle(),
            listener: Some(listener),
            handlers: Cell::default(),
            default_handler: Cell::default(),
            running: Cell::new(true),
            clients: Cell::new(OwnedArray::default().into_owned()),
            parse_cookie: Cell::new(true),
            parse_post: Cell::new(true),
            parse_files: Cell::new(false),
            compression: Cell::new(true),
            compression_level: Cell::new(SW_Z_BEST_SPEED.c_cast::<i8>()),
            compression_min_length: Cell::new(SW_COMPRESSION_MIN_LENGTH_DEFAULT),
            compression_types: Cell::default(),
            websocket_settings: Cell::new(websocket::IN_SERVER),
            upload_tmp_dir: Cell::new(Rc::new(c"/tmp".to_owned())),
            connection_max_memory: Cell::new(swoole_rs_corebase::buffer::Budget::DEFAULT.limit()),
        }
    }

    /// `WebSocket::apply_setting(hs->websocket_settings, vht, true)`, the
    /// settings a coroutine server's contexts read.
    fn apply_websocket(&self, table: &Array) {
        let mut bits = self.websocket_settings.get();
        let mut flag = |key: &[u8], bit: u8| {
            if let Some(found) = table.get(key) {
                if found.truthy() {
                    bits |= bit;
                } else {
                    bits &= !bit;
                }
            }
        };
        if websocket::has_zlib() {
            flag(b"websocket_compression", websocket::SETTING_COMPRESSION);
        }
        flag(b"open_websocket_close_frame", websocket::OPEN_CLOSE_FRAME);
        flag(b"open_websocket_ping_frame", websocket::OPEN_PING_FRAME);
        flag(b"open_websocket_pong_frame", websocket::OPEN_PONG_FRAME);
        self.websocket_settings.set(bits | websocket::IN_SERVER);
    }

    /// `edit` of the connections array, lent out of its slot.
    fn clients(&self, edit: impl FnOnce(&mut ArrayMut)) {
        self.clients.with_taken(|clients| {
            if let Some(array) = clients.array_mut() {
                edit(array);
            }
        });
    }

    /// `set_handler`: `handle` replaces the pattern's handler, if any.
    fn set_handler(&self, pattern: &[u8], handle: Rc<Callable>) -> Result<(), bailout::Bailout> {
        if pattern == b"/" {
            drop(self.default_handler.replace(Some(handle)));
        } else {
            let old = self.handlers.with_taken(|handlers| {
                if let Some(entry) = handlers.iter_mut().find(|(known, _)| known == pattern) {
                    Some(std::mem::replace(&mut entry.1, handle))
                } else {
                    handlers.push((pattern.to_vec(), handle));
                    None
                }
            });
            // A replaced handler may run PHP as it drops. Restore the list first.
            drop(old);
        }
        bailout::outcome(())
    }

    /// `get_handler`: the callable for the request's path, if any.
    fn handler(&self, mut context: Ctx) -> Option<Rc<Callable>> {
        let path = crate::parse::request_path(&context.state().request);
        self.handlers
            .with_taken(|handlers| {
                handlers
                    .iter()
                    .find(|(pattern, _)| swoole_rs_httpbindings::handler_matches(path, pattern))
                    .map(|(_, handle)| handle.clone())
            })
            .or_else(|| self.default_handler.with_taken(|handler| handler.clone()))
    }

    /// `create_context`: the settings, the socket and the parser.
    fn context(&self, socket: Co, zconn: &Value) -> Hold {
        let hold = context::context_new(i64::from(socket.sock_fd()));
        let mut context = hold.ctx();
        crate::parse::init_request_parser(context);
        if let Some(response) = context.state().response.zobject.props() {
            response.value(c"socket", zconn);
        }
        context::bind(context.state(), zconn);
        let state = context.state();
        self.compression_types
            .with_taken(|types| state.compression_types.clone_from(types));
        state.upload_tmp_dir = Some(self.upload_tmp_dir.with_taken(|dir| Rc::clone(dir)));
        state.websocket_settings = self.websocket_settings.get();
        state.parse_body = self.parse_post.get();
        state.parse_cookie = self.parse_cookie.get();
        state.parse_files = self.parse_files.get();
        if crate::parse::enabled_codecs() != 0 {
            state.enable_compression = self.compression.get();
            state.compression_level = self.compression_level.get();
            state.compression_min_length = self.compression_min_length.get();
        }
        hold
    }
}

impl Drop for HttpServer {
    fn drop(&mut self) {
        // Releasing a handler defers what it raises.
        drop(self.default_handler.take());
        drop(self.handlers.take());
        if let Some(listener) = self.listener.take() {
            // Each connection frees its own copy (`Co::accept`); the listener
            // owns the original.
            bailout::defer(listener.co().free_length_callable());
            bailout::defer(listener.free());
        }
    }
}

/// `SW_BUFFER_SIZE_BIG`.
const BUFFER_SIZE_BIG: usize = swoole_rs_corebase::constants::SW_BUFFER_SIZE_BIG as usize;
/// `EINVAL`.
const EINVAL: zend_long = 22;

/// The addresses `onAccept` puts in each request's `$server`: the strings
/// are references the loop releases.
struct Peer {
    remote_addr: ZString,
    server_addr: ZString,
    remote_port: c_int,
    server_port: c_int,
}

/// The socket's error code and message.
fn socket_error(socket: Co) -> (c_int, CString) {
    (socket.err_code(), socket.err_message().unwrap_or_default())
}

/// `get_addr()` and `get_port()`: the network socket's address.
fn address(socket: Co) -> (ZString, c_int) {
    let address = socket.with_network(|network| {
        network.read(|record| {
            let host = record.with_host(|host| ZString::new(host.to_bytes()));
            (host, record.port().into())
        })
    });
    address.unwrap_or_else(|| (ZString::new(b""), 0))
}

/// `zend::assign_zend_string_by_val(&request.zdata, buffer->pop(SW_BUFFER_SIZE_BIG), length)`:
/// the request's `length` bytes, in a zend string the buffer allocated,
/// become `zdata`; the buffer starts a new allocation.
fn request_data(mut context: Ctx, buffer: &mut Buffer, length: usize) {
    if let Some(data) = swoole_rs_phpclients::pop_string(buffer, BUFFER_SIZE_BIG, length) {
        context.state().request.zdata = Owned::string(data);
    }
}

/// HTTP/2 on the connection: the server's SETTINGS frame, then frames by
/// their length (`swoole::http2::get_frame_length`).
fn http2_begin(socket: Co) {
    let settings = swoole_rs_http2::sw_rs_http2_default_settings();
    let mut frame = [0u8; 45];
    let length = swoole_rs_http2::sw_rs_http2_pack_settings(&mut frame, &settings, true);
    let frame = frame.get(..length).unwrap_or(&frame);
    socket.with_network(|network| swoole_rs_corebase::tls::upstream::send(network, frame, 0));
    socket.set_open_length_check(true);
    let mut protocol = socket.protocol();
    protocol.package_length_size = HTTP2_FRAME_HEADER_SIZE;
    protocol.package_length_offset = 0;
    protocol.package_body_offset = 0;
    protocol.get_package_length = Some(swoole_rs_ports::http_routes::exports::http2_length);
    socket.set_protocol(protocol);
}

/// `recv_wait`: the socket waits for a request.
fn set_recv_wait(socket: Co, waiting: bool) {
    socket.with_network(|network| network.edit(|record| record.await_recv(waiting)));
}

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_http_server_coro___construct, &http_server_coro::arginfo_class_Swoole_Coroutine_Http_Server___construct, z::ZEND_ACC_PUBLIC;
        c"set" => zim_swoole_http_server_coro_set, &http_server_coro::arginfo_class_Swoole_Coroutine_Http_Server_set, z::ZEND_ACC_PUBLIC;
        c"handle" => zim_swoole_http_server_coro_handle, &http_server_coro::arginfo_class_Swoole_Coroutine_Http_Server_handle, z::ZEND_ACC_PUBLIC;
        c"flushHttp2Queue" => zim_swoole_http_server_coro_flushHttp2Queue, &http_server_coro::arginfo_class_Swoole_Coroutine_Http_Server_flushHttp2Queue, z::ZEND_ACC_PRIVATE;
        c"onAccept" => zim_swoole_http_server_coro_onAccept, &http_server_coro::arginfo_class_Swoole_Coroutine_Http_Server_onAccept, z::ZEND_ACC_PRIVATE;
        c"start" => zim_swoole_http_server_coro_start, &http_server_coro::arginfo_class_Swoole_Coroutine_Http_Server_start, z::ZEND_ACC_PUBLIC;
        c"shutdown" => zim_swoole_http_server_coro_shutdown, &http_server_coro::arginfo_class_Swoole_Coroutine_Http_Server_shutdown, z::ZEND_ACC_PUBLIC;
    ];
}

/// MINIT: the class, as `php_swoole_http_server_coro_minit` registered it.
pub fn server_coro_minit(args: &MinitArgs) {
    let minit = args.minit;
    if let Err(error) = register(minit, args.shortname) {
        error.defer();
    }
}

fn register(minit: &Minit, short_name: bool) -> Result<(), bailout::Bailout> {
    // What releasing the handlers or the socket defers is raised as the
    // object is freed.
    minit.register_object::<Data>(
        c"Swoole\\Coroutine\\Http\\Server",
        METHODS.table(),
        ZEND_ACC_FINAL,
    );
    if short_name {
        minit.alias(&SERVER, c"Co\\Http\\Server")?;
    }
    for (name, value) in [(c"fd", -1), (c"port", -1)] {
        if name == c"port" {
            // Upstream's order.
            minit.property_null(&SERVER, c"host", ZEND_ACC_PUBLIC);
        }
        minit.property_long(&SERVER, name, value, ZEND_ACC_PUBLIC);
    }
    minit.property_bool(&SERVER, c"ssl", false, ZEND_ACC_PUBLIC);
    minit.property_null(&SERVER, c"settings", ZEND_ACC_PUBLIC);
    minit.property_long(&SERVER, c"errCode", 0, ZEND_ACC_PUBLIC);
    minit.property_string(&SERVER, c"errMsg", c"", ZEND_ACC_PUBLIC);
    Ok(())
}

/// `$this`'s server, once constructed. The frame holds `$this` for the
/// call, and the connections' coroutines run inside `onAccept` calls.
fn server_of<'c>(call: &'c Call<'_>) -> Option<&'c HttpServer> {
    call.custom::<Data>()?.0.get()
}

/// `http_server_coro_set_error`: the socket's error into `errCode`/`errMsg`.
fn set_error(props: Props<'_>, socket: Co) -> zend_long {
    let (code, message) = socket_error(socket);
    props.long(c"errCode", zend_long::from(code));
    props.bytes(c"errMsg", message.to_bytes());
    zend_long::from(code)
}

fn exception(call: &Call, code: zend_long, message: &str) {
    let message = std::ffi::CString::new(message).unwrap_or_default();
    call.throw(swoole_rs_phpswoole::exception(), &message, code);
}

fn construct(call: &Call) {
    let run = || -> Option<()> {
        let parsed = call.arity(1, 4).and_then(|()| {
            Ok((
                call.string(1, b"")?,
                call.long(2, 0)?,
                call.bool(3, false)?,
                call.bool(4, false)?,
            ))
        });
        let (host, port, ssl, reuse_port) = parsed.ok()?;
        let (data, props) = (call.custom::<Data>()?, call.props(Some(&SERVER))?);
        if data.0.get().is_some() {
            call.throw_constructed_twice();
            return None;
        }
        props.bytes(c"host", host);
        props.bool(c"ssl", ssl);
        if host.is_empty() {
            exception(call, EINVAL, "host is empty");
            return None;
        }
        let kind = swoole_rs_corebase::reactor::host_type(host);
        let Ok(listener) =
            swoole_rs_phpclients::new_socket(-1, 0, kind.socket_type.raw(), 0, false)
        else {
            bailout::Bailout.defer();
            return None;
        };
        let socket = listener.co().handle();
        // The server owns the new socket until it drops.
        if data.0.set(HttpServer::new(listener)).is_err() {
            return None;
        }
        if reuse_port {
            set_reuse_port(socket.sock_fd());
        }
        // `convert_to_type` took the `unix:` scheme off the address it binds; the message keeps it.
        let path = host.get(kind.erase..).unwrap_or_default();
        if !socket.bind(path, port.c_cast::<c_int>()) {
            let code = set_error(props, socket);
            let port = port.c_cast::<i32>();
            exception(
                call,
                code,
                &format!(
                    "bind({}:{port}) failed",
                    String::from_utf8_lossy(nul_terminated(host))
                ),
            );
            return None;
        }
        if ssl {
            // ssl_check_context runs once the user has set the protocols.
            props.edit_array(c"settings", |settings| {
                settings.insert_bool(b"open_ssl", true);
            });
        }
        if ssl {
            // The upstream coroutine HTTP constructor proceeds to listen after requesting TLS.
            let _enabled = socket.enable_ssl();
        }
        if !socket.listen(0) {
            let code = set_error(props, socket);
            exception(call, code, "listen() failed");
            return None;
        }
        let fd = socket.sock_fd();
        let (_, bound) = address(socket);
        props.long(c"fd", zend_long::from(fd));
        props.long(c"port", zend_long::from(bound));
        Some(())
    };
    if run().is_none() {
        call.set_bool(false);
    }
}

/// `SW_ERROR_SSL_BAD_CLIENT` (crates/ffi checks it).
pub const SSL_BAD_CLIENT: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SSL_BAD_CLIENT as c_int;

/// `sw_zend_is_callable_at_frame("onAccept")` on `$this` at `start`'s frame;
/// an `E_CORE_ERROR` when it is not.
fn accept_callable<'c>(call: &'c Call<'_>) -> Result<Option<FrameCallable<'c>>, bailout::Bailout> {
    let name = Owned::string(ZString::new(b"onAccept"));
    if let Some(accept) = FrameCallable::resolve(name, call.call_frame())? {
        return Ok(Some(accept));
    }
    // `zend_get_callable_name_ex` of a method name on `$this`: `Class::onAccept`.
    let class = call.class_name().unwrap_or_default().to_string_lossy();
    host::set_last_error(host::PHP_FATAL_ERROR);
    let message =
        CString::new(format!("function '{class}::onAccept' is not callable")).unwrap_or_default();
    swoole_rs_zend::report(z::E_CORE_ERROR.cast_signed(), &message)?;
    Ok(None)
}

/// `start`: apply the settings, then accept connections, each served by
/// `onAccept` in its own coroutine, until `shutdown`.
fn start(call: &Call) {
    match run_start(call) {
        Ok(Some(done)) => call.set_bool(done),
        Ok(None) => {}
        Err(bailout) => bailout.defer(),
    }
}

fn run_start(call: &Call) -> Result<Option<bool>, bailout::Bailout> {
    use swoole_rs_httpbindings::{AcceptErrors, accept_loop};
    let (Some(server), Some(props)) = (server_of(call), call.props(Some(&SERVER))) else {
        return Ok(None);
    };
    let socket = server.socket;
    let Some(accept) = accept_callable(call)? else {
        return Ok(None);
    };
    // A reference of its own: reading a setting (`__toString`) can run PHP code.
    let Some(settings) = props.edit_array(c"settings", |settings| settings.copy()) else {
        return Ok(None);
    };
    if !socket_settings(socket, &settings, SocketSettings::All)? {
        props.long(c"errCode", EINVAL);
        let message = swoole_rs_phpruntime::strerror(libc::EINVAL);
        props.bytes(c"errMsg", message.to_bytes());
        server.running.set(false);
        invalid_setting(c"failed to apply HTTP server socket settings");
        return Ok(None);
    }
    let Some(table) = settings.array() else {
        return Ok(None);
    };
    for (kind, keys) in swoole_rs_httpbindings::settings(crate::parse::enabled_codecs() != 0) {
        if kind == Setting::Websocket {
            server.apply_websocket(table);
        } else if let Some(value) = keys.iter().find_map(|key| table.get(key)) {
            setting(server, kind, value);
        }
        if bailout::pending() {
            return Err(bailout::Bailout);
        }
        if !setting_ok() {
            return Ok(None);
        }
    }
    if let Some(value) = table.get(b"connection_max_memory") {
        // As the server ports read it: clamped, and unlimited when not positive.
        let limit = value.long();
        if bailout::pending() {
            return Err(bailout::Bailout);
        }
        let limit = if limit > 0 {
            u32::try_from(limit).unwrap_or(u32::MAX)
        } else {
            u32::MAX
        };
        server.connection_max_memory.set(limit);
    }
    let Some(this) = call.this_value() else {
        return Ok(None);
    };
    server.running.set(true);
    let registration = Owned::default();
    if table.get(b"service_name").is_some() {
        let function = Owned::string(ZString::new(
            br"Swoole\NameResolver\ServiceRegistration::start",
        ));
        let result = Zvals::with([this, &settings], |args| {
            swoole_rs_zend::host::user_call(&function, args, &registration)
        });
        if !matches!(result, Ok(0)) || !setting_ok() {
            server.running.set(false);
            result?;
            return Ok(None);
        }
    }
    let errors = AcceptErrors {
        per_process: libc::EMFILE,
        system: libc::ENFILE,
        timeout: libc::ETIMEDOUT,
        bad_ssl: SSL_BAD_CLIENT,
        canceled: libc::ECANCELED,
    };
    let mut start = Start {
        props,
        server,
        socket,
        accept: &accept,
        bailed: false,
    };
    let accepted = accept_loop(&mut start, &errors);
    registration.call_cleanup(b"stop")?;
    if start.bailed {
        return Err(bailout::Bailout);
    }
    Ok(Some(accepted))
}

/// Apply one HTTP option before accepting connections.
fn setting(server: &HttpServer, kind: Setting, value: &Value) {
    match kind {
        Setting::Cookie => server.parse_cookie.set(value.truthy()),
        Setting::Post => server.parse_post.set(value.truthy()),
        Setting::Files => server.parse_files.set(value.truthy()),
        Setting::Compression => server.compression.set(value.truthy()),
        Setting::Level => {
            let level = value.long();
            if setting_ok() {
                let level = swoole_rs_httpbindings::swr_v1_httpbindings_server_level(level);
                server.compression_level.set(level.c_cast::<i8>());
            }
        }
        Setting::Minimum => {
            if let Some(length) = nonnegative_setting(c"compression_min_length", value.long()) {
                server.compression_min_length.set(length);
            }
        }
        Setting::Types => {
            server.compression_types.set(Some(Rc::default()));
            let Some(types) = value.array() else {
                invalid_setting(c"http_compression_types must be array");
                return;
            };
            for (_, item) in types.entries() {
                let item = item.string();
                if !setting_ok() {
                    return;
                }
                if !item.bytes().is_empty() {
                    server.compression_types.with_taken(|types| {
                        if let Some(types) = types {
                            Rc::make_mut(types).insert(item.bytes().into());
                        }
                    });
                }
            }
        }
        Setting::Upload => {
            let dir = value.string();
            if !setting_ok() {
                return;
            }
            let text = dir.bytes();
            if swoole_rs_phpserver::php_swoole_create_dir(text) {
                server.upload_tmp_dir.set(context::directory(text));
            } else {
                let message = swoole_rs_zend::message!(
                    "Unable to create upload_tmp_dir[{}]",
                    String::from_utf8_lossy(nul_terminated(text))
                );
                invalid_setting(message.as_cstr());
            }
        }
        Setting::Websocket => {}
    }
}

/// The `start` frame the accept loop drives.
struct Start<'a> {
    props: Props<'a>,
    server: &'a HttpServer,
    socket: Co,
    accept: &'a FrameCallable<'a>,
    /// Creating an `onAccept` coroutine bailed out (#913): the loop stops and
    /// `start` re-raises it once the Rust frames are done.
    bailed: bool,
}

impl swoole_rs_httpbindings::AcceptHost for Start<'_> {
    fn running(&mut self) -> bool {
        !self.bailed && self.server.running.get()
    }

    /// Accept a connection and serve it with `onAccept` in a new coroutine: its
    /// id, or 0.
    fn accept(&mut self) -> Option<i64> {
        // The listener's accept, in `start`'s coroutine, gives the connection its own
        // copy of the listener's length callable, which the connection's object frees.
        let conn = self.server.listener.as_ref()?.co().accept(0.0)?;
        // The loop's reference to the connection object.
        let Ok(zsocket) = swoole_rs_phpclients::init_socket_object(conn) else {
            self.bailed = true;
            return Some(0);
        };
        // A warning's error handler can exit(): start() re-raises it (#913).
        let created = self
            .accept
            .create_coroutine(Zvals::one(&zsocket), swoole_rs_phpcoroutines::CREATOR);
        let Ok(cid) = created else {
            self.bailed = true;
            // As upstream, whose bailout jumps past the release: start() raises
            // it and the request's shutdown frees the object.
            let _kept = zsocket.into_zval();
            return Some(0);
        };
        Some(cid)
    }

    fn error(&mut self) -> (c_int, CString) {
        socket_error(self.socket)
    }

    fn sleep(&mut self) {
        // A coroutine runs `start`.
        _ = swoole_rs_hooks::sleep::system_sleep(
            swoole_rs_corebase::constants::SW_ACCEPT_RETRY_TIME,
        );
    }

    fn set_error(&mut self) {
        set_error(self.props, self.socket);
    }

    fn fail(&mut self, warning: &str) {
        host::fatal(warning);
        // Keep-alive connections stop once the listener cannot accept.
        self.server.running.set(false);
    }
}

/// `%s` of a ZPP string: up to its first NUL.
fn nul_terminated(text: &[u8]) -> &[u8] {
    text.split(|&b| b == 0).next().unwrap_or(text)
}

/// `SO_REUSEPORT`, as `set_reuse_port()`; a failure is ignored.
fn set_reuse_port(fd: c_int) {
    let enable: c_int = 1;
    drop(swoole_rs_corebase::sys::setsockopt(
        fd,
        libc::SOL_SOCKET,
        libc::SO_REUSEPORT,
        &enable,
    ));
}

fn handle(call: &Call) {
    let Ok((pattern, callable)) = call
        .arity(2, 2)
        .and_then(|()| Ok((call.string(1, b"")?, call.value(2))))
    else {
        return;
    };
    let (Some(server), Some(callable)) = (server_of(call), callable) else {
        return;
    };
    let result = Callable::new(callable).and_then(|handle| {
        let Some(handle) = handle else {
            return Ok(false);
        };
        server.set_handler(pattern, handle)?;
        Ok(true)
    });
    match result {
        Ok(set) => call.set_bool(set),
        Err(bailout) => bailout.defer(),
    }
}

fn set(call: &Call) {
    let Ok(settings) = call.arity(1, 1).and_then(|()| call.array(1)) else {
        return call.set_bool(false);
    };
    if let Some(props) = call.props(Some(&SERVER)) {
        props.merge(c"settings", settings);
    }
    call.set_bool(true);
}

fn shutdown(call: &Call) {
    let Some(server) = server_of(call) else {
        return;
    };
    server.running.set(false);
    server.socket.cancel(Events::READ);
    // Connections waiting for their next request stop waiting.
    let mut waiting = Vec::new();
    server.clients.with_taken(|clients| {
        let Some(connections) = clients.array() else {
            return;
        };
        connections.for_each(|key, connection| {
            let ArrayKey::Index(index) = key else { return };
            let Some(socket) = get_socket(connection).map(swoole_rs_phpclients::Co::handle) else {
                return;
            };
            let waiting_now = socket.with_network(|network| {
                network.read(swoole_rs_corebase::reactor::SocketFields::awaits_recv)
            });
            if waiting_now == Some(true) {
                waiting.push((index, socket));
            }
        });
    });
    for (index, socket) in waiting {
        // The array's connection objects keep their sockets live.
        socket.cancel(Events::READ);
        server.clients(|clients| clients.remove_index(index));
    }
}

/// The context's request and response objects, borrowed as upstream's
/// handler arguments (released by the caller).
fn objects<R>(mut context: Ctx, call: impl FnOnce(Zvals<'_>) -> R) -> R {
    let state = context.state();
    Zvals::with(
        [
            state.request.zobject.value(),
            state.response.zobject.value(),
        ],
        call,
    )
}

/// One connection's state across its requests.
struct Connection<'a> {
    /// The server object, whose `onAccept` call holds it.
    this: &'a Value,
    frame: swoole_rs_zend::CallFrame<'a>,
    server: &'a HttpServer,
    socket: Co,
    /// The connection object, held for the loop.
    zconn: &'a Value,
}

impl Connection<'_> {
    fn package_max_length(&self) -> usize {
        self.socket.protocol().package_max_length as usize
    }
}

/// Where the loop goes next: read more, or parse what the buffer holds.
enum Step {
    Recv,
    Parse,
}

fn flush_http2_queue(call: &Call) {
    if let Some(socket) = call.value(1).and_then(get_socket) {
        crate::http2::flush_pending(socket.handle());
    }
}

fn on_accept(call: &Call) {
    if call.arity(1, 1).and_then(|()| call.object(1)).is_err() {
        call.set_null();
        return;
    }
    let (Some(this), Some(server)) = (call.this_value(), server_of(call)) else {
        call.set_null();
        return;
    };
    // The connection object, held for the loop.
    let Some(held) = call.value(1).map(Value::dereferenced) else {
        call.set_null();
        return;
    };
    let zconn: &Value = &held;
    // The server's array keeps the object, and so its socket.
    let Some(socket) = get_socket(zconn) else {
        call.set_null();
        return;
    };
    // The request allocator first.
    socket.use_zend_strings();
    let socket = socket.handle();
    let handshake = !socket.tls_owner().is_null() && !socket.ssl_handshake();
    if handshake {
        call.set_null();
        return;
    }
    let cid = swoole_rs_phpcoroutines::get_cid();
    // A reference for the server's array (released instead if a key were
    // there already: a cid never repeats).
    server.clients(|clients| clients.insert_index(cid.cast_unsigned(), zconn.copy()));
    let (remote_addr, remote_port) = address(socket);
    // The network socket's address becomes the local one.
    // Upstream reads the socket address after get_name even if the lookup failed.
    let _named = socket.getsockname();
    let (server_addr, _) = address(socket);
    let peer = Peer {
        remote_addr,
        server_addr,
        remote_port,
        server_port: address(server.socket).1,
    };
    let mut conn = Connection {
        this,
        frame: call.call_frame(),
        server,
        socket,
        zconn,
    };
    let result = serve(&mut conn, &peer);
    drop(peer);
    if result.is_ok() {
        server.clients(|clients| clients.remove_index(cid.cast_unsigned()));
    }
    bailout::defer(result);
}

/// `$request->server`'s addresses and ports of the connection.
fn add_peer(mut context: Ctx, peer: &Peer) {
    let state = context.state();
    // The array takes a reference of its own to each of the loop's strings.
    parse::edit_server(state, |server| {
        add_field(
            server,
            Key::RemoteAddr,
            Owned::string(peer.remote_addr.clone()),
        );
        add_field(
            server,
            Key::RemotePort,
            Owned::long(peer.remote_port.into()),
        );
        add_field(
            server,
            Key::ServerAddr,
            Owned::string(peer.server_addr.clone()),
        );
        add_field(
            server,
            Key::ServerPort,
            Owned::long(peer.server_port.into()),
        );
    });
}

/// The request loop: parse each request on the connection and run its handler.
fn serve(conn: &mut Connection, peer: &Peer) -> Result<(), bailout::Bailout> {
    let mut current: Option<Hold> = None;
    let mut header_completed = false;
    let mut crlf_offset = 0;
    let mut total = 0;
    let mut step = Step::Recv;
    loop {
        // The loop owns the read buffer, across its receive too, and hands it back
        // to the socket before a send or a PHP call, either of which may use it.
        let mut buffer = conn.socket.own_read_buffer();
        if matches!(step, Step::Recv) || buffer.is_empty() {
            let socket = conn.socket;
            set_recv_wait(socket, true);
            let received = buffer.fill(|spare| socket.recv_spare(Receive::Recv, spare));
            if received.is_none_or(|n| n == 0) {
                break;
            }
        }
        step = Step::Recv;
        let mut context = current
            .get_or_insert_with(|| conn.server.context(conn.socket, conn.zconn))
            .ctx();
        let max = conn.package_max_length();
        if !header_completed {
            let length = buffer.len();
            let found = swoole_rs_http::header_delimiter(data(&buffer, crlf_offset, length));
            let Some(pos) = found else {
                if length == buffer.size() {
                    context.state().response.status = REQUEST_ENTITY_TOO_LARGE;
                    break;
                }
                crlf_offset = length.saturating_sub(4);
                continue;
            };
            let header_length = crlf_offset + pos + 4;
            header_completed = true;
            crlf_offset = 0;
            // The header first, so `max - header_length` cannot underflow.
            if header_length > max {
                context.state().response.status = REQUEST_ENTITY_TOO_LARGE;
                break;
            }
            // The parser `context` initialised.
            let parsed = parse_request(context.state(), data(&buffer, 0, header_length), max);
            if parsed != header_length {
                context.state().response.status = BAD_REQUEST;
                break;
            }
            let next = buffer.offset() + i64::try_from(header_length).unwrap_or(i64::MAX);
            buffer.set_offset(next);
            let content_length = context.state().parser.content_length;
            if content_length > (max - header_length) as u64 {
                context.state().response.status = REQUEST_ENTITY_TOO_LARGE;
                break;
            }
            total = header_length + usize::try_from(content_length).unwrap_or(usize::MAX);
            if total > buffer.size() {
                buffer.extend(total);
            }
            // Once per request, so the interim response is not repeated.
            let state = context.state();
            if !state.completed && state.request.version == 101 && expects_continue(context) {
                drop(buffer);
                // Upstream keeps reading the request body regardless of the interim response write.
                let _sent = conn.socket.send_all(SW_HTTP_100_CONTINUE_PACKET.as_bytes());
                buffer = conn.socket.own_read_buffer();
            }
        }
        if !context.state().completed {
            let chunked = context.state().recv_chunked;
            if !chunked && buffer.len() < total {
                continue;
            }
            let offset = usize::try_from(buffer.offset()).unwrap_or(0);
            let mut length = buffer.len() - offset;
            if chunked {
                // Body callbacks never see bytes the request limit rejects.
                length = length.min(max - offset);
            }
            // `offset + length` lies within the buffer.
            let parsed =
                parse_request(context.state(), data(&buffer, offset, offset + length), max);
            let next = buffer.offset() + i64::try_from(parsed).unwrap_or(i64::MAX);
            buffer.set_offset(next);
            let error = context.state().parser.error;
            if error != HPE_OK && error != HPE_PAUSED_H2_UPGRADE {
                context.state().response.status = BAD_REQUEST;
                break;
            }
            if chunked {
                if !context.state().completed {
                    if buffer.len() >= max {
                        context.state().response.status = REQUEST_ENTITY_TOO_LARGE;
                        break;
                    }
                    if buffer.len() == buffer.size() {
                        let size = (buffer.size() + BUFFER_SIZE_BIG).min(max);
                        buffer.extend(size);
                    }
                    continue;
                }
                // llhttp pauses at the end of this request, before pipelined bytes.
                total = usize::try_from(buffer.offset()).unwrap_or(0);
            } else if error != HPE_PAUSED_H2_UPGRADE
                && (!context.state().completed || usize::try_from(next).ok() != Some(total))
            {
                context.state().response.status = BAD_REQUEST;
                break;
            }
        }
        add_peer(context, peer);
        if context.state().parser.error == HPE_PAUSED_H2_UPGRADE
            && buffer.len() >= HTTP2_PREFACE.len()
            && data(&buffer, 0, HTTP2_PREFACE.len()) == HTTP2_PREFACE
        {
            buffer.set_offset(i64::try_from(HTTP2_PREFACE.len()).unwrap_or(0));
            drop(buffer);
            return http2(conn, context);
        }
        request_data(context, &mut buffer, total);
        drop(buffer);
        let callable = conn.server.handler(context);
        let state = context.state();
        let keep_alive = state.parser.should_keep_alive() && !state.websocket;
        set_recv_wait(conn.socket, false);
        if let Some(callable) = callable {
            if !objects(context, |args| {
                call_handler(&callable, args, false, NO_THEN)
            })? {
                host::notice("handler error");
            }
        } else {
            context.state().response.status = NOT_FOUND;
        }
        let released = context::release_objects(context);
        current = None;
        released?;
        let running = conn.server.running.get();
        if !running || !keep_alive || is_socket_closed(conn.zconn) {
            break;
        }
        header_completed = false;
        // Pipelined bytes are parsed before the next receive.
        step = Step::Parse;
    }
    current.map_or(Ok(()), |hold| context::release_objects(hold.ctx()))
}

/// The buffer's bytes `from..to`, or none past its content.
fn data(buffer: &Buffer, from: usize, to: usize) -> &[u8] {
    buffer.view().get(from..to).unwrap_or_default()
}

/// `recv_http2_frame`: the connection speaks HTTP/2 from here on. Its session
/// takes the HTTP/1 request's context as its default and handles each frame
/// until the peer goes or a frame fails (or a handler bailed out, which
/// `onAccept` re-raises).
fn http2(conn: &mut Connection, mut context: Ctx) -> Result<(), bailout::Bailout> {
    let name = Owned::string(ZString::new(b"flushHttp2Queue"));
    let Some(flush) = FrameCallable::resolve(name, conn.frame)? else {
        return Ok(());
    };
    http2_begin(conn.socket);
    let fd = context.state().fd;
    let max_body_size = conn.package_max_length().c_cast::<u32>();
    // The session holds the context, and its handler the server object.
    let this = conn.this.copy();
    // The connection's own budget, which its session and streams share (#6022).
    let budget = crate::http2::Budgeted::socket(fd, conn.server.connection_budget());
    let made = crate::http2::session_new(
        fd,
        context.hold(),
        max_body_size,
        Box::new(move |ctx: Ctx<'_>, http1: Ctx<'_>| {
            let Some(server) = this.custom::<Data>().and_then(|data| data.0.get()) else {
                return Ok(());
            };
            http2_request(ctx, http1, server)
        }),
        Some(budget),
    );
    let session = match made {
        Ok(session) => session,
        Err(default_ctx) => {
            crate::http2::refuse_session(default_ctx.ctx());
            drop(default_ctx);
            // As the connection's end below: no session was made, but the context still
            // holds its request and response objects, which hold it.
            context.state().detached = true;
            return context::release_objects(context);
        }
    };
    loop {
        // The frame stays in the read buffer.
        if recv_packet(conn.socket, 0.0) <= Some(0) {
            break;
        }
        // Owned, not lent: handling the frame may send, or call PHP that bails out.
        let frame = conn.socket.own_read_buffer();
        let parsed = crate::http2::session_receive(&session, frame.view());
        if !bailout::pending() && session.needs_flush(conn.socket) {
            match flush.create_coroutine(Zvals::one(conn.zconn), swoole_rs_phpcoroutines::CREATOR) {
                Ok(cid) if cid < 0 => break,
                Err(error) => {
                    error.defer();
                    break;
                }
                Ok(_) => {}
            }
        }
        if !parsed {
            break;
        }
        if bailout::pending() {
            break;
        }
    }
    crate::http2::session_free(fd);
    context.state().detached = true;
    context::release_objects(context)
}

/// `Expect: 100-continue` (case-insensitive) among the request headers.
fn expects_continue(mut context: Ctx) -> bool {
    parse::made(&context.state().request, Property::Header)
        .as_deref()
        .and_then(Value::array)
        .and_then(|header| header.find(b"expect"))
        .and_then(Value::bytes)
        .is_some_and(|text| text.eq_ignore_ascii_case(b"100-continue"))
}

handlers! {
    zim_swoole_http_server_coro___construct => construct;
    zim_swoole_http_server_coro_set => set;
    zim_swoole_http_server_coro_handle => handle;
    zim_swoole_http_server_coro_onAccept => on_accept;
    zim_swoole_http_server_coro_flushHttp2Queue => flush_http2_queue;
    zim_swoole_http_server_coro_shutdown => shutdown;
    zim_swoole_http_server_coro_start => start;
}

/// `http2_server_onRequest`: an HTTP/2 stream's request, with the HTTP/1
/// request's `$server` and `SERVER_PROTOCOL` `HTTP/2`.
fn http2_request(
    mut context: Ctx,
    mut http1: Ctx,
    server: &HttpServer,
) -> Result<(), bailout::Bailout> {
    let source = parse::made(&http1.state().request, Property::Server);
    if let Some(source) = source.as_deref().and_then(Value::array) {
        // `http_server_add_server_array(ht, key, value)`: each entry with a
        // reference of its own.
        parse::edit(&mut context.state().request, Property::Server, |target| {
            source.for_each(|key, entry| {
                if let ArrayKey::Name(key) = key {
                    target.add_new(&ZString::new(key), entry.copy());
                }
            });
        });
    }
    add_protocol(context.state(), Key::Http2);
    let callable = server.handler(context);
    let mut result = Ok(());
    if let Some(callable) = callable {
        match objects(context, |args| call_handler(&callable, args, true, NO_THEN)) {
            Err(bailout) => result = Err(bailout),
            Ok(false) => {
                let stream_id = context.state().stream_id;
                crate::http2::reset(
                    context,
                    stream_id,
                    swoole_rs_http2::error_code::INTERNAL_ERROR,
                );
                host::notice("Swoole\\Coroutine\\Http\\Server->onRequest[v2] handler error");
            }
            Ok(true) => {}
        }
    } else {
        context.state().response.status = NOT_FOUND;
    }
    result.and_then(|()| context::release_objects(context))
}
