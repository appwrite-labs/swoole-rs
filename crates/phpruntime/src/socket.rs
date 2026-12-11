//! The coroutine socket (`SocketImpl`), which crates/hooks makes, runs and
//! frees, and what the streams need of Swoole's PHP side.
use libc::c_int;
use std::{
    borrow::Cow,
    ffi::{CStr, CString},
    mem::MaybeUninit,
};
use swoole_rs_corebase::lent::lend_spare;
use swoole_rs_corebase::log::set_last_error;
use swoole_rs_corebase::reactor::{Events, SocketAddress, SocketFields, TimeoutKind};
use swoole_rs_corebase::tls::upstream::{recv_sync, send_sync, socket_ssl_close};
use swoole_rs_hooks::co_socket::{Co, OwnedCo};
use swoole_rs_zend::{E_ERROR, Owned, Value, ZString, bailout::Bailout};

/// `new SocketImpl(...)` inside `zend_try`, since the constructor's warnings can
/// run a PHP error handler: the socket is in `made`, which owns it before a
/// handler can bail out. By `domain`, `kind` and `protocol` with `family`, else
/// by the `swSocketType` `kind`; over `fd` unless it is negative.
fn make_trapped(
    fd: c_int,
    domain: c_int,
    kind: c_int,
    protocol: c_int,
    family: bool,
    made: &mut Option<OwnedCo>,
) -> Result<(), Bailout> {
    let make = || {
        let (socket, result) =
            swoole_rs_hooks::co_socket::make_quiet(fd, domain, kind, protocol, family);
        let co = socket.co();
        *made = Some(socket);
        swoole_rs_hooks::co_socket::warn_created(co, result);
    };
    // The body holds copies, a `Copy` handle and the caller's slot, which owns the
    // socket before the warnings run.
    swoole_rs_zend::contain_with(make)
}

/// `SW_SOCK_*`.
pub(crate) mod kind {
    pub(crate) const TCP: i32 = 1;
    pub(crate) const UDP: i32 = 2;
    pub(crate) const TCP6: i32 = 3;
    pub(crate) const UNIX_STREAM: i32 = 5;
    pub(crate) const UNIX_DGRAM: i32 = 6;
}

/// The sending operations: `send_sync`, `send_all`, `send` (once) and `send`.
#[derive(Clone, Copy)]
pub(crate) enum SendOp {
    Sync,
    All,
    Once,
    Send,
}

/// The receiving operations: `recv_sync`, `recv`, `recv` (once) and `peek`.
#[derive(Clone, Copy)]
pub(crate) enum RecvOp {
    Sync,
    Recv,
    Once,
    Peek,
}

/// A coroutine socket whose destructor runs inside Zend's bailout trap.
#[must_use]
pub struct Socket(Option<OwnedCo>);

impl Drop for Socket {
    fn drop(&mut self) {
        swoole_rs_zend::bailout::defer(self.release());
    }
}

impl Socket {
    fn release(&mut self) -> Result<(), Bailout> {
        let Some(socket) = self.0.take() else {
            return Ok(());
        };
        // The trap takes the owner before its destructor can run a PHP close hook.
        let mut slot = Some(socket);
        swoole_rs_zend::contain_with(|| drop(slot.take()))
    }

    /// Release the socket and report a bailout from its close hook.
    /// # Errors
    /// The close hook bailed out.
    pub fn free(mut self) -> Result<(), Bailout> {
        self.release()
    }

    /// `new SocketImpl(kind)`, encrypting with `ssl`; `None` without an fd.
    pub(crate) fn new(kind: i32, ssl: bool) -> Option<Self> {
        let socket = Self::make(-1, 0, kind, 0)?;
        if ssl {
            socket.enable_ssl();
        }
        (socket.fd() >= 0).then_some(socket)
    }

    /// `new SocketImpl(fd, domain, kind, protocol)`.
    pub(crate) fn from_fd(fd: i32, domain: i32, kind: i32, protocol: i32) -> Option<Self> {
        Self::make(fd, domain, kind, protocol)
    }

