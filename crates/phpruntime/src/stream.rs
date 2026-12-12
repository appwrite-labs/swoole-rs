//! Swoole's coroutine socket streams (`HOOK_TCP` and friends): the
//! "socket/coroutine" operations, the transport API (connect, bind, listen,
//! accept, names, send/recv, shutdown), crypto and the SSL context options,
//! the factory's coroutine branch, `php_swoole_create_stream_from_socket`,
//! `stream_socket_pair`, and the standard streams PHP opens over a socket
//! (`HOOK_STDIO`). The operations tables stay C++
//! (`swoole_runtime_socket_ops`); the socket is reached through `socket`.
//!
//! An operation that can run PHP code (a warning's error handler, a progress
//! notifier, `openssl_x509_read`) traps a bailout and reports it through its
//! `bailout` flag; the C++ entry re-raises it once these frames are gone.
use crate::socket::{RecvOp, Report, SendOp, Socket, check_reactor, kind, report, x509_read};
use libc::{c_int, socklen_t};
use std::{
    cell::Cell,
    ffi::{CStr, CString},
    io::IoSlice,
    marker::PhantomData,
    mem::{self, MaybeUninit},
    ptr::{self, NonNull},
    rc::Rc,
};
use swoole_rs_corebase::reactor::{Caught, Events, TimeoutKind};
use swoole_rs_corebase::{
    CCast,
    lent::{Fill, ReadVec},
    net_types::{AddressStorage, SocketAddress},
    sys::{SendMessage, Text, errno},
};
use swoole_rs_zend::{
    ArrayMut, Call, E_WARNING, Message, Owned, OwnedArray, StreamContext, Value,
    bailout::Bailout,
    contain_with, message, string,
    sys::{
        PHP_STREAM_FLAG_AVOID_BLOCKING, PHP_STREAM_FLAG_SUPPRESS_ERRORS, php_netstream_data_t,
        php_stream, php_stream_xport_crypto_param, php_stream_xport_param, sockaddr, timeval,
        zend_long, zend_result, zend_string,
    },
    value::empty_string,
};

