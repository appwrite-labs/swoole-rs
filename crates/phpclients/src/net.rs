//! `Swoole\Client`: registration, the object and every method, over
//! `network::Client`. The object holds a [`Conn`]: crates/clients' client plus what
//! the PHP layer keeps beside it (the persistent-connection key and count and
//! the `recv` framing buffer). A `SWOOLE_KEEP` connection outlives its object
//! in the pool. Each method parses as upstream's ZPP block does; operations
//! that can run PHP code go through `Cli::run` inside `zend_try`.
use crate::native::{self, Cli, ErrorKind};
use libc::c_int;
use std::{
    cell::Cell,
    ffi::{CStr, CString},
    rc::Rc,
};
use swoole_rs_clients::protocol::Protocol;
use swoole_rs_clients::{
    client::{self as state, Handle, Owner},
    pool::Pool,
    valid_port,
};
use swoole_rs_corebase::buffer::string::find_delimiter;
use swoole_rs_corebase::constants::SocketType;
use swoole_rs_corebase::net_types::SocketAddress;
use swoole_rs_corebase::reactor::{IdleSocket, Socket as Net, SocketFields};
use swoole_rs_corebase::{CCast, CellExt};
use swoole_rs_phpruntime::Report;
use swoole_rs_phpstubs::client;
use swoole_rs_phpswoole::{Switch, built_with, display_errors};
use swoole_rs_zend::{
    Call, Class, Custom, CustomClass, E_ERROR, E_WARNING, Minit, ObjectRef, Owned, OwnedArray,
    Props, Value, ZStr, ZString,
    bailout::{self, Bailout},
    host::callable::Callable,
    string::ZBuf,
    sys::{IS_ARRAY, IS_UNDEF, ZEND_ACC_PUBLIC, zend_class_entry},
};
use swoole_rs_zend::{method_table, sys as z};

/// `SW_FLAG_ASYNC`, `SW_FLAG_SYNC`, `SW_FLAG_KEEP` and `SW_SOCK_SSL`.
const FLAG_ASYNC: i64 = 1 << 10;
const FLAG_SYNC: i64 = 1 << 11;
const FLAG_KEEP: i64 = 1 << 12;
pub(crate) const SOCK_SSL: i64 =
    swoole_rs_corebase::constants::SocketFlag::SW_SOCK_SSL.bits() as i64;
/// `SW_PHP_CLIENT_BUFFER_SIZE`, `SW_BUFFER_SIZE_STD` and `SW_BUFFER_SIZE_BIG`.
pub(crate) const PHP_BUFFER_SIZE: i64 = 65535;
const BUFFER_SIZE_STD: usize = swoole_rs_corebase::constants::SW_BUFFER_SIZE_STD as usize;
const BUFFER_SIZE_BIG: usize = swoole_rs_corebase::constants::SW_BUFFER_SIZE_BIG as usize;
/// `SW_CLIENT_CONNECT_TIMEOUT`.
pub(crate) const CONNECT_TIMEOUT: f64 = swoole_rs_corebase::constants::SW_CLIENT_CONNECT_TIMEOUT;
/// `SW_ERROR_CLIENT_NO_CONNECTION` and `SW_ERROR_INVALID_PARAMS`.
const NO_CONNECTION: c_int = swoole_rs_error::ErrorCode::SW_ERROR_CLIENT_NO_CONNECTION as c_int;
pub(crate) const INVALID_PARAMS: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_INVALID_PARAMS as c_int;

/// One connection: the `network::Client` and what the PHP layer keeps with it
/// (upstream's `keep`, `server_id`, `reuse_count`, `buffer` and
/// `ssl_wait_handshake` client fields).
///
/// The object shares it (`Rc`, cells), so PHP code a method runs can re-enter
/// the object and [`release`] the connection while the method still holds it:
/// the client's owner lives in it, so handles a method borrows outlive any such
/// release, and the last holder's drop destroys the client. `close()` pools a
/// connection only when no method holds it.
pub(crate) struct Conn {
    owner: Owner,
    /// [`release`] ran: the last holder's drop destroys the client.
    released: Cell<bool>,
    key: Vec<u8>,
    keep: Cell<bool>,
    shared: bool,
    needs_callback: bool,
    reuse_count: u32,
    /// `cli->buffer`: taken for the length of a framed `recv`.
    frame: Cell<Frame>,
    pub(crate) ssl_wait: Cell<bool>,
}

/// `cli->buffer`'s bytes, and its size (0: no buffer).
#[derive(Default)]
struct Frame {
    buffer: Vec<u8>,
    size: usize,
}

impl Conn {
    pub(crate) fn new(owner: Owner) -> Self {
        Self {
            owner,
            released: Cell::new(false),
            key: Vec::new(),
            keep: Cell::new(false),
            shared: false,
            needs_callback: false,
            reuse_count: 0,
            frame: Cell::default(),
            ssl_wait: Cell::new(false),
        }
    }

    /// The client, lent while the connection lives.
    pub(crate) const fn cli(&self) -> Cli<'_> {
        Cli::of(&self.owner)
    }

    /// PHP code a call reached released the connection: errCode says it is
    /// not connected, as for a closed client.
    fn released(&self, object: Obj) -> bool {
        if self.released.get() {
            set_last_error(NO_CONNECTION);
            set_err_code(object, NO_CONNECTION);
        }
        self.released.get()
    }

    pub(crate) fn flag(&self, name: state::Flag) -> bool {
        self.cli().get().flag(name)
    }

    pub(crate) fn set_flag(&self, name: state::Flag, value: bool) {
        self.cli().get().set(name, value);
    }

    pub(crate) fn has_socket(&self) -> bool {
        self.cli().net().is_some()
    }

    /// `cli->socket->check_liveness()` of a client that has a socket.
    fn alive(&self) -> bool {
        self.cli().net().is_some_and(|net| {
            // A quiet descriptor can still have a partially consumed TLS record.
            !swoole_rs_corebase::tls::Ssl::of(net).is_some_and(|ssl| ssl.get().has_pending())
                && swoole_rs_corebase::tls::upstream::check_liveness(net)
        })
    }

    pub(crate) fn fd(&self) -> c_int {
        self.cli().net().map_or(-1, Net::fd)
    }

    fn socket_type(&self) -> Option<SocketType> {
        let net = self.cli().net()?;
        net.read(SocketFields::kind)
    }

    pub(crate) fn is_stream(&self) -> bool {
        self.socket_type().is_some_and(SocketType::is_stream)
    }

    pub(crate) fn has_ssl(&self) -> bool {
        self.cli()
            .net()
            .is_some_and(|net| net.read(|record| !record.ssl().is_null()))
    }
}

impl Drop for Conn {
    /// A released connection's last holder destroys the client; the handler
    /// or event that dropped it raises a bailout as its last step. A connection
    /// dropped unreleased (its object freed without `close()`) keeps its client,
    /// as does a destroy that bailed out. Pooled clients are released at shutdown.
    fn drop(&mut self) {
        if !self.released.get() {
            return self.owner.keep();
        }
        if let Err(bailout) = native::destroy(self.cli()) {
            self.owner.keep();
            bailout.defer();
        }
    }
}