    /// The native `make`: `new SocketImpl(kind)` when `fd` is negative.
    fn make(fd: i32, domain: i32, kind: i32, protocol: i32) -> Option<Self> {
        co::make(fd, domain, kind, protocol, fd >= 0)
            .map_err(Bailout::defer)
            .ok()
    }

    fn owning(socket: OwnedCo) -> Self {
        Self(Some(socket))
    }

    /// The handle, live while this owner holds the socket.
    #[must_use]
    pub fn co(&self) -> Co {
        let Some(owner) = &self.0 else {
            unreachable!("only destruction takes the socket owner");
        };
        owner.co()
    }

    pub(crate) fn fd(&self) -> i32 {
        self.co().sock_fd()
    }

    pub(crate) fn domain(&self) -> i32 {
        self.co().sock_domain()
    }

    pub(crate) fn socket_type(&self) -> i32 {
        self.co().sock_type()
    }

    /// The network record can change during reinitialization; read its pointer on each use.
    /// The closure performs only immediate operations and never suspends or invokes PHP.
    fn with_record<T>(&self, absent: T, f: impl FnOnce(&mut SocketFields) -> T) -> T {
        self.co().net(f).unwrap_or(absent)
    }

    pub(crate) fn is_inet(&self) -> bool {
        self.with_record(false, |record| record.is_inet())
    }

    /// `errCode`.
    pub(crate) fn error(&self) -> i32 {
        self.co().err_code()
    }

    /// `errMsg`, if set.
    pub(crate) fn message(&self) -> Option<CString> {
        self.co().err_message()
    }

    /// `set_err(code)`.
    pub(crate) fn set_error(&self, code: i32) {
        self.co().set_err(code);
    }

    /// `errCode = code`.
    pub(crate) fn set_error_code(&self, code: i32) {
        self.co().set_err_code(code);
    }

    /// One `op` send of `data`: the socket's Rust member, or its
    /// `network::Socket`'s for the synchronous one. The bytes sent, `None` on a
    /// failure.
    pub(crate) fn send(&self, op: SendOp, data: &[u8]) -> Option<usize> {
        let socket = self.co();
        match op {
            SendOp::Sync => socket
                .with_network(|network| send_sync(network, data, 0))
                .flatten(),
            SendOp::All => socket.send_all(data),
            SendOp::Once => socket.send_once(data),
            SendOp::Send => socket.send(data),
        }
    }

    /// One `op` receive into `out`, as [`Self::send`].
    pub(crate) fn recv(&self, op: RecvOp, out: &mut [MaybeUninit<u8>]) -> Option<usize> {
        let socket = self.co();
        match op {
            RecvOp::Sync => socket
                .with_network(|network| recv_sync(network, out, 0))
                .flatten(),
            RecvOp::Recv => lend_spare(out, |out| socket.recv(out)).0,
            RecvOp::Once => socket.recv_once(out),
            RecvOp::Peek => lend_spare(out, |out| socket.peek(out, 0)).0,
        }
    }

    /// `catch_write_error`/`catch_read_error` of `code`, which are one rule; `None`
    /// without a socket.
    pub(crate) fn catch_error(&self, code: i32) -> Option<swoole_rs_corebase::reactor::Caught> {
        self.co().net(|record| record.catch_error(code))
    }

    /// `recvfrom(buf, n, addr, addrlen)` into `buf`, and `peer` with its length: the
    /// bytes received.
    pub(crate) fn recvfrom(
        &self,
        buf: &mut [MaybeUninit<u8>],
        peer: &mut SocketAddress,
    ) -> Option<usize> {
        self.co().recvfrom_into(buf, peer)
    }

    pub(crate) fn close(&self) -> Result<(), Bailout> {
        let socket = self.co();
        swoole_rs_zend::contain_with(|| {
            _ = socket.close_stream();
        })
    }

    /// `new SocketImpl(fd, SW_SOCK_RAW)` with `set_nonblock()`; `None`, leaving
    /// `fd` open, when it can't be made non-blocking.
    pub(crate) fn wrap(fd: i32) -> Option<Self> {
        const RAW: i32 = swoole_rs_corebase::constants::SocketType::SW_SOCK_RAW as i32;
        let socket = co::make(fd, 0, RAW, 0, false)
            .map_err(Bailout::defer)
            .ok()?;
        if socket.with_record(false, |record| record.set_nonblock().ok) {
            return Some(socket);
        }
        socket.co().move_fd();
        None
    }

