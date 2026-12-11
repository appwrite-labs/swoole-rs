//! `Swoole\Coroutine\Client`: registration, the object and every method. The
//! client owns a `Coroutine\Socket` (`zsocket`), created on connect
//! (`create_socket`, which also hooks the socket's close); each method parses
//! as upstream's ZPP block does and makes one call on the coroutine socket
//! (`crate::native`).
use crate::{
    native::{Co, Transfer},
    net::{PHP_BUFFER_SIZE, SOCK_SSL, check_type, socket_type, type_code},
    socket::{Sock, strerror, warn},
};
use libc::c_int;
use std::{borrow::Cow, cell::Cell, ffi::CStr};
use swoole_rs_corebase::constants::SocketType;
use swoole_rs_corebase::reactor::SocketFields;
use swoole_rs_corebase::{CCast, CellExt};
use swoole_rs_phpstubs::client_coro;
use swoole_rs_zend::{
    Call, Custom, CustomClass, Minit, Owned, OwnedArray, Props, Weak, ZString,
    bailout::Bailout,
    string::ZBuf,
    sys::{ZEND_ACC_PUBLIC, zend_string},
};
use swoole_rs_zend::{method_table, sys as z};

/// `SW_ERROR_CLIENT_NO_CONNECTION`.
const NO_CONNECTION: c_int = swoole_rs_error::ErrorCode::SW_ERROR_CLIENT_NO_CONNECTION as c_int;

/// `struct ClientCoroObject { SocketImpl *socket; zval zsocket; ... }`: the
/// `Coroutine\Socket` object, from connect until its close, whose core socket
/// is the client's (`socket`). A cell, so PHP code a method runs (or the
/// socket's close hook) can reach it. It drops with the client.
pub(crate) struct Data {
    zsocket: Cell<Owned>,
}

impl Custom for Data {
    fn class() -> &'static CustomClass<Self> {
        &CLIENT
    }

    fn new() -> Self {
        Self {
            zsocket: Cell::default(),
        }
    }
}

/// `client_coro_free_object`: close the socket. The client is going, so the
/// close hook's property writes are moot: the drop lets go of the socket itself.
impl Drop for Data {
    fn drop(&mut self) {
        let Some(socket) = self.co() else { return };
        swoole_rs_hooks::socket_extra::set_close_hook(socket.handle(), Box::new(drop));
        socket.close();
        free_length_callable(self);
        drop(self.zsocket.take());
    }
}

impl Data {
    /// The client's socket, while it has one.
    fn co(&self) -> Option<Co> {
        self.zsocket
            .with_taken(|held| Sock::of(held).and_then(Sock::co))
    }

    /// A new reference to the `Coroutine\Socket` object, if the client has one.
    fn zsocket(&self) -> Option<Owned> {
        self.zsocket
            .with_taken(|held| held.object().is_some().then(|| held.copy()))
    }
}

