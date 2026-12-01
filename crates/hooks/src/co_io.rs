//! The coroutine socket's effects: [`NATIVE`] (the last error and its messages, the
//! coroutine, the reactor and the write buffer) and [`Host`] (the timers, the read
//! buffer, `recv` and the packet callbacks). Over them,
//! the record's `set_err`, `check_return_value` and `is_available`, and the
//! per-direction timer (`TimerController`).
use crate::co_socket::{Co, Descriptor};
use crate::shutdown::WaitTimer;
use core::ffi::{CStr, c_char, c_int, c_long, c_void};
#[cfg(test)]
use core::ptr;
use swoole_rs_corebase::reactor::Events;
use swoole_rs_corebase::timer_key::Held;

/// `SW_ERROR_CO_SOCKET_CLOSE_WAIT`.
pub(crate) const CLOSE_WAIT_ERROR: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_CO_SOCKET_CLOSE_WAIT as c_int;

/// A synchronous loan of initialized socket bytes.
pub type ReadBytes = fn(Co, &mut dyn FnMut(&[u8]));

/// The native socket's effects the packet framing uses: the timers, the read
/// `String`, `recv`, the `Protocol` callback and the packet diagnostics. The
/// runtime's table is installed when native registers the hooks host; tests set
/// theirs per thread. Each takes a live record.
pub struct Host {
    /// A timer for the read or the `write` wait that calls `timer_fired`, or none.
    pub timer_add: fn(Co, f64, bool) -> Option<Held>,
    /// Deletes a timer `timer_add` returned, unless it has fired.
    pub timer_del: fn(Held),
    /// Syncs the read String with the view, then refreshes the view.
    pub read_buffer: fn(Co, &mut crate::packet::ReadBuffer, crate::packet::BufferSync),
    /// Lend the initialized content for a synchronous read; it cannot escape.
    pub read_bytes: ReadBytes,
    /// Receive into the buffer at `at`, up to `length`, recording initialized
    /// content before returning its count. TLS uses separate BIO scratch.
    pub recv: fn(Co, usize, usize, bool) -> Option<usize>,
    /// The protocol's `get_package_length` over the read buffer's first bytes;
    /// writes the header length.
    pub package_length: fn(Co, u32, &mut u32) -> crate::packet::Length,
    /// Packet error diagnostics, with the same kinds as the packet receive.
    pub packet_fail: fn(Co, crate::packet::Failure),
}

static HOST: std::sync::OnceLock<&'static Host> = std::sync::OnceLock::new();

#[cfg(test)]
thread_local! {
    /// Each test thread's table, which [`host`] answers before the installed one: the
    /// recording host's unless a test sets its own.
    pub(crate) static TEST_HOST: core::cell::Cell<Option<&'static Host>> =
        const { core::cell::Cell::new(Some(&test_host::HOST_TABLE)) };
    /// Each test thread's runtime effects, which [`ops`] answers before the runtime's.
    static TEST_OPS: core::cell::Cell<Option<&'static Ops>> =
        const { core::cell::Cell::new(Some(&test_host::OPS)) };
}

/// Installs the runtime's table when native registers the hooks host
/// (`stdio::swr_v1_hook_install`), so the runtime's timer and coroutine symbols
/// link only then, not into every binary that links hooks.
pub(crate) fn install_native() {
    HOST.get_or_init(|| &native::HOST);
}

/// The installed table.
pub(crate) fn host() -> &'static Host {
    #[cfg(test)]
    if let Some(host) = TEST_HOST.get() {
        return host;
    }
    // swoole_init installs it (stdio::swr_v1_hook_install) before any socket
    // operation runs.
    HOST.get()
        .copied()
        .unwrap_or_else(|| swoole_rs_corebase::fatal("the hook table is not installed"))
}

/// The runtime effects the operations use, each over a live record or coroutine.
pub(crate) struct Ops {
    /// `swoole_set_last_error`.
    pub set_last_error: fn(c_int),
    /// `swoole_strerror`.
    pub strerror: fn(c_int) -> *const c_char,
    /// `Coroutine::get_current_safe()`.
    pub current: fn() -> *mut c_void,
    /// `get_bound_cid(event)`: the id of the coroutine `get_bound_co(event)` picks
    /// on the socket, or 0.
    pub cid: fn(Co, Events) -> c_long,
    /// `Coroutine::print_socket_bound_error(fd, event, cid)`.
    pub bound_error: fn(c_int, &CStr, c_long),
    /// `System::sleep(0.01)`.
    pub sleep: fn(Co, Events),
    /// `swoole_event_add(events)` when `add`, else `swoole_event_set(events)`;
    /// false, with errno set, on failure.
    pub reactor: fn(Co, Events, bool) -> bool,
    /// `remove_read_event`/`remove_write_event`.
    pub remove: fn(Co, Events),
    /// Resumes the coroutine bound to the socket for `event` (`SW_EVENT_READ`, else
    /// writing), if one is.
    pub resume: fn(Co, Events),
    /// `socket->ssl_shutdown()`.
    pub ssl_shutdown: fn(Co),
    /// `socket->check_liveness()`, errno set when it fails.
    pub liveness: fn(Co) -> bool,
    /// Yields `co` until resumed, with `cancel(event)` as its cancel function.
    pub suspend: fn(Co, *mut c_void, Events),
    /// Moves a write's bytes to the write buffer unless they are there already or
    /// the socket is zero-copy.
    pub buffer: fn(Co, &mut crate::socket_wait::WriteSlot<'_>),
}

/// The runtime's effects: the error slot, the coroutine, the timer and the reactor.
pub(crate) static NATIVE: Ops = Ops {
    set_last_error: swoole_rs_corebase::log::set_last_error,
    strerror: |error| swoole_rs_error_ffi::swoole_strerror(error),
    current: || swoole_rs_corebase::coroutine::current_safe(),
    cid: native::bound_cid,
    bound_error: native::bound_error,
    sleep: native::sleep,
    reactor: native::reactor,
    remove: native::remove,
    resume: native::resume,
    ssl_shutdown: native::ssl_shutdown,
    liveness: native::liveness,
    suspend: native::suspend,
    buffer: native::buffer,
};

/// The runtime effects the operations use: [`NATIVE`], or a test thread's.
pub(crate) fn ops() -> &'static Ops {
    #[cfg(test)]
    if let Some(ops) = TEST_OPS.get() {
        return ops;
    }
    &NATIVE
}