    /// Cancel both directions and `move_fd()`, inside `zend_try`: the descriptor
    /// stays open for its other owner.
    /// # Errors
    /// A coroutine the cancellation resumed bailed out.
    pub(crate) fn release_fd(&self) -> Result<(), Bailout> {
        let socket = self.co();
        // The body holds a `Copy` handle; a cancellation may resume a coroutine
        // that runs PHP.
        let cancelled = swoole_rs_zend::contain_with(|| {
            socket.cancel(Events::WRITE);
            socket.cancel(Events::READ);
        });
        // Outside the trap: a bailout must not leave the descriptor to the drop.
        socket.move_fd();
        cancelled
    }

    /// `setsockopt(level, name, value)`; `logged` through the coroutine
    /// socket, which logs a failure.
    pub(crate) fn set_option(&self, level: i32, name: i32, value: i32, logged: bool) {
        if logged {
            // A failure is logged, which is all upstream does with it.
            let _logged = self.co().set_int_option(level, name, value);
        } else {
            self.with_record(false, |record| {
                record.set_option(level, name, &value).is_ok()
            });
        }
    }

    pub(crate) fn set_nodelay(&self, value: i32) {
        self.with_record(false, |record| record.set_tcp_nodelay(value));
    }

    pub(crate) fn set_zero_copy(&self) {
        self.co().set_zero_copy(true);
    }

    pub(crate) fn set_timeout(&self, seconds: f64, kind: TimeoutKind) {
        self.co().set_timeout(seconds, kind);
    }

    pub(crate) fn bind(&self, host: &CStr, port: i32) -> bool {
        self.co().bind(host.to_bytes(), port)
    }

    pub(crate) fn connect(&self, host: &CStr, port: i32) -> bool {
        self.co().connect_host(host.to_bytes(), port)
    }

    pub(crate) fn listen(&self, backlog: i32) -> bool {
        self.co().listen(backlog)
    }

    /// `accept()`: the connection, if any.
    pub(crate) fn accept(&self, timeout: f64) -> Option<Self> {
        Some(Self::owning(self.co().accept(timeout)?))
    }

    pub(crate) fn shutdown(&self, how: i32) -> bool {
        self.co().shutdown(how)
    }

    pub(crate) fn check_liveness(&self) -> bool {
        self.co().check_liveness()
    }

    /// `ssl_is_enable()`: encryption is configured.
    pub(crate) fn ssl_enabled(&self) -> bool {
        !self.co().tls_owner().is_null()
    }

    /// `ssl_is_available()`: the handshake has completed.
    pub(crate) fn ssl_available(&self) -> bool {
        let co = self.co();
        !co.socket().is_null() && co.ssl_handshaked()
    }

    /// `enable_ssl_encrypt()`: false when TLS was already on.
    pub(crate) fn enable_ssl(&self) -> bool {
        self.co().enable_ssl()
    }

    /// Whether the connection holds an `SSL`.
    pub(crate) fn has_ssl(&self) -> bool {
        self.with_record(false, |record| !record.ssl().is_null())
    }

    /// The connection's negotiated protocol and cipher, None without an SSL.
    pub(crate) fn ssl_session(&self) -> Option<swoole_rs_corebase::tls::upstream::Session> {
        let session = self
            .co()
            .with_network(swoole_rs_corebase::tls::upstream::socket_ssl_session);
        session.flatten()
    }

    pub(crate) fn ssl_handshake(&self) -> bool {
        self.co().ssl_handshake()
    }

    /// `ssl_close()`; the socket holds an SSL.
    pub(crate) fn ssl_close(&self) {
        self.co().with_network(socket_ssl_close);
    }

    /// The peer certificate's PEM, empty without one.
    pub(crate) fn peer_cert(&self) -> Vec<u8> {
        self.co().peer_cert()
    }
    /// The peer's certificate chain: `ssl_get_peer_cert_chain(INT_MAX)`, each
    /// certificate as PEM, skipping one that fails.
    pub(crate) fn peer_chain(&self) -> Vec<Vec<u8>> {
        let chain = self
            .co()
            .with_network(swoole_rs_corebase::tls::upstream::socket_ssl_peer_chain_pem);
        chain.unwrap_or_default()
    }