/// `ClientObject` without its `zend_object`; `Swoole\Async\Client` inherits
/// it. Freeing the object drops it, and with it the async callbacks
/// (`php_swoole_client_async_free_object`), each deferring a destructor's bailout.
///
/// Cells, so PHP code a method runs can re-enter the same object's methods
/// while it holds the data: nothing borrows it mutably.
#[derive(Default)]
pub(crate) struct Data {
    conn: Cell<Option<Rc<Conn>>>,
    /// `getSocket()`'s socket (`IS_UNDEF`: none).
    zsocket: Cell<Owned>,
    /// The async callbacks, by [`crate::async_net`] slot.
    pub(crate) callbacks: [Cell<Option<Rc<Callable>>>; 7],
    /// `on()` ran: the async client is initialised.
    pub(crate) listening: Cell<bool>,
    /// The reference an async `connect()` holds on its own object until the
    /// connection is released.
    pub(crate) held: Cell<Option<Owned>>,
}

impl Custom for Data {
    fn class() -> &'static CustomClass<Self> {
        &CLIENT
    }
    fn new() -> Self {
        Self::default()
    }
    /// Only shutdown frees an object a connection still holds: the hold goes
    /// as the release would have given it up, without releasing the object.
    fn free(&self, _properties: swoole_rs_zend::FreeProperties<'_>) {
        if let Some(held) = self.held.take() {
            held.delref();
        }
    }
}

impl Data {
    /// The object's connection, if it holds one.
    pub(crate) fn conn(&self) -> Option<Rc<Conn>> {
        self.conn.with_taken(|held| held.clone())
    }

    pub(crate) fn has_conn(&self) -> bool {
        self.conn.with_taken(|held| held.is_some())
    }

    pub(crate) fn set_conn(&self, conn: Option<Rc<Conn>>) {
        drop(self.conn.replace(conn));
    }

    /// A new reference to `getSocket()`'s socket, if it has one.
    fn zsocket(&self) -> Option<Owned> {
        self.zsocket
            .with_taken(|held| (held.kind() != IS_UNDEF).then(|| held.copy()))
    }
}

/// A `Swoole\Client` (or `Swoole\Async\Client`, which inherits its data)
/// object, live for `'a`, and its data.
#[derive(Clone, Copy)]
pub(crate) struct Obj<'a>(ObjectRef<'a>, &'a Data);

impl<'a> Obj<'a> {
    /// `object` and its data, or Swoole's fatal error for an object without.
    #[track_caller]
    fn of(object: Option<ObjectRef<'a>>, what: &str) -> Self {
        let data = object.and_then(ObjectRef::custom::<Data>);
        match (object, data) {
            (Some(object), Some(data)) => Self(object, data),
            _ => swoole_rs_corebase::fatal(what),
        }
    }

    /// `object` and its data: Swoole's fatal error for an object without.
    pub(crate) fn new(object: Option<ObjectRef<'a>>) -> Self {
        Self::of(object, "a client object without its data")
    }

    /// `$this` of a client method: client methods are non-static, so `$this`
    /// is a client object (or an async one), live for the call.
    pub(crate) fn this(call: &'a Call) -> Self {
        let object = call.this_value().and_then(Value::object_ref);
        Self::of(object, "a client method's $this without its data")
    }

    pub(crate) fn object(self) -> ObjectRef<'a> {
        self.0
    }

    pub(crate) fn data(self) -> &'a Data {
        self.1
    }

    /// Property writes, under the object's own class.
    pub(crate) fn props(self) -> Props<'a> {
        Props::of(None, self.0).own()
    }

    /// `ZSTR_VAL(Z_OBJCE_P(object)->name)`.
    pub(crate) fn class_name(self) -> &'a CStr {
        self.props().class_entry().name().c_str()
    }

    /// The property `name`, which the client class declares.
    fn property(self, name: &CStr) -> Owned {
        let slot = self.props().slot(name);
        slot.unwrap_or_else(|| swoole_rs_corebase::fatal("an undeclared client property"))
    }
}

pub(crate) static CLIENT: CustomClass<Data> = CustomClass::new();
static EXCEPTION: Class = Class::new();
thread_local! {
    /// The persistent connections (`long_connections`), keyed by server id: a
    /// thread's own, as its connections' sockets belong to its reactor.
    static POOL_PID: Cell<c_int> = const { Cell::new(0) };
    static POOL: Cell<Option<Pool<Box<Conn>>>> = const { Cell::new(None) };
}

/// `f` with this thread's pool, which is taken out meanwhile (`f` only
/// pushes, takes or removes).
fn long_connections<R>(f: impl FnOnce(&mut Option<Pool<Box<Conn>>>) -> R) -> R {
    let pid = swoole_rs_corebase::sys::getpid();
    if POOL_PID.replace(pid) != pid {
        clear_local_clients();
    }
    POOL.with(|cell| cell.with_taken(f))
}

/// Native framing survives checkout. The PHP callable and private pointers
/// belong to the old request and must never be sent to the next VM.
struct IdleClient {
    socket: IdleSocket,
    reuse: u32,
    needs_callback: bool,
    length: bool,
    eof: bool,
    split: bool,
    delimiter: [u8; 8],
    delimiter_len: u8,
    kind: u8,
    size: u8,
    offset: u16,
    body: u16,
    max: u32,
    measure: Option<swoole_rs_clients::protocol::GetPackageLength>,
    header: Option<swoole_rs_clients::protocol::GetPackageLengthSize>,
}

impl IdleClient {
    fn park(conn: &Conn, socket: IdleSocket, needs_callback: bool) -> Self {
        let record = conn.cli().get().record();
        let p = record.protocol;
        Self {
            socket,
            reuse: conn.reuse_count,
            needs_callback,
            length: record.open_length_check,
            eof: record.open_eof_check,
            split: p.split_by_eof,
            delimiter: p.package_eof,
            delimiter_len: p.package_eof_len,
            kind: p.package_length_type,
            size: p.package_length_size,
            offset: p.package_length_offset,
            body: p.package_body_offset,
            max: p.package_max_length,
            measure: p.get_package_length,
            header: p.get_package_length_size,
        }
    }

    fn restore(self, conn: &mut Conn) -> bool {
        if !conn
            .cli()
            .net()
            .is_some_and(|net| net.edit(|record| record.resume_idle(self.socket)))
        {
            return false;
        }
        conn.reuse_count = self.reuse.wrapping_add(1);
        conn.needs_callback = self.needs_callback;
        conn.cli().get().edit_record(|record| {
            record.open_length_check = self.length;
            record.open_eof_check = self.eof;
            record.protocol = Protocol {
                split_by_eof: self.split,
                package_eof: self.delimiter,
                package_eof_len: self.delimiter_len,
                package_length_type: self.kind,
                package_length_size: self.size,
                package_length_offset: self.offset,
                package_body_offset: self.body,
                package_max_length: self.max,
                get_package_length: self.measure,
                get_package_length_size: self.header,
                ..Protocol::EMPTY
            };
        });
        true
    }
}

struct SharedPool {
    idle: Pool<IdleClient>,
    count: usize,
    limit: usize,
}