/// A socket timeout's timer milliseconds: at least `SW_TIMER_MIN_SEC`, rounded up
/// (#5930). The timer counts whole milliseconds from a truncated now, so upstream's
/// truncated `sec2msec` could end a wait up to 2 ms before its timeout, and a
/// `TimeoutController` would still see time left; rounded up, it ends less than
/// `SW_TIMER_MIN_SEC` early. A picosecond of slack keeps float error (0.3 s reads
/// as 300.00000000000006 ms) from adding a whole millisecond.
fn timeout_msec(timeout: f64) -> c_long {
    use swoole_rs_corebase::CCast;
    let ms = timeout.max(swoole_rs_corebase::timer::MIN_SEC) * 1000.0 - 1e-9;
    // A float's cast truncates and saturates; one more when that dropped a fraction.
    let whole = ms.c_cast::<u64>();
    let up = whole.saturating_add(u64::from(whole.c_cast::<f64>() < ms));
    c_long::try_from(up).unwrap_or(c_long::MAX)
}

mod native {
    use super::Host;
    use crate::co_socket::Co;
    use crate::packet::ReadBuffer;
    use core::ffi::{CStr, c_int, c_long, c_void};
    use swoole_rs_corebase::coroutine::print_socket_bound_error;
    use swoole_rs_corebase::net_types::PacketLength;
    use swoole_rs_corebase::reactor::Events;

    pub(super) static HOST: Host = Host {
        timer_add,
        timer_del: swoole_rs_corebase::timer::del_id,
        read_buffer,
        read_bytes,
        recv,
        package_length,
        packet_fail,
    };

    /// The record's wait deletes its timer before the record goes.
    fn timer_add(socket: Co, timeout: f64, write: bool) -> Option<swoole_rs_corebase::timer::Held> {
        let event = if write { Events::WRITE } else { Events::READ };
        swoole_rs_corebase::timer::add_fn(super::timeout_msec(timeout), false, move || {
            super::timer_fired(socket, event);
        })
    }