    /// `php_swoole_socket_set_ssl(socket, settings)`.
    /// # Errors
    /// A warning's error handler bailed out.
    pub(crate) fn set_ssl(&self, settings: &Value) -> Result<bool, Bailout> {
        let Some(families) = swoole_rs_phpswoole::families() else {
            return Ok(false);
        };
        // crates/phpclients ignores settings that are no array.
        let ssl = swoole_rs_phpswoole::SocketSettings::Ssl;
        (families.socket_settings)(self.co(), settings, ssl)
    }
}

/// `openssl_x509_read(pem)`.
/// # Errors
/// The call bailed out.
pub(crate) fn x509_read(pem: &[u8]) -> Result<Owned, Bailout> {
    let certificate = Owned::default();
    // The caller's bytes, copied into a new string, which drops outside the body.
    let string = Owned::string(ZString::new(pem));
    let read = || {
        let arguments = std::slice::from_ref(&string);
        swoole_rs_zend::host::named_call_into(b"openssl_x509_read", arguments, &certificate);
    };
    // The body borrows `string` and `certificate`, which live outside it.
    swoole_rs_zend::contain_with(read)?;
    Ok(certificate)
}

/// How a warning is raised.
#[derive(Clone, Copy)]
pub enum Report {
    /// `php_error_docref(NULL, ..)`.
    Docref,
    /// `php_swoole_error`.
    Swoole,
    /// `php_swoole_fatal_error`.
    Fatal,
}

/// Raise `message` at `level`, trapping a bailout of the error handler.
/// # Errors
/// The error handler bailed out.
pub fn report(kind: Report, level: i32, message: &CStr) -> Result<(), Bailout> {
    /// `SW_ERROR_PHP_FATAL_ERROR` and `SW_ERROR_PHP_RUNTIME_NOTICE`.
    const FATAL: i32 = swoole_rs_error::ErrorCode::SW_ERROR_PHP_FATAL_ERROR as i32;
    const NOTICE: i32 = swoole_rs_error::ErrorCode::SW_ERROR_PHP_RUNTIME_NOTICE as i32;
    match kind {
        Report::Docref => {}
        Report::Fatal => set_last_error(FATAL),
        Report::Swoole => {
            set_last_error(NOTICE);
            if !swoole_rs_phpswoole::display_errors() && level != E_ERROR {
                return Ok(());
            }
        }
    }
    swoole_rs_zend::report(level, message)
}

pub use swoole_rs_phpswoole::check_reactor;

/// `swoole_strerror(code)`.
#[must_use]
pub fn strerror(code: i32) -> Cow<'static, CStr> {
    swoole_rs_error::strerror_text(code, swoole_rs_corebase::sys::strerror)
}

/// `Coroutine::get_current_safe()`: outside a coroutine Swoole raises a fatal
/// error.
/// # Errors
/// The fatal error bailed out.
pub fn coroutine_check() -> Result<(), Bailout> {
    swoole_rs_phpswoole::coroutine_check()
}

/// `php_swoole_convert_to_fd(value)`: an fd, or negative after a warning.
/// # Errors
/// The warning's error handler bailed out.
pub fn convert_to_fd(value: &Value) -> Result<i32, Bailout> {
    let mut fd = -1;
    let convert = || fd = swoole_rs_phpswoole::convert_to_fd(Some(value)).unwrap_or(-1);
    // The body holds a copy and the result slot.
    swoole_rs_zend::contain_with(convert)?;
    Ok(fd)
}

/// What the client classes (crates/phpclients, crates/phphttp and crates/phphttp2)
/// need of a `SocketImpl *` beyond [`Co`]'s own members.
pub mod co {
    pub use super::Socket as Fresh;
    use libc::{c_int, c_void};
    use swoole_rs_corebase::reactor::TimeoutKind;
    use swoole_rs_hooks::TimeoutScope;
    pub use swoole_rs_hooks::co_socket::{Co, CoSocket};
    pub use swoole_rs_hooks::packet::recv_packet;
    use swoole_rs_hooks::vector::IoVector;
    use swoole_rs_zend::bailout::Bailout;