static CLIENT: CustomClass<Data> = CustomClass::new();

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_client_coro___construct, &client_coro::arginfo_class_Swoole_Coroutine_Client___construct, z::ZEND_ACC_PUBLIC;
        c"__destruct" => zim_swoole_client_coro___destruct, &client_coro::arginfo_class_Swoole_Coroutine_Client___destruct, z::ZEND_ACC_PUBLIC;
        c"set" => zim_swoole_client_coro_set, &client_coro::arginfo_class_Swoole_Coroutine_Client_set, z::ZEND_ACC_PUBLIC;
        c"connect" => zim_swoole_client_coro_connect, &client_coro::arginfo_class_Swoole_Coroutine_Client_connect, z::ZEND_ACC_PUBLIC;
        c"recv" => zim_swoole_client_coro_recv, &client_coro::arginfo_class_Swoole_Coroutine_Client_recv, z::ZEND_ACC_PUBLIC;
        c"peek" => zim_swoole_client_coro_peek, &client_coro::arginfo_class_Swoole_Coroutine_Client_peek, z::ZEND_ACC_PUBLIC;
        c"send" => zim_swoole_client_coro_send, &client_coro::arginfo_class_Swoole_Coroutine_Client_send, z::ZEND_ACC_PUBLIC;
        c"sendfile" => zim_swoole_client_coro_sendfile, &client_coro::arginfo_class_Swoole_Coroutine_Client_sendfile, z::ZEND_ACC_PUBLIC;
        c"sendto" => zim_swoole_client_coro_sendto, &client_coro::arginfo_class_Swoole_Coroutine_Client_sendto, z::ZEND_ACC_PUBLIC;
        c"recvfrom" => zim_swoole_client_coro_recvfrom, &client_coro::arginfo_class_Swoole_Coroutine_Client_recvfrom, z::ZEND_ACC_PUBLIC;
        c"enableSSL" => zim_swoole_client_coro_enableSSL, &client_coro::arginfo_class_Swoole_Coroutine_Client_enableSSL, z::ZEND_ACC_PUBLIC;
        c"getPeerCert" => zim_swoole_client_coro_getPeerCert, &client_coro::arginfo_class_Swoole_Coroutine_Client_getPeerCert, z::ZEND_ACC_PUBLIC;
        c"verifyPeerCert" => zim_swoole_client_coro_verifyPeerCert, &client_coro::arginfo_class_Swoole_Coroutine_Client_verifyPeerCert, z::ZEND_ACC_PUBLIC;
        c"isConnected" => zim_swoole_client_coro_isConnected, &client_coro::arginfo_class_Swoole_Coroutine_Client_isConnected, z::ZEND_ACC_PUBLIC;
        c"getsockname" => zim_swoole_client_coro_getsockname, &client_coro::arginfo_class_Swoole_Coroutine_Client_getsockname, z::ZEND_ACC_PUBLIC;
        c"getpeername" => zim_swoole_client_coro_getpeername, &client_coro::arginfo_class_Swoole_Coroutine_Client_getpeername, z::ZEND_ACC_PUBLIC;
        c"close" => zim_swoole_client_coro_close, &client_coro::arginfo_class_Swoole_Coroutine_Client_close, z::ZEND_ACC_PUBLIC;
        c"exportSocket" => zim_swoole_client_coro_exportSocket, &client_coro::arginfo_class_Swoole_Coroutine_Client_exportSocket, z::ZEND_ACC_PUBLIC;
    ];
}

/// MINIT, as `php_swoole_client_coro_minit` did.
/// # Errors
/// A registration bailed out.
pub fn client_coro_minit(minit: &Minit) -> Result<(), Bailout> {
    minit.register_object::<Data>(c"Swoole\\Coroutine\\Client", METHODS.table(), 0);
    if swoole_rs_phpswoole::globals().use_shortname.get() {
        minit.alias(&CLIENT, c"Co\\Client")?;
    }
    minit.property_long(&CLIENT, c"errCode", 0, ZEND_ACC_PUBLIC);
    minit.property_string(&CLIENT, c"errMsg", c"", ZEND_ACC_PUBLIC);
    minit.property_long(&CLIENT, c"fd", -1, ZEND_ACC_PUBLIC);
    minit.property_null(&CLIENT, c"socket", ZEND_ACC_PUBLIC);
    minit.property_long(
        &CLIENT,
        c"type",
        SocketType::SW_SOCK_TCP.raw().into(),
        ZEND_ACC_PUBLIC,
    );
    minit.property_null(&CLIENT, c"setting", ZEND_ACC_PUBLIC);
    minit.property_bool(&CLIENT, c"connected", false, ZEND_ACC_PUBLIC);
    for (name, value) in [
        (c"MSG_OOB", libc::MSG_OOB),
        (c"MSG_PEEK", libc::MSG_PEEK),
        (c"MSG_DONTWAIT", libc::MSG_DONTWAIT),
        (c"MSG_WAITALL", libc::MSG_WAITALL),
    ] {
        minit.class_constant_long(&CLIENT, name, i64::from(value));
    }
    Ok(())
}