unsafe extern "C" {
    /// `EG(active)`: a read of this PHP thread's executor, which runs no PHP code.
    safe fn swr_zend_stream_vm_active() -> bool;
    /// `FG(default_socket_timeout)`: a read of this PHP thread's file globals,
    /// which runs no PHP code.
    safe fn swr_zend_stream_default_timeout() -> zend_long;
    /// `stream->has_buffered_data` (false before PHP 8.3): a read of the
    /// stream's own flag.
    safe fn swr_zend_stream_buffered(stream: &php_stream) -> bool;
    /// `PHP_STREAM_CONTEXT(stream)`: the context the stream's resource names,
    /// which it keeps while the stream lives; null (`None`) for none. A read
    /// of the stream's own fields.
    safe fn swr_zend_stream_context<'a>(stream: Stream<'a>) -> Option<StreamContext<'a>>;
    /// `php_stream_to_zval`: `value` holds the fresh stream's resource, taking
    /// over the one reference nothing else holds, in place of what it held,
    /// which is not released; the stream is marked exposed.
    safe fn swr_zend_stream_to_zval(stream: Fresh, value: &Owned);
    /// zend-sys frees PHP's record of a marked standard stream, which nothing
    /// borrows by then, and gives the stream its coroutine operations, with no
    /// abstract yet: each reads a null one as closed.
    safe fn swr_zend_stdio_adopt(stream: Stream<'_>);
    /// `fdopen(3)`: a `FILE` over `fd` opened with `mode`, or null.
    safe fn fdopen(fd: c_int, mode: Text<'_>) -> *mut libc::FILE;
    /// `client->ctx = server->ctx`, with a reference of its own when there is
    /// one. What `client` named before is not released.
    safe fn swr_zend_stream_share_context(client: &mut php_stream, server: &php_stream);
    /// `php_stream_notify_progress_increment` of the stream's context, which has
    /// none or a notifier, inside `zend_try`: the notifier runs PHP code. 1 if it
    /// bailed out.
    safe fn swr_zend_stream_progress(stream: Stream<'_>, bytes: usize) -> c_int;
    /// The context's option `name` for `wrapper` becomes a copy of `value`, with a
    /// reference of its own; the option it replaces is released, which may run
    /// a destructor that bails out.
    safe fn php_stream_context_set_option(
        context: StreamContext<'_>,
        wrapper: Text<'_>,
        name: Text<'_>,
        value: &Value,
    );
    /// `php_stream_close` of a stream no zval holds yet, inside `zend_try`: its
    /// close operation may run PHP code. 1 if it bailed out.
    safe fn swr_zend_try_stream_close(stream: Fresh) -> c_int;
    /// `php_stream_alloc` of `swoole_runtime_socket_ops`, mode "r+", with no
    /// abstract yet, inside `zend_try`: the new stream in `stream` (null if it
    /// failed), else 1 if it bailed out. No operation runs before the abstract
    /// is set, and each reads a null one as closed.
    safe fn swr_zend_try_socket_stream_alloc(
        persistent: Option<Text<'_>>,
        unix_stream: bool,
        stream: &mut Option<Fresh>,
    ) -> c_int;
    /// `php_network_populate_name_from_sockaddr` of the first `size` bytes of
    /// `peer`, which holds them, into the slots given, as
    /// [`php_network_get_sock_name`] writes them.
    safe fn php_network_populate_name_from_sockaddr(
        peer: &AddressStorage,
        size: socklen_t,
        textaddr: Option<&mut *mut zend_string>,
        addr: Option<&mut *mut sockaddr>,
        addrlen: &mut socklen_t,
    );
    /// `getsockname` of `sock`, then the name in each slot given: a new string
    /// in `textaddr` (left alone for a family it can't print), and in `addr` a
    /// new copy of the address with its length in `addrlen`, which is left alone
    /// without `addr`. A slot is written without reading what it held. It
    /// reports no error and runs no PHP code.
    safe fn php_network_get_sock_name(
        sock: c_int,
        textaddr: Option<&mut *mut zend_string>,
        addr: Option<&mut *mut sockaddr>,
        addrlen: &mut socklen_t,
    ) -> c_int;
    /// [`php_network_get_sock_name`] with `getpeername`.
    safe fn php_network_get_peer_name(
        sock: c_int,
        textaddr: Option<&mut *mut zend_string>,
        addr: Option<&mut *mut sockaddr>,
        addrlen: &mut socklen_t,
    ) -> c_int;
}

const SUCCESS: c_int = 0;
const FAILURE: c_int = -1;

/// The `PHP_STREAM_OPTION_*` that take no parameter.
mod option {
    pub(super) const BLOCKING: i32 = 1;
    pub(super) const CHECK_LIVENESS: i32 = 12;
}

/// `STREAM_XPORT_OP_*`.
mod xport {
    pub(super) use swoole_rs_zend::sys::{
        _php_stream_xport_param_STREAM_XPORT_OP_ACCEPT as ACCEPT,
        _php_stream_xport_param_STREAM_XPORT_OP_BIND as BIND,
        _php_stream_xport_param_STREAM_XPORT_OP_CONNECT as CONNECT,
        _php_stream_xport_param_STREAM_XPORT_OP_CONNECT_ASYNC as CONNECT_ASYNC,
        _php_stream_xport_param_STREAM_XPORT_OP_GET_NAME as GET_NAME,
        _php_stream_xport_param_STREAM_XPORT_OP_GET_PEER_NAME as GET_PEER_NAME,
        _php_stream_xport_param_STREAM_XPORT_OP_LISTEN as LISTEN,
        _php_stream_xport_param_STREAM_XPORT_OP_RECV as RECV,
        _php_stream_xport_param_STREAM_XPORT_OP_SEND as SEND,
        _php_stream_xport_param_STREAM_XPORT_OP_SHUTDOWN as SHUTDOWN,
    };
}

/// `STREAM_OOB`, `STREAM_PEEK`.
const STREAM_OOB: i32 = 1;
const STREAM_PEEK: i32 = 2;

/// `PHP_STREAM_AS_*`.
const AS_STDIO: c_int = 0;
const AS_FD: c_int = 1;
const AS_SOCKETD: c_int = 2;
const AS_FD_FOR_SELECT: c_int = 3;

/// `E_NOTICE`.
const E_NOTICE: i32 = swoole_rs_zend::sys::E_NOTICE.cast_signed();

/// A stream's `abstract`: PHP's own record of a socket stream first, so that
/// PHP's socket operations run over a standard stream this has taken over, then
/// the socket, shared with an operation in flight so a close while it waits only
/// drops this reference.
// `repr(C)`: PHP's `php_netstream_data_t` at offset 0.
#[repr(C)]
struct NetStream {
    /// The logical blocking mode, the timeout and `timed_out`; PHP's operations
    /// write them too, so each access copies the record.
    native: Cell<php_netstream_data_t>,
    socket: Rc<Socket>,
}

impl NetStream {
    /// `NetStream()`: blocking, with the default socket timeout.
    fn new(socket: Rc<Socket>) -> Self {
        let timeout = timeval {
            tv_sec: swr_zend_stream_default_timeout(),
            tv_usec: 0,
        };
        let native = php_netstream_data_t {
            socket: 0,
            is_blocked: true.into(),
            timeout,
            timeout_event: false.into(),
            ownsize: 0,
        };
        Self {
            native: Cell::new(native),
            socket,
        }
    }

    fn edit(&self, f: impl FnOnce(&mut php_netstream_data_t)) {
        let mut native = self.native.get();
        f(&mut native);
        self.native.set(native);
    }

    fn blocking(&self) -> bool {
        self.native.get().is_blocked != false.into()
    }

    /// `has_zero_timeout()`.
    fn zero_timeout(&self) -> bool {
        zero(&self.native.get().timeout)
    }

    fn wait_for_io(&self) -> bool {
        self.blocking() && (!self.zero_timeout() || self.socket.has_ssl())
    }
}

/// PHP reads a zero timeout as one immediate attempt.
const fn zero(time: &timeval) -> bool {
    time.tv_sec == 0 && time.tv_usec == 0
}

/// Report a trapped bailout through `flag`; `failed` stands in for the result.
fn reraise<T: Copy>(flag: &mut bool, result: Result<T, Bailout>, failed: T) -> T {
    let (value, status) = match result {
        Ok(value) => (value, Ok(())),
        Err(error) => (failed, Err(error)),
    };
    if swoole_rs_zend::bailout::relay_to_c(status) {
        *flag = true;
        failed
    } else {
        value
    }
}

/// The value, or `failed` after a bailout, which is raised last: the caller is
/// the native callback boundary and owns nothing by then.
pub(crate) fn raise<T: Copy>(result: Result<T, Bailout>, failed: T) -> T {
    let (value, status) = match result {
        Ok(value) => (value, Ok(())),
        Err(error) => (failed, Err(error)),
    };
    swoole_rs_zend::bailout::defer(status);
    value
}

/// A stream of zend-sys's `swoole_runtime_socket_ops`: one its C entries lend an
/// operation below for the call, or one [`alloc`] just made. Only those make one,
/// so its `abstract_` is null or its [`NetStream`], which it owns.
#[repr(transparent)]
#[derive(Clone, Copy)]
struct Stream<'a>(NonNull<php_stream>, PhantomData<&'a mut php_stream>);

impl<'a> Stream<'a> {
    fn as_ptr(self) -> *mut php_stream {
        self.0.as_ptr()
    }

    /// `f` of the stream's own fields, for an immediate access that runs no PHP.
    fn fields<T>(self, f: impl FnOnce(&mut php_stream) -> T) -> T {
        // SAFETY: a live php_stream (see `Stream`), and nothing else reaches it while
        // `f`, which runs no PHP, holds the reference.
        f(unsafe { &mut *self.as_ptr() })
    }

    /// The stream's `NetStream`, none once closed. The stream owns it until its
    /// close, which no borrow outlives: each is taken for one operation.
    fn net<'n>(self) -> Option<&'n NetStream> {
        let net = self.fields(|stream| stream.abstract_.cast::<NetStream>());
        // SAFETY: php_stream.abstract holds the live NetStream until close, or null.
        unsafe { net.as_ref() }
    }

    /// `PHP_STREAM_CONTEXT(stream)`: the stream's context, if it has one.
    fn context(self) -> Option<StreamContext<'a>> {
        swr_zend_stream_context(self)
    }
}

/// A stream [`alloc`] just made, whose resource's one reference no zval holds
/// yet: given to PHP once, by value.
#[repr(transparent)]
struct Fresh(Stream<'static>);

impl Fresh {
    fn stream(&self) -> Stream<'_> {
        self.0
    }

    /// The stream, for C code that takes its resource's reference.
    fn into_ptr(self) -> *mut php_stream {
        self.0.as_ptr()
    }
}

/// `php_stream_alloc(ops, abstract, persistent_id, "r+")` of `net` with these
/// operations; none (the socket freed) if it fails.
fn alloc(
    net: NetStream,
    persistent_id: Option<Text<'_>>,
    unix_stream: bool,
) -> Result<Option<Fresh>, Bailout> {
    let mut stream: Option<Fresh> = None;
    if swr_zend_try_socket_stream_alloc(persistent_id, unix_stream, &mut stream) != 0 {
        return Err(Bailout);
    }
    if let Some(fresh) = &stream {
        // The stream owns its NetStream from here until its close takes it back.
        let net = Box::into_raw(Box::new(net));
        fresh
            .stream()
            .fields(|stream| stream.abstract_ = net.cast());
    }
    Ok(stream)
}

/// `php_stream_notify_progress_increment` of `bytes`.
fn progress(stream: Stream<'_>, bytes: isize) -> Result<(), Bailout> {
    if swr_zend_stream_progress(stream, bytes.unsigned_abs()) != 0 {
        return Err(Bailout);
    }
    Ok(())
}

fn set_eof(stream: Stream<'_>) {
    stream.fields(|stream| stream.set_eof(1));
}

/// The seconds of a `timeval`, as Swoole's `set_timeout(timeval *)`.
fn seconds(time: &timeval) -> f64 {
    swoole_rs_hooks::timeval(time.tv_sec.c_cast::<f64>(), time.tv_usec.c_cast::<f64>())
}