    /// `co->yield(&cancel_fn)`, `cancel_fn` being `socket->cancel(event)`.
    #[expect(
        clippy::disallowed_methods,
        reason = "the socket's TimerController ends it, as upstream's: 60 s by default, never \
                  only for a timeout of -1 set from PHP"
    )]
    pub(super) fn suspend(socket: Co, co: *mut c_void, event: Events) {
        let event = if event == Events::READ {
            Events::READ
        } else {
            Events::WRITE
        };
        // The socket's own timer ends the wait.
        _ = swoole_rs_corebase::coroutine::yield_with_cancel_armed(
            co,
            swoole_rs_corebase::timer::Deadline::never(),
            move || socket.cancel(event),
            |waker| socket.with_state(|state| state.arm(event, waker)),
        );
    }

    /// `get_write_buffer()`, cleared and holding the write's bytes.
    pub(super) fn buffer(socket: Co, slot: &mut crate::socket_wait::WriteSlot<'_>) {
        if socket.zero_copy() || slot.length() == 0 {
            return;
        }
        socket.with_buffer(true, |string| {
            // Bytes already in the write buffer, the caller's or moved, stay there.
            if !slot.moved() && slot.written().as_ptr() != string.as_ptr() {
                string.clear();
                string.append(slot.written());
                slot.moved_to_write_buffer();
            }
        });
    }

    fn read_buffer(socket: Co, view: &mut ReadBuffer, sync: crate::packet::BufferSync) {
        use crate::packet::BufferSync;
        socket.with_buffer(false, |string| {
            if sync != BufferSync::Get {
                // Receives already committed their initialized bytes; a sync
                // may discard content but cannot claim unwritten space.
                string.truncate(view.length);
                string.set_offset(view.offset);
                match sync {
                    BufferSync::Extend(size) => {
                        string.extend(size);
                    }
                    BufferSync::Reduce(size) => {
                        string.reduce(size.cast_signed() as i64);
                    }
                    BufferSync::Get | BufferSync::Store => {}
                }
            }
            *view = ReadBuffer {
                length: string.len(),
                size: string.size(),
                offset: string.offset(),
            };
        });
    }

    fn read_bytes(socket: Co, read: &mut dyn FnMut(&[u8])) {
        socket.with_buffer(false, |string| read(string.view()));
    }

    fn recv(socket: Co, at: usize, length: usize, all: bool) -> Option<usize> {
        use crate::socket_members::Receive;
        // The receive owns its allocation while parked. A PHP bailout abandons
        // this frame without dropping it, so teardown cannot free bytes a pending
        // io_uring request may still write. No socket metadata loan spans a yield.
        let mut string = socket.own_read_buffer();
        if at > string.len() {
            return None;
        }
        string.truncate(at);
        string
            .fill_within(length, |spare| {
                socket.recv_spare(if all { Receive::All } else { Receive::Recv }, spare)
            })
            .map(|_| string.len() - at)
    }

    fn package_length(socket: Co, size: u32, header: &mut u32) -> crate::packet::Length {
        // A copy: the callback may run PHP that rewrites the protocol.
        let protocol = socket.protocol();
        let Some(call) = protocol.get_package_length else {
            return crate::packet::Length::NotFound;
        };
        // The callback may bail out or reach the socket again, so it reads a read
        // buffer this frame owns: taken from the record meanwhile, as a receive takes
        // it, and leaked by a bailout.
        let taken = socket.own_read_buffer();
        let view = taken.view();
        let mut packet = PacketLength::new(view.get(..size as usize).unwrap_or(view));
        // A reference the callback drops: the callable may `set()` another, whose
        // old one's destructor must run before the callback finishes.
        let owner = crate::socket_extra::length_owner(socket);
        let length = call(&protocol, None, owner, &mut packet);
        *header = packet.header_len;
        // One a nested receive made goes; the guard restores the packet's buffer.
        if let Some(mut nested) = socket.take_buffer(false) {
            nested.dispose();
        }
        drop(taken);
        crate::packet::Length::of(length)
    }

    /// `SW_ERROR_PACKAGE_LENGTH_TOO_LARGE`, `SW_ERROR_PACKAGE_LENGTH_NOT_FOUND` and
    /// `SW_LOG_WARNING`.
    const TOO_LARGE: c_int = swoole_rs_error::ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE as c_int;
    const NOT_FOUND: c_int = swoole_rs_error::ErrorCode::SW_ERROR_PACKAGE_LENGTH_NOT_FOUND as c_int;
    use swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING as LOG_WARNING;

    fn packet_fail(socket: Co, kind: crate::packet::Failure) {
        use super::Message;
        use crate::packet::Failure;
        let (error, message) = match kind {
            Failure::LengthNotFound => (NOT_FOUND, Message::Static(c"get package length failed")),
            Failure::TooLarge(length) => {
                let (addr, port) = socket
                    .net(|record| {
                        let addr = record.with_host(|addr| addr.to_string_lossy().into_owned());
                        (addr, record.port())
                    })
                    .unwrap_or_default();
                swoole_rs_corebase::log::error_log(
                    LOG_WARNING,
                    TOO_LARGE,
                    c"Socket::recv_packet_with_length_protocol",
                    format_args!(
                        "packet length is too big, remote_addr={addr}:{port}, length={length}"
                    ),
                );
                (TOO_LARGE, Message::LastError)
            }
            Failure::NoEof => (
                TOO_LARGE,
                Message::Static(c"no package eof, package_max_length exceeded"),
            ),
        };
        super::borrowed_err(socket, error, message);
    }

    /// [`super::Ops::cid`].
    pub(super) fn bound_cid(socket: Co, event: Events) -> c_long {
        let co = socket.with_state(|state| state.bound_co(event));
        if co.is_null() {
            return 0;
        }
        // Looked up by address among the live coroutines: a bound one is live, as its
        // operation unbinds it before it returns (`SocketState::bind`).
        swoole_rs_corebase::coroutine::coroutine_cid_of(co).unwrap_or(0)
    }

    /// [`super::Ops::resume`].
    pub(super) fn resume(socket: Co, event: Events) {
        if let Some(waker) = socket.with_state(|state| state.waker(event)) {
            waker.wake();
        } else {
            // DNS, ENOBUFS backoff and ring requests bind across their own waits.
            // Their cancelers release timers or cancel the request; a ring operation
            // remains parked until its completion has released the borrowed buffers.
            _ = swoole_rs_corebase::coroutine::cancel_cid(bound_cid(socket, event));
        }
    }

    pub(super) fn bound_error(fd: c_int, event: &CStr, cid: c_long) {
        // SAFETY: the report is fatal in a running server.
        unsafe { print_socket_bound_error(fd, event, cid) };
    }

    pub(super) fn sleep(_: Co, _: Events) {
        _ = crate::sleep::system_sleep(0.01);
    }

    pub(super) fn reactor(socket: Co, events: Events, add: bool) -> bool {
        socket.register(add, events)
    }

    pub(super) fn remove(socket: Co, event: Events) {
        use swoole_rs_corebase::reactor::Interest;
        // `Reactor::interest`'s `remove_read_event` or `remove_write_event`.
        let kind = if event == Events::READ {
            Interest::RemoveRead
        } else {
            Interest::RemoveWrite
        };
        _ = socket.interest(kind);
    }

    pub(super) fn ssl_shutdown(socket: Co) {
        socket.with_network(swoole_rs_corebase::tls::upstream::socket_ssl_shutdown);
    }

    pub(super) fn liveness(socket: Co) -> bool {
        socket
            .with_network(swoole_rs_corebase::tls::upstream::check_liveness)
            .unwrap_or(false)
    }
}

pub(crate) use swoole_rs_corebase::set_errno;
pub(crate) use swoole_rs_corebase::sys::errno;

/// `set_err(e)`: the record's code and message, errno and the last error.
pub(crate) fn set_err(socket: Co, error: c_int) {
    let message = if error == 0 {
        Message::Static(c"")
    } else {
        Message::Strerror
    };
    borrowed_err(socket, error, message);
}

/// `check_return_value`: clear the error after a success; publish errno after a
/// failure that set none.
pub(crate) fn check(socket: Co, result: Option<usize>) {
    if result.is_some() {
        set_err(socket, 0);
    } else if socket.err_code() == 0 {
        set_err(socket, errno());
    }
}

/// `is_available(event)`: no other coroutine holds `event` (`SW_EVENT_NULL`
/// skips that check), the socket is open and not waiting to close.
pub(crate) fn available(socket: Co, event: Events) -> bool {
    if !event.is_empty() {
        // The report may close the socket, so it is read again after.
        check_bound(socket, event);
    }
    let error = match socket.descriptor() {
        Descriptor::Open(_) => return true,
        Descriptor::Closing(_) => CLOSE_WAIT_ERROR,
        Descriptor::Closed => libc::EBADF,
    };
    set_err(socket, error);
    false
}

/// `check_bound_co(event)`: report a coroutine with a nonzero id holding `event`.
pub(crate) fn check_bound(socket: Co, event: Events) {
    let cid = socket.bound_cid(event);
    if cid != 0 {
        (ops().bound_error)(socket.sock_fd(), event_str(socket, event), cid);
    }
}

/// `get_event_str(event)`.
#[must_use]
pub fn event_str(socket: Co, event: Events) -> &'static CStr {
    socket.with_state(|state| state.event_name(event))
}

impl Co {
    /// `set_err(code)`: the code and its message.
    pub fn set_err(self, error: c_int) {
        set_err(self, error);
    }

    /// `set_err(code, message)`, copying the message; false when the copy failed.
    #[must_use]
    pub fn set_error(self, error: c_int, message: &[u8]) -> bool {
        owned_err(self, error, message)
    }