fn shared_pool<R>(f: impl FnOnce(&mut SharedPool) -> R) -> Option<R> {
    use std::sync::{Mutex, OnceLock};
    static SHARED: OnceLock<(c_int, Mutex<Option<SharedPool>>)> = OnceLock::new();
    let pid = swoole_rs_corebase::sys::getpid();
    let (owner, pool) = SHARED.get_or_init(|| (pid, Mutex::new(None)));
    // Never borrow the parent's connections or wait on a mutex inherited across fork.
    if *owner != pid {
        if let Ok(mut inherited) = pool.try_lock() {
            *inherited = None;
        }
        return None;
    }
    let mut guard = pool
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.is_none() {
        let descriptors = swoole_rs_corebase::swr_v1_core_max_sockets(4096);
        *guard = Some(SharedPool {
            idle: Pool::create()?,
            count: 0,
            limit: usize::try_from(descriptors).unwrap_or(4096) / 4,
        });
    }
    guard.as_mut().map(f)
}

impl SharedPool {
    fn take(&mut self, key: &[u8]) -> Option<IdleClient> {
        let entry = self.idle.take(key)?;
        self.count -= 1;
        self.idle.remove_empty(key);
        Some(entry)
    }

    fn put(&mut self, key: &[u8], client: IdleClient) {
        if self.count < self.limit && self.idle.push(key, client).is_ok() {
            self.count += 1;
        }
    }
}

/// Close request-local connections before the thread's PHP state is torn down.
pub extern "C" fn clear_local_clients() {
    drop(POOL.take());
}

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_client___construct, &client::arginfo_class_Swoole_Client___construct, z::ZEND_ACC_PUBLIC;
        c"__destruct" => zim_swoole_client___destruct, &client::arginfo_class_Swoole_Client___destruct, z::ZEND_ACC_PUBLIC;
        c"set" => zim_swoole_client_set, &client::arginfo_class_Swoole_Client_set, z::ZEND_ACC_PUBLIC;
        c"connect" => zim_swoole_client_connect, &client::arginfo_class_Swoole_Client_connect, z::ZEND_ACC_PUBLIC;
        c"recv" => zim_swoole_client_recv, &client::arginfo_class_Swoole_Client_recv, z::ZEND_ACC_PUBLIC;
        c"send" => zim_swoole_client_send, &client::arginfo_class_Swoole_Client_send, z::ZEND_ACC_PUBLIC;
        c"sendfile" => zim_swoole_client_sendfile, &client::arginfo_class_Swoole_Client_sendfile, z::ZEND_ACC_PUBLIC;
        c"sendto" => zim_swoole_client_sendto, &client::arginfo_class_Swoole_Client_sendto, z::ZEND_ACC_PUBLIC;
        c"shutdown" => zim_swoole_client_shutdown, &client::arginfo_class_Swoole_Client_shutdown, z::ZEND_ACC_PUBLIC;
        c"enableSSL" => zim_swoole_client_enableSSL, &client::arginfo_class_Swoole_Client_enableSSL, z::ZEND_ACC_PUBLIC;
        c"getPeerCert" => zim_swoole_client_getPeerCert, &client::arginfo_class_Swoole_Client_getPeerCert, z::ZEND_ACC_PUBLIC;
        c"verifyPeerCert" => zim_swoole_client_verifyPeerCert, &client::arginfo_class_Swoole_Client_verifyPeerCert, z::ZEND_ACC_PUBLIC;
        c"isConnected" => zim_swoole_client_isConnected, &client::arginfo_class_Swoole_Client_isConnected, z::ZEND_ACC_PUBLIC;
        c"getsockname" => zim_swoole_client_getsockname, &client::arginfo_class_Swoole_Client_getsockname, z::ZEND_ACC_PUBLIC;
        c"getpeername" => zim_swoole_client_getpeername, &client::arginfo_class_Swoole_Client_getpeername, z::ZEND_ACC_PUBLIC;
        c"close" => zim_swoole_client_close, &client::arginfo_class_Swoole_Client_close, z::ZEND_ACC_PUBLIC;
        // SWOOLE_SOCKETS_SUPPORT builds only; MINIT drops it from the others.
        c"getSocket" => zim_swoole_client_getSocket, &client::arginfo_class_Swoole_Client_getSocket, z::ZEND_ACC_PUBLIC;
    ];
}

/// `swoole_client_ce`: `Swoole\Client`'s class entry, null before MINIT.
#[must_use]
pub fn client_class() -> *mut zend_class_entry {
    CLIENT.entry()
}

/// `Swoole\Client`.
#[must_use]
pub fn client() -> &'static Class {
    &CLIENT
}

/// `php_swoole_client_minit`, after `Swoole\Exception` is registered.
/// # Errors
/// A registration bailed out.
pub fn php_swoole_client_minit(minit: &Minit) -> Result<(), Bailout> {
    extern "C" fn after_fork(_: *mut std::ffi::c_void) {
        clear_local_clients();
        shared_pool(|_| ());
    }
    swoole_rs_corebase::swoole_add_hook(swoole_rs_corebase::HookType::AFTER_FORK, after_fork, 1);
    let methods = if built_with(Switch::Sockets) {
        METHODS.table()
    } else {
        METHODS.without(&[c"getSocket"])
    };
    minit.register_object::<Data>(c"Swoole\\Client", methods, 0);
    minit.register_child(
        &EXCEPTION,
        c"Swoole\\Client\\Exception",
        swoole_rs_zend::arginfo::Table::NONE,
        minit.parent(swoole_rs_phpswoole::exception()),
        |_, _| {},
    );
    minit.property_long(&CLIENT, c"errCode", 0, ZEND_ACC_PUBLIC);
    minit.property_long(&CLIENT, c"sock", -1, ZEND_ACC_PUBLIC);
    minit.property_bool(&CLIENT, c"reuse", false, ZEND_ACC_PUBLIC);
    minit.property_long(&CLIENT, c"reuseCount", 0, ZEND_ACC_PUBLIC);
    minit.property_long(&CLIENT, c"type", 0, ZEND_ACC_PUBLIC);
    minit.property_null(&CLIENT, c"id", ZEND_ACC_PUBLIC);
    minit.property_null(&CLIENT, c"setting", ZEND_ACC_PUBLIC);
    for (name, value) in [
        (c"MSG_OOB", libc::MSG_OOB),
        (c"MSG_PEEK", libc::MSG_PEEK),
        (c"MSG_DONTWAIT", libc::MSG_DONTWAIT),
        (c"MSG_WAITALL", libc::MSG_WAITALL),
        (c"SHUT_RDWR", libc::SHUT_RDWR),
        (c"SHUT_RD", libc::SHUT_RD),
        (c"SHUT_WR", libc::SHUT_WR),
    ] {
        minit.class_constant_long(&CLIENT, name, i64::from(value));
    }
    for (name, value) in [
        (c"SWOOLE_SYNC", FLAG_SYNC),
        (c"SWOOLE_ASYNC", FLAG_ASYNC),
        (c"SWOOLE_KEEP", FLAG_KEEP),
    ] {
        minit.long_constant(name, value);
    }
    Ok(())
}

pub(crate) fn this<'c>(call: &'c Call<'_>) -> &'c Data {
    Obj::this(call).data()
}