/// The socket's timeout for a stream's: none for a zero one, which PHP's streams
/// read as an immediate attempt and Swoole's socket as its default.
fn socket_timeout(time: &timeval) -> f64 {
    if zero(time) { -1.0 } else { seconds(time) }
}

/// A copy of the stream's context option, if set.
fn context_option(stream: Stream<'_>, wrapper: &CStr, name: &CStr) -> Option<Owned> {
    // The context's live option is copied before any PHP runs.
    stream
        .context()?
        .options()?
        .find(wrapper.to_bytes())?
        .array()?
        .find(name.to_bytes())
        .map(Value::copy)
}

/// `zval_is_true` of a context option, false when unset.
fn option_true(stream: Stream<'_>, wrapper: &CStr, name: &CStr) -> bool {
    context_option(stream, wrapper, name).is_some_and(|value| value.truthy())
}

/// Bytes up to the first NUL, as C reads a string.
fn c_str(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or_default()
}

/// `parse_ip_address_ex`: host and port of `name`, else the error text when
/// `param` wants it.
fn parse_address(name: &[u8], param: &mut php_stream_xport_param) -> Option<(CString, i32)> {
    use swoole_rs_hooks::address::{AddressError, parse};
    if name.contains(&0) {
        set_error(param, b"The hostname must not contain null bytes");
        return None;
    }
    match parse(name) {
        Ok((host, port)) => Some((CString::new(host).ok()?, port)),
        Err(error) => {
            let what = match error {
                AddressError::Ipv6 => "IPv6 address",
                AddressError::Address => "address",
            };
            let name = String::from_utf8_lossy(name);
            set_error(
                param,
                format!("Failed to parse {what} \"{name}\"").as_bytes(),
            );
            None
        }
    }
}

/// A copy of `text` in the transport parameter's error text, when it wants one.
fn set_error(param: &mut php_stream_xport_param, text: &[u8]) {
    if param.want_errortext() != 0 {
        param.outputs.error_text = string::copy(text);
    }
}

/// `EG(active)`: whether the executor is running, so a coroutine can wait.
fn vm_active() -> bool {
    swr_zend_stream_vm_active()
}

swoole_rs_zend::exports! {
/// The stream's `write` (`socket_write`): bytes written, or -1.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_write(stream: Stream<'_>, data: IoSlice<'_>) -> isize {
    raise(write(stream, &data), -1)
}
}

fn write(stream: Stream<'_>, data: &[u8]) -> Result<isize, Bailout> {
    let Some(net) = stream.net() else {
        return Ok(-1);
    };
    let owner = ptr::from_ref(net).cast_mut().cast();
    let (socket, blocking) = (Rc::clone(&net.socket), net.blocking());
    let count = data.len();
    if !vm_active() {
        return Ok(socket
            .send(SendOp::Sync, data)
            .map_or(-1, usize::cast_signed));
    }
    let sent = if net.wait_for_io() {
        socket.send(SendOp::All, data)
    } else {
        write_once(&socket, data, blocking)
    };
    let mut written = sent.map_or(-1, usize::cast_signed);
    if stream.fields(|s| s.abstract_ != owner) {
        return Ok(written);
    }
    // PHP retries a positive short write. A canceled blocking send must stop that retry.
    if blocking
        && written > 0
        && written.unsigned_abs() < count
        && socket.error() == libc::ECANCELED
    {
        written = -1;
    }
    if written < 0 {
        let code = socket.error();
        if code != libc::ETIMEDOUT {
            if socket.catch_error(code) == Some(Caught::Wait) {
                written = 0;
            } else {
                if stream.fields(|s| s.flags & PHP_STREAM_FLAG_SUPPRESS_ERRORS == 0) {
                    let reason = socket.message().unwrap_or_default();
                    let reason = reason.to_string_lossy();
                    let message =
                        message!("Send of {count} bytes failed with errno={code} {reason}");
                    report(Report::Docref, E_NOTICE, message.as_cstr())?;
                }
                set_eof(stream);
            }
        }
    } else {
        progress(stream, written)?;
        if written == 0 {
            set_eof(stream);
        }
    }
    Ok(written)
}

/// A blocking stream with a zero timeout may retry only while its fd is writable.
fn write_once(socket: &Socket, data: &[u8], blocking: bool) -> Option<usize> {
    loop {
        if let Some(written) = socket.send(SendOp::Once, data) {
            socket.set_error(0);
            return Some(written);
        }
        let code = errno();
        if !blocking || socket.catch_error(code) != Some(Caught::Wait) {
            socket.set_error(code);
            return None;
        }
        let mut fd = [libc::pollfd {
            fd: socket.fd(),
            events: libc::POLLOUT,
            revents: 0,
        }];
        match swoole_rs_corebase::sys::poll(&mut fd, 0) {
            Ok(0) => socket.set_error(libc::ETIMEDOUT),
            Ok(_) => continue,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => socket.set_error(error.raw_os_error().unwrap_or(libc::EIO)),
        }
        return None;
    }
}

swoole_rs_zend::exports! {
/// The stream's `read` (`socket_read`): bytes read, or -1.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_read(stream: Stream<'_>, out: ReadVec<'_>) -> isize {
    let mut out = out;
    raise(read(stream, out.fill().slots()), -1)
}
}

fn read(stream: Stream<'_>, out: &mut [MaybeUninit<u8>]) -> Result<isize, Bailout> {
    let Some(net) = stream.net() else {
        return Ok(-1);
    };
    let owner = ptr::from_ref(net).cast_mut().cast();
    let socket = Rc::clone(&net.socket);
    if !vm_active() {
        return Ok(socket
            .recv(RecvOp::Sync, out)
            .map_or(-1, usize::cast_signed));
    }
    let mut read = if net.wait_for_io() && !stream.fields(|stream| swr_zend_stream_buffered(stream))
    {
        socket
            .recv(RecvOp::Recv, out)
            .map_or(-1, usize::cast_signed)
    } else {
        let read = socket
            .recv(RecvOp::Once, out)
            .map_or(-1, usize::cast_signed);
        socket.set_error(if read < 0 { errno() } else { 0 });
        read
    };
    if stream.fields(|s| s.abstract_ != owner) {
        return Ok(read);
    }
    if read > 0 {
        progress(stream, read)?;
    }
    if read < 0 && socket.error() != libc::ETIMEDOUT {
        if socket.catch_error(socket.error()) == Some(Caught::Wait) {
            read = 0;
        } else {
            set_eof(stream);
        }
    } else if read == 0 {
        set_eof(stream);
    }
    Ok(read)
}

swoole_rs_zend::exports! {
/// The stream's `close`: the socket closes now, or without `close_handle` lets
/// its descriptor go, and is freed once no operation holds it. PHP expects
/// SUCCESS or FAILURE.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_close(stream: Stream<'_>, close_handle: c_int) -> zend_result {
    // Detach first, so reentrant PHP cannot reach this stream owner again.
    let net: *mut NetStream = stream
        .fields(|stream| mem::replace(&mut stream.abstract_, ptr::null_mut()))
        .cast();
    let closed = !net.is_null() && {
        // SAFETY: the php_stream's NetStream (see `Stream`), detached above, so
        // this takes its unique owner back.
        let net = unsafe { Box::from_raw(net) };
        // PHP keeps the CLI's standard descriptors open through resource shutdown.
        let result = net.socket.close(close_handle != 0);
        drop(net);
        result.map_err(Bailout::defer).unwrap_or(false)
    };
    // This is a native callback boundary: the Box/Rc owners have already dropped.
    status(closed)
}
}