/// The client data of `$this`; None in a static call.
fn this<'c>(call: &'c Call<'_>) -> Option<&'c Data> {
    call.custom()
}

/// `Address::verify_port(port, true)`, over upstream's `int` port.
fn verify_port(port: i64) -> bool {
    let port = port.c_cast::<i32>();
    (1..=65535).contains(&port)
}

/// `php_swoole_socket_set_error_properties(ZEND_THIS, code, message)`.
fn report(call: &Call, code: c_int, message: &CStr) {
    report_object(props(call), code, message);
}

/// Property writes on `$this`, a client method's object, under the client
/// class; None in a static call.
fn props<'c>(call: &'c Call<'_>) -> Option<Props<'c>> {
    call.props(Some(&CLIENT))
}

/// `php_swoole_socket_set_error_properties(zobject, code, message)`.
fn report_object(props: Option<Props>, code: c_int, message: &CStr) {
    swoole_rs_corebase::log::set_last_error(code);
    let Some(props) = props.map(Props::own) else {
        return;
    };
    props.long(c"errCode", i64::from(code));
    props.bytes(c"errMsg", message.to_bytes());
}

/// `swoole_strerror(code)`.
fn error_message(code: c_int) -> Cow<'static, CStr> {
    swoole_rs_phpruntime::strerror(code)
}

/// `php_swoole_socket_set_error_properties(ZEND_THIS, code)`: `swoole_strerror(code)`.
fn report_code(call: &Call, code: c_int) {
    report(call, code, &error_message(code));
}

/// `php_swoole_socket_set_error_properties(ZEND_THIS, socket)`.
fn report_socket(call: &Call, socket: Co) {
    socket.with_error(|code, message| report(call, code, message));
}

/// The client's `setting` property, if it is an array.
fn setting(call: &Call) -> Option<Owned> {
    call.this_value()?
        .property(c"setting")
        .filter(|value| value.array().is_some())
}

/// `zval_get_long` of the client's `type` property.
fn type_property(call: &Call) -> i64 {
    call.this_value()
        .and_then(|this| this.property(c"type"))
        .map_or(0, |value| value.long())
}

/// The socket's length callable goes, deferring a destructor's bailout.
fn free_length_callable(data: &Data) {
    if let Some(socket) = data.co()
        && let Err(bailout) = socket.free_length_callable()
    {
        bailout.defer();
    }
}

/// `client_coro_socket_dtor`: the socket is going; the client (`data`, with
/// its properties `props`) lets go of it.
fn socket_closed(data: &Data, props: Props) {
    free_length_callable(data);
    let props = props.own();
    props.null(c"socket");
    props.bool(c"connected", false);
    drop(data.zsocket.take());
}

/// `client_coro_create_socket`: a `Coroutine\Socket` for the client's
/// `type`, published in its `socket` and `fd` properties; null on failure,
/// with errCode/errMsg set.
fn create_socket(call: &Call, data: &Data, kind: i64) -> Option<(Co, Owned)> {
    let this = props(call)?;
    let created = match crate::socket::owner::create_kind(type_code(kind)) {
        Ok(Some(created)) => created,
        Ok(None) => {
            let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            report_object(Some(this), code, &error_message(code));
            return None;
        }
        Err(bailout) => {
            bailout.defer();
            return None;
        }
    };
    let socket = Sock::of(&created).and_then(Sock::co)?;
    let own = this.own();
    own.long(c"fd", i64::from(socket.handle().sock_fd()));
    own.value(c"socket", &created);
    data.zsocket.set(created.copy());
    // The client by its handle, found again when its socket closes: its drop
    // replaces the hook before it closes the socket, and a client being freed
    // is found no more.
    let Some(client) = call.this_value().and_then(Weak::<Data>::of) else {
        // Never: `props` found `$this` above.
        return None;
    };
    swoole_rs_hooks::socket_extra::set_close_hook(
        socket.handle(),
        Box::new(move |_| {
            // `socket_closed` writes under the object's own class.
            if let Some(object) = client.get()
                && let (Some(data), Some(props)) = (object.custom::<Data>(), object.props(None))
            {
                socket_closed(data, props);
            }
        }),
    );
    socket.use_zend_strings();
    socket.handle().set_zero_copy(true);
    if kind & SOCK_SSL != 0 && !socket.enable_ssl() {
        report_object(Some(this), libc::EISCONN, &error_message(libc::EISCONN));
        socket_closed(data, this);
        return None;
    }
    Some((socket, created))
}