/// The object's connection.
pub(crate) fn conn(call: &Call) -> Option<Rc<Conn>> {
    this(call).conn()
}

/// `php_swoole_client_get_type`: the socket type's code without the client flags.
pub(crate) fn type_code(kind: i64) -> c_int {
    (kind & !(FLAG_SYNC | FLAG_ASYNC | FLAG_KEEP | SOCK_SSL)).c_cast()
}

/// The socket type [`type_code`] names, if any.
pub(crate) fn socket_type(kind: i64) -> Option<SocketType> {
    SocketType::from_raw(type_code(kind))
}

/// `php_swoole_error` and friends (`kind`) at `level`, deferring a bailout.
pub(crate) fn report(kind: ErrorKind, level: c_int, message: &str) {
    let message = CString::new(message).unwrap_or_default();
    let kind = match kind {
        ErrorKind::Error => Report::Swoole,
        ErrorKind::Fatal => Report::Fatal,
        // `php_swoole_core_error`.
        ErrorKind::Core if display_errors() || level == E_ERROR => Report::Docref,
        ErrorKind::Core => return,
    };
    bailout::defer(swoole_rs_phpruntime::report(kind, level, &message));
}

pub(crate) fn warn(kind: ErrorKind, message: &str) {
    report(kind, E_WARNING, message);
}

/// `php_swoole_sys_error(E_WARNING, ...)` of the failure that set `error`.
pub(crate) fn warn_sys(message: &str, error: c_int) {
    set_last_error(error);
    if !display_errors() {
        return;
    }
    let message = format!(
        "{message}, Error: {}[{error}]",
        swoole_rs_phpruntime::strerror(error).to_string_lossy()
    );
    let message = CString::new(message).unwrap_or_default();
    bailout::defer(swoole_rs_phpruntime::report(
        Report::Docref,
        E_WARNING,
        &message,
    ));
}

/// `swoole_set_last_error(code)` and `swoole_get_last_error()`.
pub(crate) use swoole_rs_corebase::log::{last_error, set_last_error};

/// `errCode = code`.
pub(crate) fn set_err_code(object: Obj, code: c_int) {
    object.props().long(c"errCode", i64::from(code));
}

pub(crate) use swoole_rs_corebase::sys::errno;

/// `swoole_strerror(code)`.
pub(crate) fn strerror(code: c_int) -> String {
    swoole_rs_phpruntime::strerror(code)
        .to_string_lossy()
        .into_owned()
}

/// Defer a bailout and say whether there was one.
pub(crate) fn bailed<T>(result: Result<T, Bailout>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(bailout) => {
            bailout.defer();
            None
        }
    }
}

/// `php_swoole_client_free`: release the connection's timer, length callable,
/// pool entry and client, then the exported socket. The client is destroyed
/// now unless a method that re-entered PHP still holds the connection; then
/// its last drop does it.
pub(crate) fn release(object: Obj, conn: Rc<Conn>) -> Result<(), Bailout> {
    if conn.released.get() {
        return Ok(());
    }
    if conn.keep.get() {
        long_connections(|pool| pool.as_mut().map(|pool| pool.remove_empty(&conn.key)));
    }
    let data = object.data();
    data.set_conn(None);
    conn.released.set(true);
    let destroyed = if Rc::strong_count(&conn) == 1 {
        drop(conn);
        bailout::outcome(())
    } else {
        Ok(())
    };
    // The reference the object took in getSocket().
    drop(data.zsocket.take());
    destroyed
}

/// `php_swoole_client_get_cli_safe`: the connected client; else errCode and a
/// warning say it is not connected.
pub(crate) fn connected(call: &Call) -> Option<Rc<Conn>> {
    let object = Obj::this(call);
    if let Some(conn) = conn(call)
        && conn.has_socket()
    {
        if conn.flag(state::Flag::Active) {
            return Some(conn);
        }
        if conn.flag(state::Flag::AsyncConnect) {
            conn.set_flag(state::Flag::AsyncConnect, false);
            let mut error: c_int = -1;
            if swoole_rs_corebase::sys::getsockopt(
                conn.fd(),
                libc::SOL_SOCKET,
                libc::SO_ERROR,
                &mut error,
            )
            .is_ok()
                && error == 0
            {
                conn.set_flag(state::Flag::Active, true);
                return Some(conn);
            }
            bailed(release(object, conn))?;
        }
    }
    set_last_error(NO_CONNECTION);
    set_err_code(object, last_error());
    warn(ErrorKind::Error, "client is not connected to server");
    None
}

/// `__construct`'s type check: the socket type, or a `TypeError` like upstream's,
/// which names the active function: `class`'s `__construct`, which declares it.
pub(crate) fn check_type(kind: i64, class: &str) -> bool {
    if socket_type(kind).is_some_and(|kind| kind.is_stream() || kind.is_dgram()) {
        return true;
    }
    let message = format!(
        "{class}::__construct() expects parameter 1 to be client type, unknown type {kind} given"
    );
    swoole_rs_zend::type_error(&CString::new(message).unwrap_or_default());
    false
}

/// The object's `type` property, or None after upstream's fatal error.
pub(crate) fn type_property(object: Obj, async_message: bool) -> Option<i64> {
    let ztype = object.property(c"type");
    if ztype.is_null() {
        let message = if async_message {
            "failed to get client type"
        } else {
            "failed to get swoole_client->type"
        };
        report(ErrorKind::Fatal, E_ERROR, message);
        return None;
    }
    Some(ztype.long())
}

/// The `setting` property when it is an array.
pub(crate) fn settings(object: Obj<'_>) -> Option<Owned> {
    let zset = object.property(c"setting");
    (zset.kind() == IS_ARRAY).then_some(zset)
}