/// How a standard stream's read or write runs.
enum Standard<'n> {
    /// PHP's own operation: the hook is off, no coroutine runs, or the timeout is zero.
    Native,
    /// The stream could not become a coroutine stream.
    Failed,
    Coroutine(&'n NetStream),
}

/// `socket_stdio_use_coroutine` and `socket_stdio_get_socket` for `event`: a stream
/// still `marked` with PHP's record becomes a coroutine stream on its first
/// coroutine I/O, and no two coroutines share an event.
fn standard<'n>(
    stream: Stream<'_>,
    marked: Option<&php_netstream_data_t>,
    event: Events,
) -> Standard<'n> {
    // A marked stream's abstract is PHP's record, not a `NetStream`.
    let net = if marked.is_some() { None } else { stream.net() };
    let Some(record) = marked.copied().or_else(|| Some(net?.native.get())) else {
        return Standard::Native;
    };
    if !crate::hooked(crate::flags::STDIO) || !crate::in_coroutine() || zero(&record.timeout) {
        if let Some(net) = net {
            net.socket.co().check_bound(event);
        }
        return Standard::Native;
    }
    let Some(net) = net.or_else(|| convert(stream, record)) else {
        return Standard::Failed;
    };
    net.socket.co().check_bound(event);
    Standard::Coroutine(net)
}

/// A marked stream becomes a coroutine stream over the same descriptor, which is
/// non-blocking from here on, as the reactor needs: the logical mode stays in `record`.
fn convert<'n>(stream: Stream<'_>, record: php_netstream_data_t) -> Option<&'n NetStream> {
    let socket = Socket::wrap(record.socket)?;
    socket.set_timeout(seconds(&record.timeout), TimeoutKind::RDWR);
    swr_zend_stdio_adopt(stream);
    // The stream owns its NetStream from here until its close takes it back.
    let net = Box::into_raw(Box::new(NetStream {
        native: Cell::new(record),
        socket: Rc::new(socket),
    }));
    stream.fields(|stream| stream.abstract_ = net.cast());
    stream.net()
}

swoole_rs_zend::exports! {
/// A standard stream's `read` (`socket_stdio_read`), its result in `done`; false
/// for PHP's own read to run.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_stdio_read(
    stream: Stream<'_>,
    marked: Option<&php_netstream_data_t>,
    out: ReadVec<'_>,
    done: &mut isize,
) -> bool {
    let mut out = out;
    *done = match standard(stream, marked, Events::READ) {
        Standard::Native => return false,
        Standard::Failed => -1,
        Standard::Coroutine(net) => {
            let socket = Rc::clone(&net.socket);
            net.edit(|native| native.timeout_event = false.into());
            let count = raise(read(stream, out.fill().slots()), -1);
            // A close while it waited took the record.
            if let Some(net) = stream.net() {
                let timed_out = count < 0 && socket.error() == libc::ETIMEDOUT;
                net.edit(|native| native.timeout_event = timed_out.into());
            }
            count
        }
    };
    true
}
}

swoole_rs_zend::exports! {
/// A standard stream's `write` (`socket_stdio_write`), as its read.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_stdio_write(
    stream: Stream<'_>,
    marked: Option<&php_netstream_data_t>,
    data: IoSlice<'_>,
    done: &mut isize,
) -> bool {
    *done = match standard(stream, marked, Events::WRITE) {
        Standard::Native => return false,
        Standard::Failed => -1,
        Standard::Coroutine(net) => {
            let socket = Rc::clone(&net.socket);
            net.edit(|native| native.timeout_event = false.into());
            let count = raise(write(stream, &data), -1);
            if let Some(net) = stream.net() {
                let timed_out = net.blocking() && socket.error() == libc::ETIMEDOUT;
                net.edit(|native| native.timeout_event = timed_out.into());
            }
            count
        }
    };
    true
}
}

/// A coroutine standard stream's `set_option` (`socket_stdio_set_option`): the
/// logical blocking mode, which leaves the descriptor non-blocking (true), and the
/// socket's timeout; PHP's own operation, over the record, does the rest (false).
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_stdio_option(
    stream: Stream<'_>,
    option: c_int,
    value: c_int,
    time: Option<&timeval>,
) -> bool {
    let Some(net) = stream.net() else {
        return false;
    };
    if option == option::BLOCKING {
        net.edit(|native| native.is_blocked = (value != 0).into());
        return true;
    }
    if let Some(time) = time {
        net.edit(|native| native.timeout = *time);
        net.socket
            .set_timeout(socket_timeout(time), TimeoutKind::RDWR);
    }
    false
}

/// Whether `HOOK_STDIO` is on, for zend-sys's "php" wrapper opener.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_stdio_hooked() -> bool {
    crate::hooked(crate::flags::STDIO)
}

/// Coroutine sockets have no write buffer to flush.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_flush(_stream: Stream<'_>) -> zend_result {
    SUCCESS
}

/// The stream's `cast`, whose slot C gives by `castas`: for `PHP_STREAM_AS_STDIO`
/// in `file` a `FILE *` over the fd, else in `fd` the fd; none when the caller
/// only asks whether it can. Whether it could.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_cast(
    stream: Stream<'_>,
    castas: c_int,
    file: Option<&mut *mut libc::FILE>,
    fd: Option<&mut c_int>,
) -> bool {
    let Some(net) = stream.net() else {
        return false;
    };
    let socket = net.socket.fd();
    match castas {
        AS_STDIO => {
            let Some(file) = file else {
                return true;
            };
            let mode = stream.fields(|stream| stream.mode.map(|c| c.to_ne_bytes()[0]));
            let Ok(mode) = CStr::from_bytes_until_nul(&mode) else {
                return false;
            };
            *file = fdopen(socket, mode.into());
            !file.is_null()
        }
        AS_FD_FOR_SELECT | AS_FD | AS_SOCKETD => {
            if let Some(fd) = fd {
                *fd = socket;
            }
            true
        }
        _ => false,
    }
}

/// PHP passes a `php_stream_statbuf` whose first field is its native stat output.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_stat(
    stream: Stream<'_>,
    out: &mut MaybeUninit<libc::stat>,
) -> zend_result {
    let Some(stat) = stream
        .net()
        .and_then(|net| swoole_rs_corebase::sys::fstat(net.socket.fd()))
    else {
        return FAILURE;
    };
    out.write(stat);
    SUCCESS
}

/// `PHP_STREAM_OPTION_XPORT_API`'s parameter with the inputs it points to, as
/// zend-sys's `set_option` lends them. Each transport operation zeroes the
/// parameter before it sets the inputs it uses.
struct Xport<'a> {
    param: &'a mut php_stream_xport_param,
    /// `inputs.timeout`, if set.
    timeout: Option<&'a timeval>,
    /// `inputs.name`'s `namelen` bytes, if set.
    name: Option<&'a [u8]>,
    /// `inputs.buf`'s `buflen` bytes, for `STREAM_XPORT_OP_SEND`.
    send: Option<&'a [u8]>,
    /// `inputs.buf`'s `buflen` bytes, for `STREAM_XPORT_OP_RECV`.
    recv: Option<&'a mut ReadVec<'a>>,
    /// `inputs.addr`'s `addrlen` bytes, if set.
    to: Option<&'a [u8]>,
}