    /// `get_bound_cid(event)`: the id of the coroutine holding `event`, or 0.
    #[must_use]
    pub fn bound_cid(self, event: Events) -> c_long {
        (ops().cid)(self, event)
    }

    /// `check_bound_co(event)`: a fatal error if another coroutine holds `event`.
    pub fn check_bound(self, event: Events) {
        check_bound(self, event);
    }

    /// `has_bound(event)`.
    #[must_use]
    pub fn has_bound(self, event: Events) -> bool {
        !self.with_state(|state| state.bound_co(event)).is_null()
    }

    /// `is_connected()`.
    #[must_use]
    pub fn is_connected(self) -> bool {
        !self.is_closed() && self.with_state(|state| state.flags.get().connected)
    }
}

/// `TimeoutController::has_timedout(kind)` at `now`: the first call starts the
/// clock; later ones set the time left as `kind`'s timeout, or time out
/// (`ETIMEDOUT`) with less than `SW_TIMER_MIN_SEC` left. No limit unless positive.
pub fn timed_out(
    socket: Co,
    timeout: f64,
    startup: &mut f64,
    now: f64,
    kind: swoole_rs_corebase::reactor::TimeoutKind,
) -> bool {
    if timeout <= 0.0 || timeout.is_nan() {
        return false;
    }
    if *startup == 0.0 {
        *startup = now;
        return false;
    }
    let left = timeout - (now - *startup);
    if left < swoole_rs_corebase::timer::MIN_SEC {
        set_err(socket, libc::ETIMEDOUT);
        return true;
    }
    socket.set_timeout(left, kind);
    false
}

/// `catch_read_error`/`catch_write_error(errno) == SW_WAIT`.
pub(crate) fn would_block(socket: Co) -> bool {
    socket.catch_error(errno()) == Some(swoole_rs_corebase::reactor::Caught::Wait)
}

/// `TimerController`: one wait's timer in the socket's slot for its direction.
pub struct Timer {
    socket: Co,
    timeout: f64,
    enabled: bool,
    write: bool,
}

impl Timer {
    /// A timer for `event`'s direction (`SW_EVENT_READ`, else writing).
    pub(crate) fn new(socket: Co, event: Events, timeout: f64) -> Self {
        Self {
            socket,
            timeout,
            enabled: false,
            write: event != Events::READ,
        }
    }

    fn slot(&self) -> WaitTimer {
        let write = self.write;
        self.socket.with_state(|state| {
            let [read, written] = &state.timers;
            if write { written } else { read }.get()
        })
    }

    fn set_slot(&self, timer: WaitTimer) {
        self.socket.with_state(|state| {
            let [read, write] = &state.timers;
            if self.write { write } else { read }.set(timer);
        });
    }

    /// `start()`: unless the slot holds a timer already, one firing after
    /// `timeout` (false if none could be added), or `Unbounded` for a negative
    /// timeout. No timer for a zero timeout.
    pub(crate) fn start(&mut self) -> bool {
        if self.timeout == 0.0 || self.slot() != WaitTimer::None {
            return true;
        }
        self.enabled = true;
        if self.timeout > 0.0 {
            let timer = (host().timer_add)(self.socket, self.timeout, self.write);
            self.set_slot(timer.map_or(WaitTimer::None, WaitTimer::Armed));
            return timer.is_some();
        }
        self.set_slot(WaitTimer::Unbounded);
        true
    }

    /// The destructor: delete the timer this one started and clear the slot.
    pub(crate) fn stop(&mut self) {
        let slot = self.slot();
        if !self.enabled || slot == WaitTimer::None {
            return;
        }
        if let WaitTimer::Armed(timer) = slot {
            (host().timer_del)(timer);
        }
        self.set_slot(WaitTimer::None);
    }
}

/// `Socket::timer_callback`: the timer for `event`'s direction fired. Its slot
/// clears, the socket's error becomes `ETIMEDOUT` and the coroutine waiting in that
/// direction resumes; an empty slot aborts, as upstream's unknown node does.
pub(crate) fn timer_fired(socket: Co, event: Events) {
    set_err(socket, libc::ETIMEDOUT);
    socket.with_state(|state| {
        let [read, write] = &state.timers;
        let slot = if event == Events::READ { read } else { write };
        if slot.replace(WaitTimer::None) == WaitTimer::None {
            swoole_rs_corebase::fatal("a timeout fired with no timer armed");
        }
    });
    resume_bound(socket, event);
}

/// Resumes the coroutine bound to `socket` for `event`, if one is.
pub(crate) fn resume_bound(socket: Co, event: Events) {
    (ops().resume)(socket, event);
}

/// A recording host for the operations' tests. Each thread records its own events.
#[cfg(test)]
pub(crate) mod test_host {
    use super::*;
    use std::cell::{Cell, RefCell};

    type Suspend = Box<dyn FnMut(Co, Events)>;
    type OnResume = Box<dyn FnMut(c_long)>;
    type OnRelease = Box<dyn FnMut(Co)>;

    thread_local! {
        static EVENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        pub(crate) static TIMER_OK: Cell<bool> = const { Cell::new(true) };
        pub(crate) static REACTOR_OK: Cell<bool> = const { Cell::new(true) };
        /// What a suspended coroutine does before it is resumed.
        pub(crate) static ON_SUSPEND: RefCell<Option<Suspend>> = RefCell::new(None);
        /// What the bound-coroutine report does after it is recorded.
        pub(crate) static ON_BOUND: RefCell<Option<Box<dyn FnMut()>>> = RefCell::new(None);
        /// What a resumed coroutine (its id) and the destructor callback do.
        pub(crate) static ON_RESUME: RefCell<Option<OnResume>> = RefCell::new(None);
        pub(crate) static ON_RELEASE: RefCell<Option<OnRelease>> = RefCell::new(None);
        /// The liveness probe's answer and errno; the errno a TLS shutdown leaves.
        pub(crate) static PROBE: Cell<(bool, c_int)> = const { Cell::new((true, 0)) };
        pub(crate) static SSL_ERRNO: Cell<c_int> = const { Cell::new(0) };
        /// Whether a write's wait moves its bytes to the write buffer, as the native
        /// `buffer` does unless they are there already or the socket is zero-copy.
        pub(crate) static MOVES: Cell<bool> = const { Cell::new(false) };
        static NODES: Cell<usize> = const { Cell::new(0) };
    }