/// `php_swoole_client_new`: a pooled or new connection for `host:port`.
fn connection(object: Obj, host: &[u8], port: i64, flags: Option<i64>) -> Option<Rc<Conn>> {
    let kind = type_property(object, false)?;
    let int_port = port.c_cast::<i32>();
    if socket_type(kind).is_some_and(SocketType::is_tcp) && !valid_port(int_port, false) {
        warn(ErrorKind::Fatal, "The port is invalid");
        set_last_error(INVALID_PARAMS);
        return None;
    }
    let id_value = object.property(c"id");
    let id = id_value.str().map(ZStr::bytes);
    let shared = built_with(Switch::Thread)
        && swoole_rs_phpswoole::globals().cli.get()
        && kind & (FLAG_KEEP | SOCK_SSL) == FLAG_KEEP
        && flags == Some(0)
        && socket_type(kind).is_some_and(SocketType::is_tcp)
        && id.is_some_and(|id| !id.is_empty())
        && shared_pool(|_| ()).is_some();
    let keep = kind & FLAG_KEEP != 0 && flags.is_some();
    let mut key = Vec::new();
    if keep {
        key.push(u8::from(kind & SOCK_SSL != 0));
        key.extend_from_slice(&swoole_rs_corebase::sys::getpid().to_ne_bytes());
        key.extend_from_slice(&type_code(kind).to_ne_bytes());
        key.extend_from_slice(&int_port.to_ne_bytes());
        key.push(u8::from(
            flags == Some(1) && socket_type(kind).is_some_and(SocketType::is_dgram),
        ));
        key.extend_from_slice(&host.len().to_ne_bytes());
        key.extend_from_slice(host);
        key.extend_from_slice(id.unwrap_or_default());
    }
    let mut conn = None;
    if keep && !shared {
        while let Some(mut pooled) =
            long_connections(|pool| pool.as_mut().and_then(|pool| pool.take(&key)))
        {
            pooled.released.set(false);
            if IdleSocket::quiet(pooled.fd()) && pooled.alive() {
                pooled.reuse_count = pooled.reuse_count.wrapping_add(1);
                conn = Some(pooled);
                break;
            }
            bailed(pooled.cli().run(state::close))?;
            bailed(release(object, Rc::new(*pooled)))?;
        }
    }
    let connection = if let Some(conn) = conn {
        *conn
    } else {
        let cli = match native::create(type_code(kind), false) {
            Ok(cli) => cli,
            Err(error) => {
                warn_sys("Client_create() failed", error);
                set_err_code(object, error);
                return None;
            }
        };
        let mut fresh = Conn::new(cli);
        fresh.shared = shared;
        if shared {
            while let Some(idle) = shared_pool(|pool| pool.take(&key)).flatten() {
                if idle.restore(&mut fresh) {
                    break;
                }
            }
        }
        fresh.key = key;
        fresh
    };
    object.props().long(c"sock", i64::from(connection.fd()));
    connection.keep.set(keep);
    if kind & SOCK_SSL != 0 && connection.reuse_count == 0 {
        // The synchronous client factory requests TLS here and returns the client regardless of the result.
        let _context = connection.cli().handle().enable_ssl();
    }
    Some(Rc::new(connection))
}

/// `__construct(int $type, bool $async = false, string $id = '')`.
fn construct(call: &Call) {
    let parsed = call.arity(1, 3).and_then(|()| {
        let kind = call.long(1, 0)?;
        let is_async = call.bool(2, false)?;
        let id = if call.num_args() >= 3 {
            Some(call.string(3, b"")?)
        } else {
            None
        };
        Ok((kind, is_async, id))
    });
    let Ok((kind, is_async, id)) = parsed else {
        call.throw_error(c"socket type param is required");
        return call.set_bool(false);
    };
    if is_async {
        call.throw_error(c"The $async parameter is not supported");
        return call.set_bool(false);
    }
    if !check_type(kind, "Swoole\\Client") {
        return call.set_bool(false);
    }
    let props = Obj::this(call).props();
    props.long(c"type", kind);
    if let Some(id) = id {
        props.bytes(c"id", id);
    }
    call.set_bool(true);
}

/// `SW_PREVENT_USER_DESTRUCT`: false (returning null) when user code called it.
pub(crate) fn destructing(call: &Call) -> bool {
    if !call.destructor_called() {
        call.set_null();
        return false;
    }
    true
}

/// `__destruct()`: close a held connection through `Swoole\Client::close`.
fn destruct(call: &Call) {
    if !destructing(call) || !this(call).has_conn() {
        return;
    }
    if let Some(this) = call.this_value() {
        bailed(this.call_method(Some(&CLIENT), b"close", &[]));
    }
}

/// `set(array $settings): bool`.
fn set(call: &Call) {
    if call.arity(1, 1).is_err() {
        return call.set_bool(false);
    }
    let Some(settings) = call.value(1).filter(|settings| settings.array().is_some()) else {
        return call.set_bool(false);
    };
    merge_setting(call, &CLIENT, settings);
    call.set_bool(true);
}

/// `set()`'s `php_array_merge` of `settings` into `$this->setting` (made an
/// array first, under `scope`); nothing when `settings` is no array.
pub(crate) fn merge_setting(call: &Call, scope: &Class, settings: &Value) {
    if let Some(props) = call.props(Some(scope)) {
        props.merge(c"setting", settings);
    }
}

/// `connect(string $host, int $port = 0, float $timeout = 0.5, int $sock_flag = 0): bool`.
fn connect(call: &Call) {
    let parsed = call.arity(1, 4).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.long(2, 0)?,
            call.double(3, CONNECT_TIMEOUT)?,
            call.long(4, 0)?,
        ))
    });
    let Ok((host, port, timeout, flags)) = parsed else {
        return call.set_bool(false);
    };
    if host.is_empty() {
        warn(ErrorKind::Fatal, "The host is empty");
        return call.set_bool(false);
    }
    let object = Obj::this(call);
    if this(call).has_conn() {
        warn(
            ErrorKind::Fatal,
            "connection to the server has already been established",
        );
        return call.set_bool(false);
    }
    object.props().bool(c"reuse", false);
    object.props().long(c"reuseCount", 0);
    let Some(conn) = connection(object, host, port, Some(flags)) else {
        return call.set_bool(false);
    };
    this(call).set_conn(Some(conn.clone()));
    let reused = conn.reuse_count != 0;
    let options = settings(object);
    let options = options.as_ref().and_then(|value| value.array());
    let valid = if reused && conn.needs_callback {
        crate::settings::rebind_length(conn.cli(), options)
    } else if !reused && let Some(options) = options {
        set_last_error(0);
        crate::settings::apply(conn.cli(), options)
    } else {
        Some(true)
    };
    if valid != Some(true) || conn.released.get() {
        set_err_code(object, last_error());
        bailed(release(object, conn));
        return call.set_bool(false);
    }
    if reused {
        conn.set_flag(state::Flag::Active, true);
        object
            .props()
            .long(c"reuseCount", i64::from(conn.reuse_count));
        object.props().bool(c"reuse", true);
        return call.set_bool(true);
    }
    let host_text = native::c_text(host);
    let connect = |h| {
        state::connect(
            h,
            &host_text,
            port.c_cast::<c_int>(),
            timeout,
            flags.c_cast::<c_int>(),
        )
    };
    let Some(connected) = bailed(conn.cli().run(connect)) else {
        return call.set_bool(false);
    };
    if conn.released(object) {
        return call.set_bool(false);
    }
    if !connected {
        set_err_code(object, last_error());
        if conn.flag(state::Flag::AsyncConnect) {
            return call.set_bool(true);
        }
        let error = last_error();
        let host = host.split(|&b| b == 0).next().unwrap_or_default();
        let message = format!(
            "connect to server[{}:{}] failed. Error: {}[{error}]",
            String::from_utf8_lossy(host),
            port.c_cast::<i32>(),
            strerror(error),
        );
        warn(ErrorKind::Core, &message);
        bailed(release(object, conn));
        return call.set_bool(false);
    }
    call.set_bool(true);
}

/// `send(string $data, int $flag = 0): int|false`.
fn send(call: &Call) {
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?)));
    let Ok((data, flags)) = parsed else {
        return call.set_bool(false);
    };
    if data.is_empty() {
        warn(ErrorKind::Fatal, "data to send is empty");
        return call.set_bool(false);
    }
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    set_last_error(0);
    let before = conn.cli().net().map(|s| s.read(|r| r.traffic().sent));
    let Some(sent) = bailed(io(conn.cli(), |h| {
        state::send(h, data, flags.c_cast::<c_int>())
    })) else {
        return call.set_bool(false);
    };
    if sent != Some(data.len()) && before != conn.cli().net().map(|s| s.read(|r| r.traffic().sent))
    {
        conn.keep.set(false);
    }
    let Some(sent) = sent else {
        let error = errno();
        let message = format!("failed to send({}) {} bytes", conn.fd(), data.len());
        warn_sys(&message, error);
        set_err_code(Obj::this(call), last_error());
        return call.set_bool(false);
    };
    call.set_long(i64::try_from(sent).unwrap_or(i64::MAX));
}