/// `CLIENT_CORO_GET_SOCKET_SAFE`: the connected socket, and a reference to
/// its object for the rest of the call, so a close inside it cannot free the
/// socket (`tmp_socket`); else errCode/errMsg say "Client no connection" and
/// the method returns false.
fn connected(call: &Call) -> Option<(Co, Owned)> {
    if let Some(zsocket) = this(call).and_then(Data::zsocket)
        && let Some(socket) = Sock::of(&zsocket).and_then(Sock::co)
    {
        return Some((socket, zsocket));
    }
    report_code(call, NO_CONNECTION);
    call.set_bool(false);
    None
}

/// `client_coro_get_socket_for_connect`: create, publish and configure the
/// client's socket; None (with the error reported) when it has one already, the
/// port is invalid or creation fails.
fn socket_for_connect(call: &Call, port: i64) -> Option<(Co, Owned)> {
    let data = this(call)?;
    if data.co().is_some() {
        report(call, libc::EISCONN, &strerror(libc::EISCONN));
        return None;
    }
    let kind = type_property(call);
    let tcp = socket_type(kind).is_some_and(SocketType::is_tcp);
    if tcp && !verify_port(port) {
        warn(true, "The port is invalid");
        return None;
    }
    let (socket, owner) = create_socket(call, data, kind)?;
    let settings = setting(call);
    if let Some(settings) = settings.as_ref().and_then(|value| value.array())
        && !crate::socket_options::socket_set(socket.handle(), settings)
    {
        socket.close();
        return None;
    }
    Some((socket, owner))
}

/// The socket for a datagram call: the client's, or a new one.
fn datagram_socket(call: &Call) -> Option<(Co, Owned)> {
    if let Some(owner) = this(call)?.zsocket() {
        return Some((Sock::of(&owner)?.co()?, owner));
    }
    socket_for_connect(call, 0)
}

/// The client's socket, if it has one.
fn client_socket(call: &Call) -> Option<Co> {
    this(call)?.co()
}

/// `__construct(int $type)`.
fn construct(call: &Call) {
    let Ok(kind) = call.arity(1, 1).and_then(|()| call.long(1, 0)) else {
        return call.set_bool(false);
    };
    if !check_type(kind, "Swoole\\Coroutine\\Client") {
        return call.set_bool(false);
    }
    swoole_rs_phpruntime::check_reactor();
    if let Some(props) = props(call) {
        props.long(c"type", kind);
    }
    call.set_bool(true);
}

/// `__destruct()`: nothing; the socket closes when the object is freed.
fn destruct(_call: &Call) {}

/// `set(array $settings): bool`.
fn set(call: &Call) {
    let Ok(array) = client_coro::parse_class_swoole_coroutine_client_set(call) else {
        return call.set_bool(false);
    };
    // A settings conversion may call back into PHP and close the client.
    let owner = this(call).and_then(Data::zsocket);
    let socket = owner
        .as_ref()
        .and_then(|value| Sock::of(value))
        .and_then(Sock::co);
    // Kept to the end: the destructor of a `package_length_func` this replaces may
    // call set() again, and finds this one complete.
    let _replaced =
        socket.and_then(|socket| swoole_rs_hooks::socket_extra::length_owner(socket.handle()));
    if let Some(socket) = socket
        && !crate::socket_options::socket_set(socket.handle(), array)
    {
        swoole_rs_phpswoole::invalid_setting(c"failed to apply coroutine client settings");
        return;
    }
    if let Some(settings) = call.value(1) {
        crate::net::merge_setting(call, &CLIENT, settings);
    }
    call.set_bool(true);
}