swoole_rs_zend::exports! {
/// The stream's `set_option` of `PHP_STREAM_OPTION_XPORT_API`, its parameter's
/// pointers lent typed. Whether it is `PHP_STREAM_OPTION_RETURN_OK`.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_xport<'a>(
    stream: Stream<'_>,
    param: &'a mut php_stream_xport_param,
    timeout: Option<&'a timeval>,
    name: Option<&'a IoSlice<'a>>,
    send: Option<&'a IoSlice<'a>>,
    recv: Option<&'a mut ReadVec<'a>>,
    to: Option<&'a IoSlice<'a>>,
) -> bool {
    let xport = Xport {
        param,
        timeout,
        name: name.map(|name| &**name),
        send: send.map(|send| &**send),
        recv,
        to: to.map(|to| &**to),
    };
    let result = stream.net().map_or(Ok(false), |net| {
        let socket = Rc::clone(&net.socket);
        xport_api(stream, &socket, xport).map(|()| true)
    });
    raise(result, false)
}
}

swoole_rs_zend::exports! {
/// The stream's `set_option` of any other option, with its parameter for
/// `PHP_STREAM_OPTION_META_DATA_API` (`data`), `_READ_TIMEOUT` (`timeout`) and
/// `_CRYPTO_API` (`crypto`). Whether it is `PHP_STREAM_OPTION_RETURN_OK`.
#[unsafe(no_mangle)]
extern "C" fn swr_v1_phpruntime_socket_option(
    stream: Stream<'_>,
    option: c_int,
    value: c_int,
    data: Option<&mut ArrayMut>,
    timeout: Option<&timeval>,
    crypto: Option<&mut php_stream_xport_crypto_param>,
) -> bool {
    let Some(net) = stream.net() else {
        return false;
    };
    if option == option::BLOCKING {
        net.edit(|native| native.is_blocked = (value != 0).into());
        return true;
    }
    let socket = Rc::clone(&net.socket);
    if option == option::CHECK_LIVENESS {
        return socket.check_liveness();
    }
    if let Some(data) = data {
        meta_data(stream, &socket, net.blocking(), data);
    }
    if let Some(time) = timeout {
        net.edit(|native| native.timeout = *time);
        socket.set_error(0);
        socket.set_timeout(socket_timeout(time), TimeoutKind::RDWR);
    }
    let Some(param) = crypto else {
        return true;
    };
    let returncode = match param.op {
        0 => Ok(0),
        1 => {
            let activate = param.inputs.activate != 0;
            enable_crypto(stream, &socket, activate).map(|enabled| if enabled { 1 } else { -1 })
        }
        _ => return true,
    };
    let Some(returncode) = raise(returncode.map(Some), None) else {
        return false;
    };
    param.outputs.returncode = returncode;
    true
}
}

/// `PHP_STREAM_OPTION_META_DATA_API`: the TLS session, `timed_out`, `eof`
/// and `blocked`.
fn meta_data(stream: Stream<'_>, socket: &Socket, blocking: bool, data: &mut ArrayMut) {
    if let Some(session) = socket.ssl_session() {
        let protocol: &[u8] = match session.version {
            0x304 => b"TLSv1.3",
            0x303 => b"TLSv1.2",
            0x302 => b"TLSv1.1",
            0x301 => b"TLSv1",
            0x300 => b"SSLv3",
            _ => b"UNKNOWN",
        };
        let mut crypto = OwnedArray::default();
        crypto.insert_bytes(b"protocol", Some(protocol));
        crypto.insert_bytes(b"cipher_name", Some(session.cipher_name.to_bytes()));
        crypto.insert_long(b"cipher_bits", session.cipher_bits.into());
        crypto.insert_bytes(b"cipher_version", Some(session.cipher_version.to_bytes()));
        data.insert(b"crypto", crypto.into_owned());
    }
    data.insert_bool(b"timed_out", socket.error() == libc::ETIMEDOUT);
    data.insert_bool(b"eof", stream.fields(|stream| stream.eof()) != 0);
    data.insert_bool(b"blocked", blocking);
}

/// `PHP_STREAM_OPTION_XPORT_API`.
fn xport_api(stream: Stream<'_>, socket: &Socket, xport: Xport<'_>) -> Result<(), Bailout> {
    let Xport {
        param: p,
        timeout,
        name,
        send,
        recv,
        to,
    } = xport;
    match p.op {
        xport::LISTEN => {
            p.outputs.returncode = status(socket.listen(p.inputs.backlog));
        }
        xport::CONNECT | xport::CONNECT_ASYNC => {
            let connected = connect(stream, socket, p, timeout, name)
                && (!socket.ssl_enabled() || enable_crypto(stream, socket, true)?);
            p.outputs.returncode = status(connected);
        }
        xport::BIND => {
            if socket.domain() != libc::AF_UNIX {
                if stream.context().is_none() {
                    return Ok(());
                }
                socket.set_option(libc::SOL_SOCKET, libc::SO_REUSEADDR, 1, false);
                if option_true(stream, c"socket", c"ipv6_v6only") {
                    socket.set_option(libc::IPPROTO_IPV6, libc::IPV6_V6ONLY, 1, false);
                }
                if option_true(stream, c"socket", c"so_reuseport") {
                    socket.set_option(libc::SOL_SOCKET, libc::SO_REUSEPORT, 1, false);
                }
                if option_true(stream, c"socket", c"so_broadcast") {
                    socket.set_option(libc::SOL_SOCKET, libc::SO_BROADCAST, 1, true);
                }
            }
            p.outputs.returncode = status(bind(socket, p, name));
        }
        xport::ACCEPT => {
            p.outputs.returncode = status(accept(stream, socket, p, timeout)?);
        }
        xport::GET_NAME => {
            let mut unwanted = 0;
            let (textaddr, addr, addrlen) = name_slots(p, &mut unwanted);
            let code = php_network_get_sock_name(socket.fd(), textaddr, addr, addrlen);
            p.outputs.returncode = code;
        }
        xport::GET_PEER_NAME => {
            p.outputs.returncode = peer_name(socket.fd(), p);
        }
        xport::SEND => {
            if p.inputs.flags & STREAM_OOB == STREAM_OOB {
                return oob(p);
            }
            let data = send.unwrap_or_default();
            let sent = if stream.net().is_some_and(NetStream::wait_for_io) {
                match to {
                    None => socket.send(SendOp::Send, data),
                    Some(to) => {
                        let vectors = [IoSlice::new(data)];
                        socket.co().sendmsg(&SendMessage::new(&vectors).to(to), 0)
                    }
                }
            } else {
                let result = match to {
                    None => socket.send(SendOp::Once, data),
                    Some(to) => SocketAddress::from_bytes(to).sendto(socket.fd(), data, 0),
                };
                socket.set_error(if result.is_none() { errno() } else { 0 });
                result
            };
            let sent = sent.map_or(-1, usize::cast_signed);
            p.outputs.returncode = sent.c_cast::<c_int>();
            if p.outputs.returncode == -1 {
                // `php_socket_strerror`: `strerror` of the code.
                let mut message = Message::new();
                message.push(swoole_rs_corebase::sys::strerror(errno()).as_bytes());
                message.push(b"\n");
                report(Report::Docref, E_WARNING, message.as_cstr())?;
            }
        }
        xport::RECV => {
            if p.inputs.flags & STREAM_OOB == STREAM_OOB {
                return oob(p);
            }
            let mut room = recv.map(ReadVec::fill);
            let buffer = room.as_mut().map_or(&mut [][..], Fill::slots);
            let wait = socket.has_ssl() || stream.net().is_some_and(NetStream::wait_for_io);
            let received = recvfrom(socket, p, buffer, wait);
            p.outputs.returncode = received.map_or(-1, usize::cast_signed).c_cast::<c_int>();
        }
        xport::SHUTDOWN => {
            let how = [libc::SHUT_RD, libc::SHUT_WR, libc::SHUT_RDWR];
            let how = how
                .get(p.how() as usize)
                .copied()
                .unwrap_or(libc::SHUT_RDWR);
            p.outputs.returncode = status(socket.shutdown(how));
        }
        _ => {}
    }
    Ok(())
}