    /// `new SocketImpl(...)`: by `domain`, `kind` and `protocol` with `family`,
    /// else by the `swSocketType` `kind`; over `fd` unless it is negative. The
    /// caller holds the new socket, live until it frees it.
    /// # Errors
    /// The constructor bailed out.
    pub fn make(
        fd: c_int,
        domain: c_int,
        kind: c_int,
        protocol: c_int,
        family: bool,
    ) -> Result<Fresh, Bailout> {
        let mut made = None;
        if super::make_trapped(fd, domain, kind, protocol, family, &mut made).is_err() {
            // Frees the socket `make` wrote before the bailout, if any.
            drop(made.map(super::Socket::owning));
            return Err(Bailout);
        }
        made.map(Fresh::owning).ok_or(Bailout)
    }

    /// `accept(timeout)` on `server`: the new connection, which only the result holds.
    #[must_use]
    pub fn accept(server: Co, timeout: f64) -> Option<Fresh> {
        server.accept(timeout).map(Fresh::owning)
    }

    /// `close()` inside `zend_try`.
    /// # Errors
    /// A close hook bailed out.
    pub fn close_trapped(socket: Co) -> Result<bool, Bailout> {
        let mut closed = false;
        // The body holds a `Copy` handle and the result slot; the close may resume
        // coroutines that run PHP.
        swoole_rs_zend::contain_with(|| closed = socket.close())?;
        Ok(closed)
    }

    /// A timeout of `kind` set for the guard's life (`TimeoutSetter`).
    pub struct Timeout(TimeoutScope);

    impl Timeout {
        #[must_use]
        pub fn set(socket: Co, timeout: f64, kind: TimeoutKind) -> Self {
            Self(TimeoutScope::new(socket, timeout, kind))
        }

        /// `TimeoutController::has_timedout(kind)`: the first call starts the
        /// clock; later ones shrink the socket's timeout to what is left, or
        /// set `ETIMEDOUT` once none is.
        pub fn timed_out(&mut self, kind: TimeoutKind) -> bool {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0.0, |now| now.as_secs_f64());
            self.0.timed_out(kind, now)
        }
    }

    /// What a vector operation moves: buffers `readv` fills, or bytes `writev` sends.
    pub enum Vectors<'a, 'b> {
        Read(&'a mut [swoole_rs_hooks::vector::ReadVec<'b>]),
        Write(&'a [std::io::IoSlice<'b>]),
    }

    /// `readv` or `writev` over `vectors`, or with `all` `readv_all` or
    /// `writev_all`, with the vector index and byte offset where it stopped.
    #[must_use]
    pub fn vector(socket: Co, vectors: Vectors<'_, '_>, all: bool) -> (isize, c_int, usize) {
        let (count, vectors) = match vectors {
            Vectors::Read(read) => (read.len(), swoole_rs_hooks::vector::Vectors::Read(read)),
            Vectors::Write(written) => (
                written.len(),
                swoole_rs_hooks::vector::Vectors::Write(written),
            ),
        };
        if c_int::try_from(count).is_err() {
            swoole_rs_corebase::fatal("too many I/O vectors for an int");
        }
        let Some(mut vector) = IoVector::new(vectors) else {
            // `IOVector`'s constructor throws here, which ended at this Rust frame.
            swoole_rs_corebase::fatal("the I/O vectors can't be built");
        };
        let result = socket
            .vector(&mut vector, all)
            .map_or(-1, usize::cast_signed);
        let (index, offset) = vector.stopped();
        (result, index, offset)
    }

    /// `set_err(code, message)`, copying the message.
    pub fn set_error(socket: Co, code: c_int, message: &[u8]) {
        if !socket.set_error(code, message) {
            // std::bad_alloc, which upstream leaves uncaught.
            swoole_rs_corebase::fatal("out of memory storing a socket error");
        }
    }

    /// A `SocketImpl *`.
    pub type Socket = *mut c_void;
}