/// `sendto(string $ip, int $port, string $data): bool`.
fn sendto(call: &Call) {
    let parsed = call
        .arity(3, 3)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?, call.string(3, b"")?)));
    let Ok((host, port, data)) = parsed else {
        return call.set_bool(false);
    };
    if data.is_empty() {
        warn(ErrorKind::Error, "data to send is empty");
        return call.set_bool(false);
    }
    let object = Obj::this(call);
    if !this(call).has_conn() {
        let Some(conn) = connection(object, host, port, None) else {
            return call.set_bool(false);
        };
        conn.set_flag(state::Flag::Active, true);
        this(call).set_conn(Some(conn));
    }
    let Some(conn) = conn(call) else {
        return call.set_bool(false);
    };
    let host = native::c_text(host);
    let Some(sent) = bailed(io(conn.cli(), |h| {
        state::sendto(h, &host, port.c_cast::<c_int>(), data)
    })) else {
        return call.set_bool(false);
    };
    if !sent {
        set_err_code(object, last_error());
    }
    call.set_bool(sent);
}

pub(crate) fn nonnegative_file_argument(name: &str, value: i64) -> bool {
    if value >= 0 {
        return true;
    }
    warn(
        ErrorKind::Error,
        &format!("parameter ${name}[{value}] must be greater than or equal to 0"),
    );
    false
}

pub(crate) fn sendfile_args<'a>(call: &'a Call) -> Option<(&'a [u8], i64, i64)> {
    call.arity(1, 3).ok()?;
    let file = call.string(1, b"").ok()?;
    let offset = call.long(2, 0).ok()?;
    let length = call.long(3, 0).ok()?;
    if file.is_empty() {
        warn(ErrorKind::Fatal, "file to send is empty");
        return None;
    }
    (nonnegative_file_argument("offset", offset) && nonnegative_file_argument("length", length))
        .then_some((file, offset, length))
}

/// `sendfile(string $filename, int $offset = 0, int $length = 0): bool`.
fn sendfile(call: &Call) {
    let Some((file, offset, length)) = sendfile_args(call) else {
        return call.set_bool(false);
    };
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    if !conn.is_stream() {
        warn(ErrorKind::Error, "dgram socket cannot use sendfile");
        return call.set_bool(false);
    }
    set_last_error(0);
    let file = native::c_text(file);
    let before = conn.cli().net().map(|s| s.read(|r| r.traffic().sent));
    let send = |h| state::sendfile(h, &file, offset, length.c_cast::<usize>());
    let Some(sent) = bailed(io(conn.cli(), send)) else {
        return call.set_bool(false);
    };
    if !sent {
        if before != conn.cli().net().map(|s| s.read(|r| r.traffic().sent)) {
            conn.keep.set(false);
        }
        set_last_error(errno());
        let error = last_error();
        let message = format!("sendfile() failed. Error: {} [{error}]", strerror(error));
        warn(ErrorKind::Fatal, &message);
        set_err_code(Obj::this(call), last_error());
        return call.set_bool(false);
    }
    call.set_bool(true);
}

/// Run an IO `op`: a sync client raises no callbacks, so only an async one
/// needs the `zend_try` frame.
fn io<'a, T: Default>(cli: Cli<'a>, op: impl FnOnce(Handle<'a>) -> T) -> Result<T, Bailout> {
    if cli.get().flag(state::Flag::Async) {
        cli.run(op)
    } else {
        Ok(op(cli.handle()))
    }
}

/// `cli->recv(buffer, length, flags)`: the count read, or -1 (`SW_ERR`).
fn receive(cli: Cli<'_>, buffer: &mut [u8], flags: i64) -> Result<i64, Bailout> {
    io(cli, |h| {
        state::recv(h, buffer, flags.c_cast::<c_int>())
            .map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX))
    })
}

/// [`receive`] of at most `length` bytes into `buffer`'s room, counting what it
/// wrote there.
fn receive_into(conn: &Conn, buffer: &mut ZBuf, length: usize, flags: i64) -> Result<i64, Bailout> {
    let before = conn.cli().net().map(|s| s.read(|r| r.traffic().received));
    let read = buffer.fill_within(length, |out| {
        io(conn.cli(), |h| {
            state::recv_spare(h, out, flags.c_cast::<c_int>())
                .map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX))
        })
    })?;
    if read < 0 && before != conn.cli().net().map(|s| s.read(|r| r.traffic().received)) {
        conn.keep.set(false);
    }
    Ok(read)
}

/// `recv()` failed (`error`): warn, errCode and false.
fn recv_failed(call: &Call, error: c_int) {
    warn_sys("recv() failed", error);
    set_err_code(Obj::this(call), last_error());
    call.set_bool(false);
}

/// `recv` under `open_eof_check`: one package up to and including the EOF,
/// keeping what follows for the next call.
fn recv_eof(call: &Call, conn: &Conn, frame: &mut Frame, framing: &Protocol) {
    let eof = &framing.package_eof;
    let eof = eof
        .get(..usize::from(framing.package_eof_len))
        .unwrap_or(eof);
    let max = framing.package_max_length as usize;
    if frame.size == 0 {
        frame.size = BUFFER_SIZE_BIG;
        frame.buffer.clear();
    }
    let mut find = !frame.buffer.is_empty();
    loop {
        if !find {
            let length = frame.buffer.len();
            let room = (frame.size - length.min(frame.size)).min(BUFFER_SIZE_BIG);
            frame.buffer.resize(length + room, 0);
            let target = frame.buffer.get_mut(length..).unwrap_or_default();
            let read = receive(conn.cli(), target, 0);
            let Some(read) = bailed(read) else {
                frame.buffer.truncate(length);
                return call.set_bool(false);
            };
            if read < 0 {
                let error = errno();
                if length > 0 {
                    conn.keep.set(false);
                }
                frame.buffer.clear();
                return recv_failed(call, error);
            } else if read == 0 {
                frame.buffer.clear();
                return call.set_empty_string();
            }
            frame
                .buffer
                .truncate(length + usize::try_from(read).unwrap_or(0));
            if frame.buffer.len() < eof.len() {
                continue;
            }
        }
        find = false;
        if let Some(at) = find_delimiter(&frame.buffer, eof) {
            let end = at + eof.len();
            let package = ZString::new(frame.buffer.get(..end).unwrap_or_default());
            if frame.buffer.len() > end {
                frame.buffer.drain(..end);
                frame.size = BUFFER_SIZE_BIG;
            } else {
                frame.buffer.clear();
                frame.size = 0;
            }
            return call.set_zstring(package);
        }
        if frame.buffer.len() == max {
            warn(ErrorKind::Error, "no package eof");
            frame.buffer.clear();
            return call.set_bool(false);
        } else if frame.buffer.len() == frame.size && frame.size < max {
            frame.size = (frame.size * 2).min(max);
        }
    }
}