    fn hook<T: ?Sized>(
        slot: &'static std::thread::LocalKey<RefCell<Option<Box<T>>>>,
        run: impl FnOnce(&mut T),
    ) {
        let taken = slot.take();
        if let Some(mut taken) = taken {
            run(&mut taken);
            if slot.with_borrow(Option::is_none) {
                slot.set(Some(taken));
            }
        }
    }

    /// A test coroutine is a `c_long` holding its id.
    fn bound_id(co: *mut c_void) -> Option<c_long> {
        (!co.is_null()).then(|| unsafe { *co.cast::<c_long>() })
    }
    fn resume(socket: Co, event: Events) {
        let Some(cid) = bound_id(socket.with_state(|state| state.co(event))) else {
            return;
        };
        log(format!("resume:{cid}"));
        hook(&ON_RESUME, |f| f(cid));
    }
    /// A test socket's destructor callback; its owner is the record.
    pub(crate) unsafe extern "C" fn release(_: *mut c_void, socket: *mut c_void) {
        log("release");
        hook(&ON_RELEASE, |f| f(unsafe { Co::new(socket.cast()) }));
    }
    fn ssl_shutdown(_: Co) {
        log("ssl-shutdown");
        set_errno(SSL_ERRNO.get());
    }
    fn liveness(_: Co) -> bool {
        log("probe");
        let (alive, error) = PROBE.get();
        set_errno(error);
        alive
    }

    pub(crate) fn log(event: impl Into<String>) {
        EVENTS.with_borrow_mut(|events| events.push(event.into()));
    }

    pub(crate) fn take() -> Vec<String> {
        EVENTS.with_borrow_mut(core::mem::take)
    }

    /// Installs the host and clears this thread's events and settings.
    pub(crate) fn install() {
        super::TEST_HOST.set(Some(&HOST_TABLE));
        take();
        TIMER_OK.set(true);
        REACTOR_OK.set(true);
        ON_SUSPEND.set(None);
        ON_BOUND.set(None);
        ON_RESUME.set(None);
        ON_RELEASE.set(None);
        PROBE.set((true, 0));
        MOVES.set(false);
        SSL_ERRNO.set(0);
    }

    fn set_last_error(error: c_int) {
        log(format!("last-error:{error}"));
    }
    fn strerror(_: c_int) -> *const c_char {
        c"native-error".as_ptr()
    }
    fn current() -> *mut c_void {
        static CID: c_long = 1;
        (&raw const CID).cast_mut().cast()
    }
    fn cid(socket: Co, event: Events) -> c_long {
        let Some(cid) = bound_id(socket.with_state(|state| state.bound_co(event))) else {
            return 0;
        };
        log(format!("cid:{cid}"));
        cid
    }
    fn bound_error(fd: c_int, event: &CStr, cid: c_long) {
        let event = event.to_str().unwrap();
        log(format!("bound-error:{fd}:{event}:{cid}"));
        let hook = ON_BOUND.take();
        if let Some(mut hook) = hook {
            hook();
            ON_BOUND.set(Some(hook));
        }
    }
    fn timer_add(_: Co, timeout: f64, _: bool) -> Option<Held> {
        log(format!("timer:add:{timeout}"));
        if !TIMER_OK.get() {
            return None;
        }
        NODES.set(NODES.get() + 1);
        Some(Held::detached(1))
    }
    fn timer_del(_: Held) {
        log("timer:delete");
    }
    fn sleep(socket: Co, event: Events) {
        log("sleep");
        hook(&ON_SUSPEND, |f| f(socket, event));
    }
    fn reactor(_: Co, events: Events, add: bool) -> bool {
        log(format!("{}:{events}", if add { "add" } else { "set" }));
        REACTOR_OK.get()
    }
    fn suspend(socket: Co, _: *mut c_void, event: Events) {
        log(format!("yield:{event}"));
        let hook = ON_SUSPEND.take();
        if let Some(mut hook) = hook {
            hook(socket, event);
            ON_SUSPEND.set(Some(hook));
        }
    }
    fn buffer(_: Co, slot: &mut crate::socket_wait::WriteSlot<'_>) {
        log(format!("buffer:{}", slot.length()));
        if MOVES.get() && !slot.moved() {
            slot.moved_to_write_buffer();
        }
    }
    fn remove(_: Co, event: Events) {
        log(format!("remove:{event}"));
    }

    pub(crate) const OPS: Ops = Ops {
        set_last_error,
        strerror,
        current,
        cid,
        bound_error,
        sleep,
        reactor,
        remove,
        resume,
        ssl_shutdown,
        liveness,
        suspend,
        buffer,
    };
    pub(super) static HOST_TABLE: Host = Host {
        timer_add,
        timer_del,
        read_buffer: crate::packet::tests::read_buffer,
        read_bytes: crate::packet::tests::read_bytes,
        recv: crate::packet::tests::receive,
        package_length: crate::packet::tests::get_length,
        packet_fail: crate::packet::tests::failure,
    };
}

#[cfg(test)]
mod tests {
    use super::test_host::{ON_BOUND, TIMER_OK, install, take};
    use super::*;
    use crate::co_socket::TestSocket;
    use swoole_rs_corebase::CCast;

    fn slot_state(socket: &TestSocket) -> usize {
        match socket.with_state(|state| state.timers[0].get()) {
            WaitTimer::None => 0,
            WaitTimer::Armed(_) => 1,
            WaitTimer::Unbounded => 2,
        }
    }

    #[test]
    fn socket_timeouts_round_up_to_the_millisecond() {
        for (timeout, ms) in [
            (0.5, 500),
            (0.3, 300),
            (0.4997, 500),
            (0.499_001, 500),
            (0.300_000_4, 301),
            (1.5, 1500),
            (0.0001, 1),
            (f64::NAN, 1),
        ] {
            assert_eq!(timeout_msec(timeout), ms, "{timeout}");
        }
        assert_eq!(timeout_msec(f64::INFINITY), c_long::MAX);
    }