/// `STREAM_OOB`: unsupported.
fn oob(param: &mut php_stream_xport_param) -> Result<(), Bailout> {
    report(
        Report::Swoole,
        E_WARNING,
        c"STREAM_OOB flags is not supports",
    )?;
    param.outputs.returncode = -1;
    Ok(())
}

/// `socket_connect`: whether it connected; false with the error.
fn connect(
    stream: Stream<'_>,
    socket: &Socket,
    param: &mut php_stream_xport_param,
    time: Option<&timeval>,
    name: Option<&[u8]>,
) -> bool {
    if socket.fd() < 0 {
        return false;
    }
    let inet = socket.is_inet();
    let parsed = target(inet, name, param);
    if inet && socket.socket_type() == libc::SOCK_STREAM {
        socket.set_nodelay(1);
    }
    let Some((host, port)) = parsed else {
        return false;
    };
    if let Some(bindto) = context_option(stream, c"socket", c"bindto") {
        let Some(name) = bindto.bytes() else {
            set_error(param, b"local_addr context option is not a string.");
            return false;
        };
        let Some((local, local_port)) = parse_address(name, param) else {
            return false;
        };
        let local = match local.as_bytes() {
            b"0" | b"" => c"0.0.0.0",
            _ => local.as_c_str(),
        };
        if !socket.bind(local, local_port) {
            return false;
        }
    }
    if let Some(time) = time {
        socket.set_timeout(seconds(time), TimeoutKind::CONNECT);
    }
    if !socket.connect(&host, port) {
        param.outputs.error_code = socket.error();
        if let Some(message) = socket.message() {
            param.outputs.error_text = string::copy(message.to_bytes());
        }
        return false;
    }
    true
}

/// The transport parameter's name: on an `inet` socket the host and port it
/// parses to (else none, with the error text), on another the path up to its NUL.
fn target(
    inet: bool,
    name: Option<&[u8]>,
    param: &mut php_stream_xport_param,
) -> Option<(CString, i32)> {
    if inet {
        parse_address(name.unwrap_or_default(), param)
    } else {
        name.map(|name| (CString::new(c_str(name)).unwrap_or_default(), 0))
    }
}

/// `socket_bind`: whether it bound.
fn bind(socket: &Socket, param: &mut php_stream_xport_param, name: Option<&[u8]>) -> bool {
    let Some((host, port)) = target(socket.is_inet(), name, param) else {
        socket.set_error(libc::EINVAL);
        return false;
    };
    socket.bind(&host, port)
}

/// `SUCCESS` or `FAILURE`.
fn status(done: bool) -> c_int {
    if done { SUCCESS } else { FAILURE }
}

/// `socket_accept`: `SUCCESS` with the client stream, or `FAILURE`.
fn accept(
    stream: Stream<'_>,
    socket: &Socket,
    param: &mut php_stream_xport_param,
    time: Option<&timeval>,
) -> Result<bool, Bailout> {
    param.outputs.client = ptr::null_mut();
    let nodelay = option_true(stream, c"socket", c"tcp_nodelay");
    let Some(listener) = stream.net() else {
        return Ok(false);
    };
    let stream_timeout = listener.native.get().timeout;
    let closed =
        || socket.co().is_closed() || socket.co().net(|r| r.close_deferred()).unwrap_or(true);
    let mut client = socket.accept(time.map_or(0.0, seconds));
    if closed() {
        socket.set_error_code(libc::ECANCELED);
        client = None;
    }
    if let Some(connection) = &client
        && connection.ssl_enabled()
        && !connection.ssl_handshake()
    {
        socket.set_error_code(connection.error());
        client = None;
    }
    if client.is_some() && closed() {
        socket.set_error_code(libc::ECANCELED);
        client = None;
    }
    let Some(client) = client else {
        let code = socket.error();
        param.outputs.error_code = code;
        if param.want_errortext() != 0 {
            // `php_socket_error_str`: `strerror` of the code.
            param.outputs.error_text =
                string::copy(swoole_rs_corebase::sys::strerror(code).as_bytes());
        }
        return Ok(false);
    };
    if param.want_textaddr() != 0 || param.want_addr() != 0 {
        peer_name(client.fd(), param);
    }
    if nodelay {
        client.set_nodelay(1);
    }
    let net = NetStream::new(Rc::new(client));
    net.edit(|native| native.timeout = stream_timeout);
    let Some(connection) = alloc(net, None, false)? else {
        return Ok(false);
    };
    connection.stream().fields(|client| {
        stream.fields(|server| swr_zend_stream_share_context(client, server));
    });
    param.outputs.client = connection.into_ptr();
    Ok(true)
}

fn peer_name(fd: c_int, param: &mut php_stream_xport_param) -> c_int {
    let mut unwanted = 0;
    let (textaddr, addr, addrlen) = name_slots(param, &mut unwanted);
    php_network_get_peer_name(fd, textaddr, addr, addrlen)
}

/// The output slots of the names the transport parameter wants: `textaddr` and
/// `addr`, each none when it wants none, and `addrlen`, which is `unwanted` when
/// it wants no `addr`.
fn name_slots<'a>(
    param: &'a mut php_stream_xport_param,
    unwanted: &'a mut socklen_t,
) -> (
    Option<&'a mut *mut zend_string>,
    Option<&'a mut *mut sockaddr>,
    &'a mut socklen_t,
) {
    let (want_textaddr, want_addr) = (param.want_textaddr() != 0, param.want_addr() != 0);
    let outputs = &mut param.outputs;
    let textaddr = want_textaddr.then_some(&mut outputs.textaddr);
    if want_addr {
        (textaddr, Some(&mut outputs.addr), &mut outputs.addrlen)
    } else {
        (textaddr, None, unwanted)
    }
}

/// `php_network_populate_name_from_sockaddr` of the first `size` bytes of `peer`
/// (at most all of it) into the names the transport parameter wants.
fn populate_name(param: &mut php_stream_xport_param, peer: &AddressStorage, size: socklen_t) {
    let mut unwanted = 0;
    let (textaddr, addr, addrlen) = name_slots(param, &mut unwanted);
    let size = size.min(SocketAddress::CAPACITY);
    php_network_populate_name_from_sockaddr(peer, size, textaddr, addr, addrlen);
}