/// `connect(string $host, int $port = 0, float $timeout = 0, int $sock_flag = 0): bool`.
fn connect(call: &Call) {
    let parsed = call.arity(1, 4).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.long(2, 0)?,
            call.double(3, 0.0)?,
            call.long(4, 0)?,
        ))
    });
    // The coroutine socket's connect ignores `$sock_flag`, as upstream's does.
    let Ok((host, port, timeout, _flags)) = parsed else {
        return call.set_bool(false);
    };
    if host.is_empty() {
        warn(true, "The host is empty");
        return call.set_bool(false);
    }
    let Some((socket, _hold)) = socket_for_connect(call, port) else {
        return call.set_bool(false);
    };
    if !socket.connect_host(host, port, timeout) {
        report_socket(call, socket);
        // A close that canceled this connect owns descriptor release.
        if socket.with_net(|net| net.read(SocketFields::close_deferred)) == Some(false) {
            socket.close();
        }
        return call.set_bool(false);
    }
    socket.set_timeout(timeout, swoole_rs_corebase::reactor::TimeoutKind::RDWR);
    if let Some(props) = props(call) {
        props.bool(c"connected", true);
    }
    call.set_bool(true);
}

/// `send(string $data, float $timeout = 0): int|false`.
fn send(call: &Call) {
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.string(1, b"")?, call.double(2, 0.0)?)));
    let Ok((data, timeout)) = parsed else {
        return call.set_bool(false);
    };
    if data.is_empty() {
        warn(true, "data to send is empty");
        return call.set_bool(false);
    }
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    let Some(sent) = socket.send(Transfer::SendAll, data, timeout) else {
        report_socket(call, socket);
        return call.set_bool(false);
    };
    if sent < data.len() && socket.err_code() != 0 {
        report_socket(call, socket);
    }
    call.set_long(sent.c_cast());
}

/// `sendto(string $host, int $port, string $data): bool`.
fn sendto(call: &Call) {
    let parsed = call
        .arity(3, 3)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?, call.string(3, b"")?)));
    let Ok((host, port, data)) = parsed else {
        return call.set_bool(false);
    };
    if data.is_empty() {
        return call.set_bool(false);
    }
    let Some((socket, _hold)) = datagram_socket(call) else {
        return call.set_bool(false);
    };
    if socket
        .with_net(|net| net.read(SocketFields::is_tcp))
        .unwrap_or(false)
        && !verify_port(port)
    {
        warn(true, "The port is invalid");
        return call.set_bool(false);
    }
    if socket.sendto(host, port, data).is_none() {
        report_socket(call, socket);
        return call.set_bool(false);
    }
    call.set_bool(true);
}

/// `recvfrom(int $length, &$address, &$port = 0): string|false`.
fn recvfrom(call: &mut Call) {
    let Ok(length) = call.arity(2, 3).and_then(|()| call.long(1, 0)) else {
        return call.set_bool(false);
    };
    let Some(length) = usize::try_from(length).ok().filter(|length| *length > 0) else {
        return call.set_bool(false);
    };
    let Some((socket, _hold)) = datagram_socket(call) else {
        return call.set_bool(false);
    };
    let mut buffer = ZBuf::with_capacity(length);
    // A zero timeout leaves the socket's own.
    if socket.recvfrom(&mut buffer, 0.0).is_none() {
        report_socket(call, socket);
        return call.set_bool(false);
    }
    let (peer, peer_port) = socket.address();
    call.assign(2, Owned::string(ZString::new(peer.to_bytes())));
    if call.num_args() >= 3 {
        call.assign(3, Owned::long(i64::from(peer_port)));
    }
    call.set_zstring(buffer.into_zstring());
}