/// `recv` under `open_length_check`: the header, then the rest of the package.
/// Returns the string and its length so far, or None when it has returned.
fn recv_length(
    call: &Call,
    conn: &Conn,
    frame: &mut Frame,
    framing: &Protocol,
) -> Option<(ZBuf, i64)> {
    if frame.size == 0 {
        frame.size = BUFFER_SIZE_STD;
    }
    let mut buffered_first = !frame.buffer.is_empty();
    let header =
        usize::from(framing.package_length_offset) + usize::from(framing.package_length_size);
    let length = loop {
        let have = frame.buffer.len();
        if !buffered_first {
            let want = header.saturating_sub(have);
            frame.buffer.resize(have + want, 0);
            let target = frame.buffer.get_mut(have..).unwrap_or_default();
            let read = receive(conn.cli(), target, 0);
            let Some(read) = bailed(read) else {
                call.set_bool(false);
                return None;
            };
            if read <= 0 {
                if have > 0 {
                    conn.keep.set(false);
                }
                frame.buffer.clear();
                if read < 0 {
                    recv_failed(call, errno());
                } else {
                    call.set_empty_string();
                }
                return None;
            }
            frame
                .buffer
                .truncate(have + usize::try_from(read).unwrap_or(0));
        }
        buffered_first = false;
        let Some(measured) = bailed(conn.cli().run(|h| {
            state::package_length(h, &frame.buffer).map_or(-1, usize::cast_signed) as i64
        })) else {
            call.set_bool(false);
            return None;
        };
        if conn.released(Obj::this(call)) {
            call.set_bool(false);
            return None;
        }
        if measured != 0 {
            break measured;
        }
        if frame.buffer.len() >= header {
            call.set_empty_string();
            return None;
        }
    };
    let buffered = frame.buffer.len();
    let have = i64::try_from(buffered).unwrap_or(i64::MAX);
    if length < 0 {
        call.set_empty_string();
        return None;
    } else if length > i64::from(framing.package_max_length) {
        native::package_too_big(length.c_cast::<c_int>());
        call.set_empty_string();
        return None;
    } else if length <= have {
        let end = usize::try_from(length).unwrap_or(0);
        call.set_zstring(ZString::new(frame.buffer.get(..end).unwrap_or_default()));
        frame.buffer.drain(..end);
        return None;
    }
    let total = usize::try_from(length).unwrap_or(0);
    let mut package = ZBuf::with_capacity(total);
    package.extend_from_slice(&frame.buffer);
    set_last_error(0);
    let rest = total.saturating_sub(buffered);
    let read = receive_into(conn, &mut package, rest, i64::from(libc::MSG_WAITALL));
    let Some(mut read) = bailed(read) else {
        call.set_bool(false);
        return None;
    };
    frame.buffer.clear();
    if read > 0 {
        read += have;
        if read != length {
            conn.keep.set(false);
            call.set_bool(false);
            return None;
        }
    } else {
        conn.keep.set(false);
    }
    Some((package, read))
}

/// `recv(int $size = 65535, int $flag = 0): string|false`.
fn recv(call: &Call) {
    let parsed = call
        .arity(0, 2)
        .and_then(|()| Ok((call.long(1, PHP_BUFFER_SIZE)?, call.long(2, 0)?)));
    let Ok((mut length, mut flags)) = parsed else {
        return call.set_bool(false);
    };
    if flags == 1 {
        flags = i64::from(libc::MSG_WAITALL);
    }
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    let (eof_check, length_check, framing) = {
        let record = conn.cli().get().record();
        (
            record.open_eof_check,
            record.open_length_check,
            record.protocol,
        )
    };
    let (package, read) = if eof_check {
        return conn
            .frame
            .with_taken(|frame| recv_eof(call, &conn, frame, &framing));
    } else if length_check {
        let Some(received) = conn
            .frame
            .with_taken(|frame| recv_length(call, &conn, frame, &framing))
        else {
            return;
        };
        received
    } else {
        if flags & i64::from(libc::MSG_WAITALL) == 0 && length > PHP_BUFFER_SIZE {
            length = PHP_BUFFER_SIZE;
        }
        // A negative size reads nothing.
        let size = usize::try_from(length).unwrap_or(0);
        let mut package = ZBuf::with_capacity(size);
        set_last_error(0);
        let Some(read) = bailed(receive_into(&conn, &mut package, size, flags)) else {
            return call.set_bool(false);
        };
        if read > 0
            && read < length
            && flags & i64::from(libc::MSG_WAITALL) != 0
            && conn.is_stream()
        {
            conn.keep.set(false);
            return call.set_bool(false);
        }
        (package, read)
    };
    if read <= 0 {
        let error = errno();
        if read < 0 {
            return recv_failed(call, error);
        }
        return call.set_empty_string();
    }
    call.set_zstring(package.into_zstring());
}

/// `isConnected(): bool`.
pub(crate) fn is_connected(call: &Call) {
    let Some(conn) = conn(call) else {
        return call.set_bool(false);
    };
    if !conn.has_socket() {
        return call.set_bool(false);
    }
    call.set_bool(conn.flag(state::Flag::Active));
}

/// `getsockname(): array|false`.
fn getsockname(call: &Call) {
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    let Some(socket) = conn.cli().net() else {
        return call.set_bool(false);
    };
    if !socket.edit(SocketFields::get_name) {
        let error = errno();
        warn_sys("getsockname() failed", error);
        set_err_code(Obj::this(call), error);
        return call.set_bool(false);
    }
    let (host, port) = native::net_address(socket);
    address_array(call, port, &host);
}

/// `['port' => $port, 'host' => $host]`.
fn address_array(call: &Call, port: c_int, host: &CStr) {
    let mut array = OwnedArray::default();
    array.insert_long(b"port", i64::from(port));
    array.insert_bytes(b"host", Some(host.to_bytes()));
    call.set_owned(array.into_owned());
}

/// `getpeername(): array|false`.
fn getpeername(call: &Call) {
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    let mut address = SocketAddress::default();
    if !conn.cli().handle().peer_name(&mut address) {
        let error = errno();
        warn_sys("getpeername() failed", error);
        set_err_code(Obj::this(call), error);
        return call.set_bool(false);
    }
    let (host, port) = native::address(&address);
    address_array(call, port, &host);
}

/// `getSocket()`: the client's socket as an ext/sockets `Socket`.
fn get_socket(call: &Call) {
    if let Some(zsocket) = this(call).zsocket() {
        // `RETURN_ZVAL(zsocket, 1, 0)`: a new reference for the return.
        return call.set_owned(zsocket);
    }
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    if conn.keep.get() {
        warn(
            ErrorKind::Fatal,
            "the 'getSocket' method can't be used on persistent connection",
        );
        return call.set_bool(false);
    }
    let Some(socket) = native::export_socket(conn.cli()) else {
        return call.set_bool(false);
    };
    // The object keeps a second reference, as upstream's dup does.
    call.set_owned(socket.copy());
    this(call).zsocket.set(socket);
}