/// `socket_recvfrom` into `buffer`, the receive buffer Zend lends with `param`.
fn recvfrom(
    socket: &Socket,
    param: &mut php_stream_xport_param,
    buffer: &mut [MaybeUninit<u8>],
    wait: bool,
) -> Option<usize> {
    let (want_textaddr, want_addr) = (param.want_textaddr() != 0, param.want_addr() != 0);
    let want_peer = want_textaddr || want_addr;
    let peek = param.inputs.flags & STREAM_PEEK != 0;
    let mut peer = SocketAddress::default();
    let received = if wait {
        if peek || !want_peer {
            return socket.recv(if peek { RecvOp::Peek } else { RecvOp::Recv }, buffer);
        }
        socket.recvfrom(buffer, &mut peer)
    } else {
        let flags = libc::MSG_DONTWAIT | if peek { libc::MSG_PEEK } else { 0 };
        let result = Fill::new(buffer).recvfrom(socket.fd(), flags, &mut peer);
        socket.set_error(if result.is_none() { errno() } else { 0 });
        result
    }?;
    if !want_peer {
        return Some(received);
    }
    if peer.len != 0 {
        populate_name(param, &peer.addr, peer.len);
    } else {
        if want_textaddr {
            // The empty string is interned.
            param.outputs.textaddr = empty_string();
        }
        if want_addr {
            param.outputs.addr = ptr::null_mut();
            param.outputs.addrlen = 0;
        }
    }
    Some(received)
}

/// `socket_enable_crypto`: whether it succeeded (upstream's 1, else -1).
fn enable_crypto(stream: Stream<'_>, socket: &Socket, activate: bool) -> Result<bool, Bailout> {
    let context = stream.context();
    if activate && !socket.ssl_available() {
        socket.enable_ssl();
        if !ssl_set_options(socket, context, true)? || !socket.ssl_handshake() {
            return Ok(false);
        }
    } else if !activate && socket.ssl_available() && socket.has_ssl() {
        socket.ssl_close();
        return Ok(false);
    }
    if activate
        && socket.ssl_available()
        && let Some(expected) = context_option(stream, c"ssl", c"peer_fingerprint")
        && !fingerprint_matches(socket, &expected)
    {
        socket.set_error(swoole_rs_error::ErrorCode::SW_ERROR_SSL_VERIFY_FAILED as c_int);
        report(Report::Docref, E_WARNING, c"peer_fingerprint match failure")?;
        return Ok(false);
    }
    Ok(!(context.is_some()
        && socket.ssl_available()
        && option_true(stream, c"ssl", c"capture_peer_cert")
        && !capture_peer_certs(stream, socket)?))
}

fn fingerprint_matches(socket: &Socket, expected: &Value) -> bool {
    let Some(cert) = socket
        .co()
        .with_network(swoole_rs_corebase::tls::upstream::ssl_get_peer_certificate)
        .flatten()
    else {
        return false;
    };
    if let Some(hex) = expected.bytes() {
        let algorithm = match hex.len() {
            32 => c"md5",
            40 => c"sha1",
            _ => return false,
        };
        return cert.matches_fingerprint(algorithm, hex);
    }
    expected.array().is_some_and(|list| {
        list.count() > 0
            && list.entries().all(|(key, value)| {
                let (Some(key), Some(hex)) = (key, value.bytes()) else {
                    return false;
                };
                CString::new(key).is_ok_and(|algorithm| cert.matches_fingerprint(&algorithm, hex))
            })
    })
}

/// `php_openssl_capture_peer_certs`: the `peer_certificate` (and with
/// `capture_peer_cert_chain` the `peer_certificate_chain`) context options;
/// false without a peer certificate.
fn capture_peer_certs(stream: Stream<'_>, socket: &Socket) -> Result<bool, Bailout> {
    let cert = socket.peer_cert();
    if cert.is_empty() {
        return Ok(false);
    }
    let certificate = x509_read(&cert)?;
    set_context_option(stream, c"peer_certificate", &certificate)?;
    if option_true(stream, c"ssl", c"capture_peer_cert_chain") {
        let chain = socket.peer_chain();
        let list = if chain.is_empty() {
            Owned::null()
        } else {
            let mut list = OwnedArray::default();
            for cert in chain {
                list.push(x509_read(&cert)?);
            }
            list.into_owned()
        };
        set_context_option(stream, c"peer_certificate_chain", &list)?;
    }
    Ok(true)
}

/// Set the `ssl` option `name` of the stream's context, if it has one, to `value`.
fn set_context_option(stream: Stream<'_>, name: &CStr, value: &Value) -> Result<(), Bailout> {
    let Some(context) = stream.context() else {
        return Ok(());
    };
    contain_with(|| php_stream_context_set_option(context, c"ssl".into(), name.into(), value))
}

/// The `ssl` context options and the names Swoole's socket takes them under.
const SSL_ALIASES: [(&str, &str); 10] = [
    ("peer_name", "ssl_host_name"),
    ("verify_peer", "ssl_verify_peer"),
    ("allow_self_signed", "ssl_allow_self_signed"),
    ("cafile", "ssl_cafile"),
    ("capath", "ssl_capath"),
    ("local_cert", "ssl_cert_file"),
    ("local_pk", "ssl_key_file"),
    ("passphrase", "ssl_passphrase"),
    ("verify_depth", "ssl_verify_depth"),
    ("disable_compression", "ssl_disable_compression"),
];

/// `socket_ssl_set_options`: an encrypted socket takes the context's `ssl`
/// options; false if Swoole refuses them.
fn ssl_set_options(
    socket: &Socket,
    context: Option<StreamContext<'_>>,
    is_client: bool,
) -> Result<bool, Bailout> {
    // `php_swoole_array_get_value_ex`: present and not null.
    let ssl = context
        .and_then(StreamContext::options)
        .and_then(|options| options.get(b"ssl")?.array());
    if !socket.ssl_enabled() || (ssl.is_none() && !is_client) {
        return Ok(true);
    }
    let mut aliases = OwnedArray::default();
    if is_client {
        aliases.insert(b"ssl_verify_peer", Owned::bool(true));
    }
    for (name, alias) in SSL_ALIASES {
        if let Some(value) = ssl
            .and_then(|options| options.get(name.as_bytes()))
            .filter(|value| !value.is_null())
        {
            aliases.insert(alias.as_bytes(), value.copy());
        }
    }
    socket.set_ssl(&aliases)
}

/// [`transport_factory_body`]'s type, as zend-sys's `swr_zend_stream_factory`
/// calls it with `php_stream_xport_create`'s arguments: the protocol's
/// `protolen` bytes start a NUL-terminated string (the whole resource name),
/// the name is NUL-terminated, the persistent id is a string or null, the
/// context is null or live, and the flag and the factory slot are its own.
pub(crate) type FactoryBody = extern "C" fn(
    proto: Text<'_>,
    protolen: usize,
    name: Text<'_>,
    persistent: Option<Text<'_>>,
    context: Option<StreamContext<'_>>,
    is_client: bool,
    bailed: &mut bool,
    original: &mut Option<crate::transport::Factory>,
) -> *mut php_stream;