    /// The ordered gate's former scenarios 931..1003: upstream's `TimerController`
    /// start (twice in half of them) and destructor over each timeout, starting
    /// slot and `enabled`, with `swoole_timer_add` succeeding or failing.
    #[test]
    fn ported_timer_controller_matrix() {
        install();
        let times = [-1.0, 0.0, 0.002];
        for k in 0..72 {
            let (timeout, start_state) = (times[k % 3], (k / 3) % 3);
            let (timer_ok, enabled, again) =
                ((k / 9) % 2 == 1, (k / 18) % 2 == 1, (k / 36) % 2 == 1);
            let mut socket = TestSocket::new();
            let preset = [
                WaitTimer::None,
                WaitTimer::Armed(Held::detached(2)),
                WaitTimer::Unbounded,
            ][start_state];
            socket.with_state(|state| state.timers[0].set(preset));
            TIMER_OK.set(timer_ok);
            take();
            // Upstream: start() adds only into an empty slot for a nonzero timeout.
            let mut expected = Vec::new();
            let mut node = start_state;
            let mut on = enabled;
            let start = |expected: &mut Vec<String>, node: &mut usize, on: &mut bool| {
                if timeout != 0.0 && *node == 0 {
                    *on = true;
                    if timeout > 0.0 {
                        expected.push(format!("timer:add:{timeout}"));
                        *node = usize::from(timer_ok);
                        return timer_ok;
                    }
                    *node = 2;
                }
                true
            };
            let first = start(&mut expected, &mut node, &mut on);
            let second = again.then(|| start(&mut expected, &mut node, &mut on));
            if on && node != 0 {
                if node != 2 {
                    expected.push("timer:delete".into());
                }
                node = 0;
            }
            let mut timer = Timer::new(socket.co(), Events::READ, timeout);
            timer.enabled = enabled;
            assert_eq!(timer.start(), first, "scenario {}", k + 931);
            if let Some(second) = second {
                assert_eq!(timer.start(), second, "scenario {}", k + 931);
            }
            timer.stop();
            assert_eq!(take(), expected, "scenario {}", k + 931);
            assert_eq!(slot_state(&socket), node, "scenario {}", k + 931);
            socket.with_state(|state| state.timers[0].set(WaitTimer::None));
        }
    }

    /// Upstream's `timer_callback`: the firing timer's slot clears, the error is
    /// `ETIMEDOUT` and the coroutine bound in that direction resumes.
    #[test]
    fn timer_fired_resumes_its_direction() {
        install();
        let mut socket = TestSocket::new();
        let mut ids: [c_long; 2] = [3, 4];
        bind(&socket, 3, &mut ids);
        let node = WaitTimer::Armed(Held::detached(1));
        for (slot, event, cid) in [(1, Events::WRITE, 4), (0, Events::READ, 3)] {
            socket.with_state(|state| state.timers[slot].set(node));
            timer_fired(socket.co(), event);
            assert_eq!(
                socket.with_state(|state| state.timers[slot].get()),
                WaitTimer::None
            );
            assert_eq!(socket.co().err_code(), libc::ETIMEDOUT);
            assert_eq!(
                take(),
                [
                    format!("last-error:{}", libc::ETIMEDOUT),
                    format!("resume:{cid}")
                ]
            );
        }
    }

    const MASKS: [Events; 6] = [
        Events::NONE,
        Events::READ,
        Events::WRITE,
        Events::RDWR,
        Events::from_bits(1 << 11),
        Events::from_bits(-1),
    ];

    /// Binds a reader with id `reader` and a writer with id `writer` per `bound`'s bits.
    fn bind(socket: &TestSocket, bound: usize, ids: &mut [c_long; 2]) {
        let [reader, writer] = ids;
        let co = |on: bool, id: &mut c_long| {
            if on {
                ptr::from_mut(id).cast()
            } else {
                ptr::null_mut()
            }
        };
        socket.with_state(|state| {
            state.bind(Events::READ, co(bound & 1 != 0, reader));
            state.bind(Events::WRITE, co(bound & 2 != 0, writer));
        });
    }

    /// Upstream's `get_event_str`, `get_bound_cid` and `check_bound_co`.
    fn upstream_bound(
        fd: c_int,
        bound: usize,
        [reader, writer]: [c_long; 2],
        event: Events,
    ) -> (c_long, &'static str, Vec<String>) {
        let (read, write) = (bound & 1 != 0, bound & 2 != 0);
        let name = if event == Events::READ {
            "reading"
        } else if event == Events::WRITE {
            "writing"
        } else if read && write {
            "reading or writing"
        } else if read {
            "reading"
        } else {
            "writing"
        };
        let co = if event.intersects(Events::READ) && read {
            Some(reader)
        } else if event.intersects(Events::WRITE) && write {
            Some(writer)
        } else {
            None
        };
        let mut effects = Vec::new();
        let cid = co.map_or(0, |cid| {
            effects.push(format!("cid:{cid}"));
            cid
        });
        if cid != 0 {
            effects.push(format!("bound-error:{fd}:{name}:{cid}"));
        }
        (cid, name, effects)
    }

    /// The socket policy gate's former scenarios 0..72: the bound coroutine, its id,
    /// the event's name and the bound report, for each binding, id sign and mask.
    #[test]
    fn ported_bound_matrix() {
        install();
        for k in 0..72 {
            let (bound, event) = ((k / 6) % 4, MASKS[k % 6]);
            let ids = [[0, 0], [5, 7], [-5, -7]][k / 24];
            let mut socket = TestSocket::new();
            let mut cells = ids;
            bind(&socket, bound, &mut cells);
            let (cid, name, effects) = upstream_bound(100, bound, ids, event);
            assert_eq!((ops().cid)(socket.co(), event), cid);
            let got = socket.with_state(|state| state.event_name(event));
            assert_eq!(got.to_str(), Ok(name), "scenario {k}");
            take();
            check_bound(socket.co(), event);
            assert_eq!(take(), effects, "scenario {k}");
        }
    }