/// `close(bool $force = false): bool`.
fn close(call: &Call) {
    let Ok(force) = call.arity(0, 1).and_then(|()| call.bool(1, false)) else {
        return call.set_bool(false);
    };
    let object = Obj::this(call);
    let Some(conn) = this(call).conn().filter(|conn| conn.has_socket()) else {
        warn(ErrorKind::Fatal, "client is not connected to the server");
        return call.set_bool(false);
    };
    if conn.flag(state::Flag::Closed) {
        warn(ErrorKind::Error, "client socket is closed");
        return call.set_bool(false);
    }
    // Only a live connection with no shutdown direction, which no method that
    // re-entered PHP holds (the object and this call hold two), returns to the pool.
    if force
        || Rc::strong_count(&conn) > 2
        || !conn.keep.get()
        || matches!(
            swoole_rs_phpswoole::globals().req_status.get(),
            swoole_rs_phpswoole::ReqStatus::RshutdownBegin
                | swoole_rs_phpswoole::ReqStatus::RshutdownEnd
        )
        || conn.has_ssl() != (conn.key.first() == Some(&1))
        || conn.flag(state::Flag::ShutdownRead)
        || conn.flag(state::Flag::ShutdownWrite)
        || !conn.flag(state::Flag::Active)
        || conn.flag(state::Flag::AsyncConnect)
        || conn.frame.with_taken(|frame| !frame.buffer.is_empty())
        || !IdleSocket::quiet(conn.fd())
        || !conn.alive()
    {
        let Some(closed) = bailed(conn.cli().run(state::close)) else {
            return call.set_bool(false);
        };
        bailed(release(object, conn));
        return call.set_bool(closed);
    }
    // Detach before dropping the old PHP callback. Its destructor may reconnect.
    this(call).set_conn(None);
    conn.released.set(true);
    let owner = conn.cli().get().replace_length_owner(None);
    let needs_callback = owner.is_some();
    if bailed(native::free_owner(owner)).is_none() {
        return call.set_bool(false);
    }
    if conn.shared {
        if let Some(net) = conn.cli().net() {
            let idle = IdleClient::park(&conn, net.edit(SocketFields::park_idle), needs_callback);
            shared_pool(|pool| pool.put(&conn.key, idle));
        }
        return call.set_bool(true);
    }
    let pushed = Rc::try_unwrap(conn).ok().and_then(|mut conn| {
        conn.needs_callback = needs_callback;
        let key = conn.key.clone();
        long_connections(|pool| {
            if pool.is_none() {
                *pool = Pool::create();
            }
            pool.as_mut().map(|pool| pool.push(&key, Box::new(conn)))
        })
    });
    if !matches!(pushed, Some(Ok(()))) {
        swoole_rs_corebase::fatal("the connection pool refused a connection");
    }
    call.set_bool(true);
}

/// `php_swoole_client_enable_ssl_encryption`: a TLS context, then the client's
/// `ssl_*` settings written into it before any handshake.
pub(crate) fn enable_ssl(call: &Call, conn: &Conn) -> bool {
    if !conn.socket_type().is_some_and(SocketType::is_tcp) {
        warn(ErrorKind::Fatal, "cannot use enableSSL");
        return false;
    }
    if conn.has_ssl() {
        warn(ErrorKind::Fatal, "SSL has been enabled");
        return false;
    }
    if conn.cli().handle().enable_ssl().is_none() {
        return false;
    }
    // A reference of this call's own to the new context.
    let owner = conn.cli().get().tls_context().cloned();
    if let (Some(owner), Some(zset)) = (owner, settings(Obj::this(call)))
        && let Some(zset) = zset.array()
    {
        crate::settings::apply_ssl(&owner, zset);
    }
    true
}

/// `enableSSL(?callable $onSslReady = null): bool`.
fn enable_ssl_method(call: &Call) {
    if call.arity(0, 1).is_err() {
        return call.set_bool(false);
    }
    if !call.zval(1).is_null() {
        call.throw(
            swoole_rs_phpswoole::exception(),
            c"sync client does not support `onSslReady` callback",
            i64::from(INVALID_PARAMS),
        );
        return call.set_bool(false);
    }
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    if !enable_ssl(call, &conn) {
        return call.set_bool(false);
    }
    let Some(ready) = bailed(conn.cli().run(state::ssl_handshake)) else {
        return call.set_bool(false);
    };
    if !ready {
        let object = Obj::this(call);
        set_err_code(object, last_error());
        bailed(release(object, conn));
    }
    call.set_bool(ready);
}

/// `getPeerCert(): string|false`.
fn get_peer_cert(call: &Call) {
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    if !conn.has_ssl() {
        warn(ErrorKind::Fatal, "SSL is not ready");
        return call.set_bool(false);
    }
    match conn.cli().net().and_then(native::peer_cert) {
        Some(cert) => call.set_zstring(cert),
        None => call.set_bool(false),
    }
}

/// `verifyPeerCert(bool $allow_self_signed = false): bool`.
fn verify_peer_cert(call: &Call) {
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    if !conn.has_ssl() {
        warn(ErrorKind::Fatal, "SSL is not ready");
        return call.set_bool(false);
    }
    let Ok(allow) = call.arity(0, 1).and_then(|()| call.bool(1, false)) else {
        return call.set_bool(false);
    };
    let verify = conn.cli().run(|h| state::ssl_verify(h, allow));
    call.set_bool(bailed(verify) == Some(true));
}

/// `shutdown(int $how): bool`.
fn shutdown(call: &Call) {
    let Some(conn) = connected(call) else {
        return call.set_bool(false);
    };
    let Ok(how) = call.arity(1, 1).and_then(|()| call.long(1, 0)) else {
        return call.set_bool(false);
    };
    let shutdown = conn
        .cli()
        .run(|h| state::shutdown(h, how.c_cast::<c_int>()));
    call.set_bool(bailed(shutdown) == Some(true));
}

swoole_rs_zend::handlers! {
    zim_swoole_client___construct => construct;
    zim_swoole_client___destruct => destruct;
    zim_swoole_client_set => set;
    zim_swoole_client_connect => connect;
    zim_swoole_client_recv => recv;
    zim_swoole_client_send => send;
    zim_swoole_client_sendfile => sendfile;
    zim_swoole_client_sendto => sendto;
    zim_swoole_client_enableSSL => enable_ssl_method;
    zim_swoole_client_getPeerCert => get_peer_cert;
    zim_swoole_client_verifyPeerCert => verify_peer_cert;
    zim_swoole_client_isConnected => is_connected;
    zim_swoole_client_getsockname => getsockname;
    zim_swoole_client_getpeername => getpeername;
    zim_swoole_client_close => close;
    zim_swoole_client_shutdown => shutdown;
    zim_swoole_client_getSocket => get_socket;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_type_drops_the_client_flags() {
        const SOCK_TCP: i64 = 1;
        const SOCK_UNIX_DGRAM: i64 = 6;
        assert_eq!(
            socket_type(SOCK_TCP | FLAG_KEEP | SOCK_SSL),
            Some(SocketType::SW_SOCK_TCP),
            "keep and ssl"
        );
        assert_eq!(
            socket_type(SOCK_UNIX_DGRAM | FLAG_SYNC | FLAG_ASYNC),
            Some(SocketType::SW_SOCK_UNIX_DGRAM),
            "sync and async"
        );
    }
}