/// `sendfile(string $filename, int $offset = 0, int $length = 0): bool`.
fn sendfile(call: &Call) {
    let Some((file, offset, length)) = crate::net::sendfile_args(call) else {
        return call.set_bool(false);
    };
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    if !SocketType::from_raw(socket.kind()).is_some_and(SocketType::is_stream) {
        if let Some(props) = props(call) {
            props.long(c"errCode", libc::EINVAL.into());
            props.bytes(c"errMsg", b"dgram socket cannot use sendfile");
        }
        return call.set_bool(false);
    }
    if socket.sendfile(file, offset, length) {
        call.set_bool(true);
    } else {
        report_socket(call, socket);
        call.set_bool(false);
    }
}

/// `recv(float $timeout = 0): string|false`: a framed packet when a length or
/// EOF protocol is set, else whatever one read returns.
fn recv(call: &Call) {
    let Ok(timeout) = call.arity(0, 1).and_then(|()| call.double(1, 0.0)) else {
        return call.set_bool(false);
    };
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    let (received, result) = if socket.packet_mode() {
        let received = socket.recv_packet(timeout, false);
        match received {
            Some(length @ 1..) => socket
                .pop_packet(length)
                .map_or((None, None), |packet| (received, Some(packet))),
            _ => (received, None),
        }
    } else {
        let length = usize::try_from(PHP_BUFFER_SIZE).unwrap_or(0) - size_of::<zend_string>();
        let mut buffer = ZBuf::with_capacity(length);
        let received = socket.receive(Transfer::Recv, &mut buffer, timeout);
        (
            received,
            (received > Some(0)).then(|| buffer.into_zstring()),
        )
    };
    match result {
        _ if received.is_none() => {
            report_socket(call, socket);
            call.set_bool(false);
        }
        Some(result) => call.set_zstring(result),
        None => call.set_empty_string(),
    }
}

/// `peek(int $length = 65535): string|false`.
fn peek(call: &Call) {
    let Ok(length) = call
        .arity(0, 1)
        .and_then(|()| call.long(1, PHP_BUFFER_SIZE))
    else {
        return call.set_bool(false);
    };
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    let length = usize::try_from(length).unwrap_or(0);
    if length == 0 {
        warn(true, "length must be greater than 0");
        return call.set_bool(false);
    }
    let mut buffer = ZBuf::with_capacity(length);
    if socket
        .receive(Transfer::Peek(0), &mut buffer, 0.0)
        .is_none()
    {
        report_socket(call, socket);
        return call.set_bool(false);
    }
    call.set_zstring(buffer.into_zstring());
}

/// `isConnected(): bool`.
fn is_connected(call: &Call) {
    call.set_bool(client_socket(call).is_some_and(Co::is_connected));
}

/// `["host" => .., "address" => .., "port" => ..]` into the return value
/// ("host" is kept for backward compatibility).
fn set_endpoint(call: &Call, address: &CStr, port: c_int) {
    let mut endpoint = OwnedArray::default();
    endpoint.insert_bytes(b"host", Some(address.to_bytes()));
    endpoint.insert_bytes(b"address", Some(address.to_bytes()));
    endpoint.insert_long(b"port", i64::from(port));
    call.set_owned(endpoint.into_owned());
}

/// `getsockname(): array|false`.
fn getsockname(call: &Call) {
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    if !socket.getsockname() {
        report_socket(call, socket);
        return call.set_bool(false);
    }
    let (address, port) = socket.address();
    set_endpoint(call, &address, port);
}

/// `getpeername(): array|false`.
fn getpeername(call: &Call) {
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    let Some((address, port)) = socket.getpeername() else {
        report_socket(call, socket);
        return call.set_bool(false);
    };
    set_endpoint(call, &address, port);
}

/// `exportSocket(): Socket|false`: the client's `Coroutine\Socket`, shared.
fn export_socket(call: &Call) {
    match this(call).and_then(Data::zsocket) {
        Some(zsocket) => call.set_owned(zsocket),
        None => call.set_bool(false),
    }
}