    /// The socket policy gate's former scenarios 72..216: `is_available` over each
    /// binding, mask and socket state (open, closed, close-wait), with the bound
    /// report recorded or closing the socket. (Its third mode, a report that
    /// throws, has no counterpart: the real report is a fatal error.)
    #[test]
    fn ported_availability_matrix() {
        install();
        for k in 0..144 {
            let (event, bound, state, closes) =
                (MASKS[k % 6], (k / 6) % 4, (k / 24) % 3, k / 72 == 1);
            let mut socket = TestSocket::new();
            let mut ids = [5, 7];
            bind(&socket, bound, &mut ids);
            socket.0.set_test_fd(if state == 1 { -1 } else { 100 });
            if state == 2 {
                unsafe { socket.0.record() }.defer_close();
            }
            let target = socket.co();
            if closes {
                ON_BOUND.set(Some(Box::new(move || target.move_fd())));
            }
            set_errno(0);
            take();
            let mut expected = Vec::new();
            let mut closed = state == 1;
            if !event.is_empty() {
                let (_, _, effects) =
                    upstream_bound(socket.0.descriptor().raw_fd(), bound, [5, 7], event);
                closed |= closes && effects.len() == 2;
                expected = effects;
            }
            let error = if closed {
                libc::EBADF
            } else if state == 2 {
                CLOSE_WAIT_ERROR
            } else {
                0
            };
            if error != 0 {
                expected.push(format!("last-error:{error}"));
            }
            let available = available(target, event);
            assert_eq!(
                (available, socket.0.err_code.get(), errno()),
                (error == 0, error, error),
                "scenario {}",
                k + 72
            );
            assert_eq!(take(), expected, "scenario {}", k + 72);
            ON_BOUND.set(None);
            socket.0.set_test_fd(100);
        }
    }

    /// The socket policy gate's former scenarios 288..324: `check_return_value`
    /// over the result's extremes, a preset error and errno.
    #[test]
    fn ported_check_matrix() {
        install();
        for k in 0..36 {
            let result = [isize::MIN, -1, 0, isize::MAX][k % 4];
            let preset = [0, 9, -9][(k / 4) % 3];
            let system = [0, libc::EINVAL, libc::EAGAIN][k / 12];
            let mut socket = TestSocket::new();
            socket.0.err_code.set(preset);
            socket.0.err_msg.set(c"preset".as_ptr());
            set_errno(system);
            take();
            // Upstream: set_err(0) after a success, set_err(errno) if no error is set.
            let set = if result >= 0 {
                Some(0)
            } else if preset == 0 {
                Some(system)
            } else {
                None
            };
            check(socket.co(), usize::try_from(result).ok());
            let message = unsafe { CStr::from_ptr(socket.0.err_msg.get()) }
                .to_str()
                .unwrap();
            let expected = set.map_or((preset, system, "preset", vec![]), |e| {
                (
                    e,
                    e,
                    if e == 0 { "" } else { "native-error" },
                    vec![format!("last-error:{e}")],
                )
            });
            assert_eq!(
                (socket.0.err_code.get(), errno(), message, take()),
                expected,
                "scenario {}",
                k + 288
            );
        }
    }

    /// The socket policy gate's former scenarios 324..348: `set_timeout(timeval)`'s
    /// conversion, upstream's two divisions.
    #[test]
    fn ported_timeval_conversion() {
        for seconds in [-1i64, 0, 1, 9_007_199_254_740_993] {
            for micros in [-1i64, 0, 1, 999_999, 1_000_000, i64::from(i32::MAX)] {
                let expected = seconds.c_cast::<f64>() + micros.c_cast::<f64>() / 1000.0 / 1000.0;
                let got = crate::timeval(seconds.c_cast::<f64>(), micros.c_cast::<f64>());
                assert_eq!(got.to_bits(), expected.to_bits(), "{seconds} {micros}");
            }
        }
    }

    /// The socket policy gate's former scenarios 348..420: `has_timedout` over each
    /// timeout, starting clock and start time, three calls half a second apart.
    #[test]
    fn ported_has_timedout_matrix() {
        install();
        let timeouts = [-1.0, 0.0, 0.001, 1.0, f64::NAN, f64::INFINITY];
        for k in 0..72 {
            let (timeout, start) = (timeouts[k % 6], [0.0, -0.0, 1.0, 2.0][(k / 6) % 4]);
            let mut now = 1.0 + f64::from(u32::try_from(k / 24).unwrap()) * 2.0;
            let mut socket = TestSocket::new();
            unsafe { socket.0.record() }.timeouts.read = -7.0;
            let (mut startup, mut model) = (start, start);
            for _ in 0..3 {
                take();
                // Upstream, transcribed.
                let (mut expired, mut set) = (false, None);
                if timeout > 0.0 {
                    if model == 0.0 {
                        model = now;
                    } else {
                        let used = now - model;
                        if timeout - used < 0.001 {
                            expired = true;
                        } else {
                            set = Some(timeout - used);
                        }
                    }
                }
                let before = unsafe { socket.0.record() }.timeouts.read;
                let got = timed_out(
                    socket.co(),
                    timeout,
                    &mut startup,
                    now,
                    swoole_rs_corebase::reactor::TimeoutKind::READ,
                );
                let after = unsafe { socket.0.record() }.timeouts.read;
                assert_eq!(
                    (got, startup.to_bits()),
                    (expired, model.to_bits()),
                    "scenario {}",
                    k + 348
                );
                assert_eq!(
                    after.to_bits(),
                    set.unwrap_or(before).to_bits(),
                    "scenario {}",
                    k + 348
                );
                assert_eq!(
                    take(),
                    if expired {
                        vec![format!("last-error:{}", libc::ETIMEDOUT)]
                    } else {
                        vec![]
                    }
                );
                now += 0.5;
            }
        }
    }