/// The complete factory: Rust's coroutine socket construction and stream
/// ownership in a coroutine, otherwise PHP's original transport, which it names
/// in `original` for zend-sys's `swr_zend_stream_factory`, the registered
/// factory, to call with its own arguments once it has raised any bailout.
pub(crate) extern "C" fn transport_factory_body(
    proto: Text<'_>,
    protolen: usize,
    name: Text<'_>,
    persistent: Option<Text<'_>>,
    context: Option<StreamContext<'_>>,
    is_client: bool,
    flag: &mut bool,
    original: &mut Option<crate::transport::Factory>,
) -> *mut php_stream {
    let spelling = proto.get().to_bytes();
    let protocol = spelling.get(..protolen).unwrap_or(spelling);
    let mut factory = || {
        if crate::in_coroutine() {
            // The coroutine branch: Rust's coroutine socket and its stream.
            let proto = protocol.strip_prefix(b"async.").unwrap_or(protocol);
            let tcp = if name.get().to_bytes().first() == Some(&b'[') {
                kind::TCP6
            } else {
                kind::TCP
            };
            let (kind, ssl) = match proto {
                b"tcp" => (tcp, false),
                b"ssl" | b"tls" => (tcp, true),
                b"unix" => (kind::UNIX_STREAM, false),
                b"udp" => (kind::UDP, false),
                b"udg" => (kind::UNIX_DGRAM, false),
                _ => {
                    let message = message!(
                        "unknown protocol '{}'",
                        String::from_utf8_lossy(c_str(proto))
                    );
                    report(Report::Fatal, E_WARNING, message.as_cstr())?;
                    return Ok(ptr::null_mut());
                }
            };
            let Some(socket) = Socket::new(kind, ssl) else {
                return Ok(ptr::null_mut());
            };
            socket.set_zero_copy();
            let socket = Rc::new(socket);
            let Some(stream) = alloc(
                NetStream::new(Rc::clone(&socket)),
                persistent,
                kind == kind::UNIX_STREAM,
            )?
            else {
                return Ok(ptr::null_mut());
            };
            if !ssl_set_options(&socket, context, is_client)? {
                drop(socket);
                if swr_zend_try_stream_close(stream) != 0 {
                    return Err(Bailout);
                }
                return Ok(ptr::null_mut());
            }
            return Ok(stream.into_ptr());
        }
        let Some(factory) = crate::transport::original(protocol) else {
            // The native diagnostic used %s, so retain its complete NUL-terminated spelling.
            let message = [b"unknown protocol '".as_slice(), spelling, b"'"].concat();
            let message = CString::new(message).unwrap_or_default();
            report(Report::Fatal, E_WARNING, &message)?;
            return Ok(ptr::null_mut());
        };
        *original = Some(factory);
        Ok(ptr::null_mut())
    };
    reraise(flag, factory(), ptr::null_mut())
}

swoole_rs_zend::exports! {
/// `php_swoole_create_stream_from_socket`: a coroutine stream over `fd`,
/// with the default socket timeout. The stream takes `fd`.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_phpruntime_stream_from_socket(
    fd: c_int,
    domain: c_int,
    kind: c_int,
    protocol: c_int,
) -> *mut php_stream {
    socket_stream(fd, domain, kind, protocol).map_or(ptr::null_mut(), NonNull::as_ptr)
}
}

/// [`swr_v1_phpruntime_stream_from_socket`] for this crate: the stream, or none
/// (a bailout deferred).
pub(crate) fn socket_stream(
    fd: c_int,
    domain: c_int,
    kind: c_int,
    protocol: c_int,
) -> Option<NonNull<php_stream>> {
    match stream_from_socket(fd, domain, kind, protocol) {
        Ok(stream) => stream.map(Fresh::into_ptr).and_then(NonNull::new),
        Err(error) => {
            error.defer();
            None
        }
    }
}

fn stream_from_socket(
    fd: c_int,
    domain: c_int,
    kind: c_int,
    protocol: c_int,
) -> Result<Option<Fresh>, Bailout> {
    let Some(socket) = Socket::from_fd(fd, domain, kind, protocol) else {
        return Ok(None);
    };
    let seconds = swr_zend_stream_default_timeout();
    if seconds > 0 {
        socket.set_timeout(seconds.c_cast::<f64>(), TimeoutKind::ALL);
    }
    let stream = alloc(NetStream::new(Rc::new(socket)), None, false)?;
    if let Some(stream) = &stream {
        stream.stream().fields(|stream| {
            stream.flags |= PHP_STREAM_FLAG_AVOID_BLOCKING;
        });
    }
    Ok(stream)
}

/// Create a PHP stream resource that takes ownership of the supplied socket fd.
///
/// # Errors
/// Allocating the PHP stream bailed out.
pub fn socket_resource(
    fd: c_int,
    domain: c_int,
    kind: c_int,
    protocol: c_int,
) -> Result<Option<Owned>, Bailout> {
    Ok(
        stream_from_socket(fd, domain, kind, protocol)?.map(|stream| {
            let resource = Owned::default();
            swr_zend_stream_to_zval(stream, &resource);
            resource
        }),
    )
}

swoole_rs_zend::handlers! {
    zif_swoole_stream_socket_pair => stream_socket_pair;
}

/// `stream_socket_pair(int $domain, int $type, int $protocol): array|false`.
fn stream_socket_pair(call: &Call) {
    swoole_rs_zend::bailout::defer(socket_pair(call));
}

fn socket_pair(call: &Call) -> Result<(), Bailout> {
    let parsed = call
        .arity(3, 3)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, 0)?, call.long(3, 0)?)));
    let Ok((domain, kind, protocol)) = parsed else {
        call.set_bool(false);
        return Ok(());
    };
    let (domain, kind, protocol) = (
        domain.c_cast::<c_int>(),
        kind.c_cast::<c_int>(),
        protocol.c_cast::<c_int>(),
    );
    let Some(pair) = swoole_rs_corebase::sys::socketpair(domain, kind, protocol) else {
        let code = errno();
        let reason = swoole_rs_corebase::sys::strerror(code);
        let message = message!("failed to create sockets: [{code}]: {reason}");
        report(Report::Swoole, E_WARNING, message.as_cstr())?;
        call.set_bool(false);
        return Ok(());
    };
    check_reactor();
    let mut streams = OwnedArray::default();
    for fd in pair {
        if let Some(resource) = socket_resource(fd, domain, kind, protocol)? {
            streams.push(resource);
        }
    }
    call.set_owned(streams.into_owned());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SSL_ALIASES, c_str};

    #[test]
    fn c_str_stops_at_the_first_nul() {
        assert_eq!(c_str(b"tcp"), b"tcp");
        assert_eq!(c_str(b"a\0b"), b"a");
        assert_eq!(c_str(b""), b"");
    }

    #[test]
    fn ssl_aliases_are_upstreams() {
        assert_eq!(SSL_ALIASES.len(), 10);
        assert!(SSL_ALIASES.contains(&("local_cert", "ssl_cert_file")));
        assert!(SSL_ALIASES.contains(&("peer_name", "ssl_host_name")));
    }
}