/// `close(): bool`.
fn close(call: &Call) {
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    if let Some(props) = props(call) {
        props.own().bool(c"connected", false);
    }
    match socket.close_trapped(true) {
        Ok(true) => call.set_bool(true),
        Ok(false) => {
            report_socket(call, socket);
            call.set_bool(false);
        }
        Err(error) => error.defer(),
    }
}

/// `enableSSL(): bool`.
fn enable_ssl(call: &Call) {
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    if !SocketType::from_raw(socket.kind()).is_some_and(SocketType::is_tcp) {
        report_code(call, libc::ESOCKTNOSUPPORT);
        return call.set_bool(false);
    }
    if socket.has_ssl() || !crate::socket_options::enable_ssl(socket) {
        report_code(call, libc::EISCONN);
        return call.set_bool(false);
    }
    let kept = setting(call);
    let settings = kept
        .as_ref()
        .and_then(|value| value.array())
        .filter(|settings| settings.count() > 0);
    if let Some(settings) = settings {
        crate::socket_options::apply(socket, settings, swoole_rs_phpswoole::SocketSettings::Ssl);
    }
    if !socket.ssl_handshake() {
        report_socket(call, socket);
        return call.set_bool(false);
    }
    call.set_bool(true);
}

/// `getPeerCert(): string|false`.
fn peer_cert(call: &Call) {
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    if !socket.has_ssl() {
        report_code(call, libc::EISCONN);
        return call.set_bool(false);
    }
    match socket.peer_cert() {
        Some(cert) => call.set_zstring(cert),
        None => call.set_bool(false),
    }
}

/// `verifyPeerCert(bool $allow_self_signed = false): bool`; the socket is
/// checked first.
fn verify_peer_cert(call: &Call) {
    let Some((socket, _hold)) = connected(call) else {
        return;
    };
    if !socket.has_ssl() {
        report_code(call, libc::ENOTCONN);
        return call.set_bool(false);
    }
    let Ok(allow) = call.arity(0, 1).and_then(|()| call.bool(1, false)) else {
        return call.set_bool(false);
    };
    call.set_bool(socket.verify_peer(allow));
}

swoole_rs_zend::handlers! {
    zim_swoole_client_coro___construct => construct;
    zim_swoole_client_coro___destruct => destruct;
    zim_swoole_client_coro_set => set;
    zim_swoole_client_coro_connect => connect;
    zim_swoole_client_coro_recv => recv;
    zim_swoole_client_coro_peek => peek;
    zim_swoole_client_coro_send => send;
    zim_swoole_client_coro_sendfile => sendfile;
    zim_swoole_client_coro_sendto => sendto;
    zim_swoole_client_coro_recvfrom => recvfrom;
    zim_swoole_client_coro_enableSSL => enable_ssl;
    zim_swoole_client_coro_getPeerCert => peer_cert;
    zim_swoole_client_coro_verifyPeerCert => verify_peer_cert;
    zim_swoole_client_coro_exportSocket => export_socket;
    zim_swoole_client_coro_isConnected => is_connected;
    zim_swoole_client_coro_getsockname => getsockname;
    zim_swoole_client_coro_getpeername => getpeername;
    zim_swoole_client_coro_close => close;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_types_drop_their_flags() {
        const SOCK_TCP: i64 = 1;
        const SOCK_TCP6: i64 = 3;
        assert_eq!(type_code(SOCK_TCP | (1 << 9)), 1, "SSL is a flag");
        assert_eq!(type_code(SOCK_TCP6 | (1 << 12)), 3, "KEEP is a flag");
        assert_eq!(type_code(7), 7, "unknown types stay unknown");
    }

    #[test]
    fn ports_verify_as_for_connect() {
        assert!(!verify_port(0), "connect needs a port");
        assert!(verify_port(65535), "the last port is valid");
        assert!(!verify_port(65536), "ports are 16-bit");
        assert!(!verify_port(-1), "ports are positive");
        assert!(
            verify_port((1 << 32) + 80),
            "upstream truncates to int first"
        );
    }
}