    #[test]
    fn check_clears_or_publishes_errno_unless_an_error_is_set() {
        install();
        let mut socket = TestSocket::new();
        set_errno(libc::EINVAL);
        check(socket.co(), None);
        assert_eq!(socket.0.err_code.get(), libc::EINVAL);
        assert_eq!(
            unsafe { core::ffi::CStr::from_ptr(socket.0.err_msg.get()) },
            c"native-error"
        );
        set_errno(libc::EAGAIN);
        check(socket.co(), None);
        assert_eq!(socket.0.err_code.get(), libc::EINVAL);
        check(socket.co(), Some(0));
        assert_eq!((socket.0.err_code.get(), errno()), (0, 0));
        assert_eq!(unsafe { *socket.0.err_msg.get() }, 0);
        assert_eq!(take(), ["last-error:22", "last-error:0"]);
    }

    /// `rust_socket_scopes.error_text_publication`, formerly the hooks system fixture's
    /// C++ witness over `Socket::set_err`'s three overloads.
    #[test]
    fn error_text_publication() {
        install();
        let mut socket = TestSocket::new();
        let co = socket.co();
        let message = |co: Co| unsafe { core::ffi::CStr::from_ptr(co.err_msg()) }.to_bytes();
        set_errno(libc::EINVAL);
        default_err(co, 0);
        assert_eq!((co.err_code(), errno()), (libc::EINVAL, libc::EINVAL));
        default_err(co, libc::EACCES);
        assert_eq!((co.err_code(), errno()), (libc::EACCES, libc::EINVAL));
        assert_eq!(take(), Vec::<String>::new());
        let borrowed = c"borrowed";
        borrowed_err(co, libc::EIO, Message::Static(borrowed));
        assert_eq!(co.err_msg(), borrowed.as_ptr());
        assert_eq!(errno(), libc::EIO);
        assert_eq!(take(), ["last-error:5"]);
        let (first, second) = ([b'a'; 100], [b'b'; 600]);
        assert!(owned_err(co, libc::ERANGE, &first));
        assert_eq!(message(co), first);
        assert!(owned_err(co, libc::ENOSPC, &second));
        assert_eq!((co.err_code(), errno()), (libc::ENOSPC, libc::ENOSPC));
        assert_eq!(message(co), second);
        assert!(owned_err(co, 0, b"a\0b"));
        assert_eq!(
            unsafe { core::slice::from_raw_parts(co.err_msg().cast::<u8>(), 3) },
            b"a\0b"
        );
    }

    thread_local! {
        static MEASURED: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
        static NESTED: std::cell::Cell<Option<Co>> = const { std::cell::Cell::new(None) };
    }

    /// A length function that records the bytes it measures and, given a socket in
    /// `NESTED`, writes into that socket's read buffer meanwhile.
    #[expect(clippy::unnecessary_wraps, reason = "a `GetPackageLength`")]
    fn record_length(
        _: &crate::co_socket::Protocol,
        _: Option<u8>,
        _: Option<std::rc::Rc<dyn std::any::Any>>,
        packet: &mut swoole_rs_corebase::net_types::PacketLength,
    ) -> Option<usize> {
        MEASURED.set(packet.bytes().to_vec());
        if let Some(socket) = NESTED.get() {
            socket.with_buffer(false, |buffer| buffer.append(b"nested"));
        }
        packet.header_len = 4;
        Some(7)
    }

    /// The native length step hands the protocol's function the buffered prefix it
    /// asks for, then the packet's buffer is the socket's again, whatever the
    /// function did to the socket's read buffer meanwhile.
    #[test]
    fn package_length_measures_the_prefix_and_restores_the_buffer() {
        let mut socket = TestSocket::new();
        let co = socket.co();
        co.with_buffer(false, |buffer| buffer.append(b"abcdef"));
        co.set_protocol(crate::co_socket::Protocol {
            get_package_length: Some(record_length),
            ..crate::co_socket::Protocol::EMPTY
        });
        for nested in [None, Some(co)] {
            NESTED.set(nested);
            let mut header = 0;
            let length = (native::HOST.package_length)(co, 4, &mut header);
            assert_eq!((length, header), (crate::packet::Length::Packet(7), 4));
            assert_eq!(MEASURED.take(), b"abcd");
            co.with_buffer(false, |buffer| assert_eq!(buffer.view(), b"abcdef"));
        }
        NESTED.set(None);
    }
}

/// `set_err()`: the thread's last error (errno when there is none) as the record's
/// code and message, without changing errno or the last-error slot.
pub(crate) fn default_err(socket: Co, last_error: c_int) {
    let error = if last_error == 0 { errno() } else { last_error };
    socket.set_err_code(error);
    socket.set_borrowed_err_msg(error, Message::Strerror);
}

/// An error message the record borrows rather than owns.
#[derive(Clone, Copy)]
pub(crate) enum Message {
    Static(&'static CStr),
    /// `swoole_strerror(error)`.
    Strerror,
    /// The thread's last error message.
    LastError,
}

impl Message {
    /// The text for `error`: static, `swoole_strerror`'s or the thread's last error
    /// message, each NUL-terminated and kept for the thread's life.
    pub(crate) fn text(self, error: c_int) -> *const c_char {
        match self {
            Self::Static(text) => text.as_ptr(),
            Self::Strerror => (ops().strerror)(error),
            Self::LastError => swoole_rs_error::swoole_get_last_error_msg(),
        }
    }
}

/// `set_err(error, message)` with a message the record does not own.
pub(crate) fn borrowed_err(socket: Co, error: c_int, message: Message) {
    socket.set_err_code(error);
    set_errno(error);
    (ops().set_last_error)(error);
    socket.set_borrowed_err_msg(error, message);
}

/// `set_err(error, message)` with owned text: the code, errno and last error, then
/// the message once the record's string holds a copy. A failed copy (allocation)
/// leaves the previous message and returns false.
#[expect(
    clippy::must_use_candidate,
    reason = "only callers that report allocation failure read it"
)]
pub fn owned_err(socket: Co, error: c_int, message: &[u8]) -> bool {
    socket.set_err_code(error);
    set_errno(error);
    (ops().set_last_error)(error);
    socket.set_owned_err_msg(message)
}
