//! Upstream's `core-tests/src/reactor/base.cpp`, one Rust function per TEST with the same
//! inputs and expected values, over the crates' Rust API (the reactor, its event API, the
//! socket pairs and the hooks), linked with the C and C++ tests/modules/hooks/system.py builds.
//! Cargo.toml names the build script that links them.
//!
//! `main --list` prints the cases; `main NAME` runs one in this process, as core-tests' main
//! does (`swoole_init`, the case, `swoole_clean`), and exits 0 when every assertion held.
//! A failed ASSERT panics (inside a handler called from the loop that aborts); a failed EXPECT
//! is printed and fails the case at exit, as GoogleTest's nonfatal assertions do.
#![expect(
    clippy::borrow_as_ptr,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::fn_to_numeric_cast_any,
    clippy::let_underscore_must_use,
    clippy::print_stdout,
    clippy::semicolon_if_nothing_returned,
    clippy::unnecessary_box_returns,
    clippy::unreadable_literal,
    reason = "existing uses from before this port inherited [workspace.lints] (#4377); count them down"
)]

use libc::{EBADF, EEXIST, EINTR, EINVAL, EMFILE, RLIMIT_NOFILE, SIGIO, SOCK_DGRAM, SOCK_STREAM};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::io::IoSlice;
use std::ptr::{self, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering::Relaxed};
use std::time::{SystemTime, UNIX_EPOCH};
use swoole_rs_ffi::ErrorHandler::{Callback, ConnectionDefault};
use swoole_rs_ffi::socket_pair::{self, SocketPair};
use swoole_rs_ffi::{
    ChangeOp, ErrorCode, Event, Events, Handler, Heap, OwnedSocket, ReactorFields, ReactorPrepared,
    ReactorState, Running, Socket, SocketRecord, event_api, reactor_upstream,
};

const SW_OK: c_int = 0;
const SW_ERR: c_int = -1;
const SW_EVENT_READ: c_int = 1 << 9;
const SW_EVENT_WRITE: c_int = 1 << 10;
const SW_EVENT_ERROR: c_int = 1 << 11;
const SW_EVENT_ONCE: c_int = 1 << 12;
const SW_EVENTLOOP_WAIT_EXIT: c_int = 1;
const SW_REACTOR_MAXEVENTS: u32 = 4096;
const SW_PIPE_CLOSE_WORKER: c_int = 2;
// enum swFdType.
const SW_FD_SESSION: c_int = 0;
const SW_FD_PIPE: c_int = 3;
const SW_FD_STREAM: c_int = 4;
const SW_FD_AIO: c_int = 5;
const SW_FD_CO_SOCKET: c_int = 6;
const SW_FD_CO_POLL: c_int = 7;
const SW_FD_CO_EVENT: c_int = 8;
const SW_FD_USER: c_int = 16;
const SW_FD_STREAM_CLIENT: c_int = 17;
// enum swGlobalHookType.
// Reactor::Type and Reactor::EndCallback.
const TYPE_AUTO: c_int = 0;
const TYPE_EPOLL: c_int = 1;
const TYPE_POLL: c_int = 3;
const PRIORITY_DEFER_TASK: c_int = 1;

const DATA_SIZE: usize = 2 * 1_000_000;
const PKT: &[u8] = b"hello world\r\n";
const HELLO: &[u8] = b"hello world\0";

/// A `network::Socket *`.
type Sock = *mut SocketRecord;

/// `swoole::String`.
#[repr(C)]
struct StringBuffer {
    length: usize,
    size: usize,
    offset: i64,
    str: *mut c_char,
    allocator: *const c_void,
}

unsafe extern "C" {
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn pipe(fds: *mut c_int) -> c_int;
    fn dup(fd: c_int) -> c_int;
    fn dup2(old: c_int, new: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn getpid() -> c_int;
    fn usleep(usec: u32) -> c_int;
    fn __errno_location() -> *mut c_int;
}

static EXPECT_FAILED: AtomicBool = AtomicBool::new(false);

/// GoogleTest's EXPECT_*: report and carry on.
macro_rules! expect_eq {
    ($left:expr, $right:expr) => {{
        let (left, right) = ($left, $right);
        if left != right {
            eprintln!(
                "{}:{}: expected {:?} == {:?}",
                file!(),
                line!(),
                left,
                right
            );
            EXPECT_FAILED.store(true, Relaxed);
        }
    }};
}

fn errno() -> c_int {
    // SAFETY: the calling thread's errno.
    unsafe { *__errno_location() }
}

fn last_error() -> c_int {
    swoole_rs_ffi::log::last_error()
}

fn error(code: ErrorCode) -> c_int {
    code as c_int
}

fn microtime() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

/// `SwooleTG.reactor`.
fn tg_reactor() -> *mut c_void {
    swoole_rs_ffi::thread_reactor()
}

/// The thread's reactor, which the case made.
fn tg() -> Running<'static> {
    let reactor = tg_reactor();
    assert!(!reactor.is_null());
    // SAFETY: the thread's live reactor, until the case frees it.
    unsafe { Running::new(reactor) }
}

thread_local! {
    /// The reactors `reactor_new` made and `reactor_delete` has not deleted.
    static OWNED: std::cell::RefCell<Vec<swoole_rs_ffi::OwnedReactor>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `new Reactor(max_event, type)`.
fn reactor_new(max_event: c_int, kind: c_int) -> Running<'static> {
    let owned = swoole_rs_ffi::swr_v1_reactor_new(max_event, kind);
    let reactor = owned.as_ptr();
    OWNED.with_borrow_mut(|owned_list| owned_list.push(owned));
    // SAFETY: the new reactor, on this thread, live until `reactor_delete`.
    unsafe { Running::new(reactor) }
}

/// `delete reactor`.
unsafe fn reactor_delete(reactor: Running<'_>) {
    let owned = OWNED.with_borrow_mut(|owned_list| {
        let at = owned_list
            .iter()
            .position(|owned| owned.as_ptr() == reactor.as_ptr())
            .expect("a reactor from reactor_new");
        owned_list.swap_remove(at)
    });
    swoole_rs_ffi::swr_v1_reactor_delete(owned);
}

/// The reactor's public fields.
fn fields(reactor: Running<'_>) -> *mut ReactorFields {
    ReactorPrepared::of(reactor.as_ptr()).fields
}

/// `reactor->get_socket(fd)`.
unsafe fn get_socket(reactor: Running<'_>, fd: c_int) -> *mut c_void {
    // SAFETY: the live reactor's registry.
    let registry = unsafe { &*ReactorPrepared::of(reactor.as_ptr()).registry };
    swoole_rs_ffi::swr_v1_reactor_registry_get(Some(registry), fd)
}

/// `reactor->get_event_num()`.
unsafe fn event_num(reactor: Running<'_>) -> usize {
    // SAFETY: the live reactor's registry.
    let registry = unsafe { &*ReactorPrepared::of(reactor.as_ptr()).registry };
    swoole_rs_ffi::swr_v1_reactor_registry_count(Some(registry))
}

/// The live heap socket `socket` points to.
unsafe fn handle(socket: Sock) -> Heap<'static> {
    // SAFETY: as the caller guarantees: live while the case uses or registers it.
    Heap::from_static(unsafe { Socket::from_ptr(socket) }.unwrap())
}

/// SW_OK or SW_ERR for `ok`.
fn status(ok: bool) -> c_int {
    if ok { SW_OK } else { SW_ERR }
}

unsafe fn add(reactor: Running<'_>, socket: Sock, events: c_int) -> c_int {
    status(reactor_upstream::change(
        reactor,
        unsafe { handle(socket) },
        ChangeOp::Add,
        Events::from_bits(events),
    ))
}

unsafe fn set(reactor: Running<'_>, socket: Sock, events: c_int) -> c_int {
    status(reactor_upstream::change(
        reactor,
        unsafe { handle(socket) },
        ChangeOp::Set,
        Events::from_bits(events),
    ))
}

unsafe fn del(reactor: Running<'_>, socket: Sock) -> c_int {
    status(reactor_upstream::change(
        reactor,
        unsafe { handle(socket) },
        ChangeOp::Del,
        Events::NONE,
    ))
}

fn ev_socket(event: &Event) -> Sock {
    event.socket().map_or(null_mut(), |socket| socket.as_ptr())
}

unsafe fn sock_read(socket: Sock, buf: &mut [u8]) -> isize {
    unsafe { read(handle(socket).fd(), buf.as_mut_ptr().cast(), buf.len()) }
}

unsafe fn sock_write(socket: Sock, data: &[u8]) -> isize {
    unsafe { write(handle(socket).fd(), data.as_ptr().cast(), data.len()) }
}

/// `new UnixSocket(blocking, protocol)`.
fn unix_socket(blocking: bool, protocol: c_int) -> Box<SocketPair> {
    Box::new(socket_pair::unix_socket(blocking, protocol))
}

/// A `UnixSocket` whose ends' readiness goes to `fd_type`'s handlers, as upstream's
/// sets `fd_type` on its end before adding it.
fn unix_socket_for(fd_type: c_int, blocking: bool, protocol: c_int) -> Box<SocketPair> {
    Box::new(socket_pair::unix_socket_for(fd_type, blocking, protocol))
}

/// `new Pipe(blocking)`.
fn pipe_pair(blocking: bool) -> Box<SocketPair> {
    Box::new(socket_pair::pipe(blocking))
}

/// `delete pair`.
fn pair_delete(mut pair: Box<SocketPair>) {
    socket_pair::drop(&mut pair);
}

/// `pair->ready()`.
fn ready(pair: &SocketPair) -> bool {
    pair.master_end().is_some() && pair.worker_end().is_some()
}

/// `pair->get_socket(master)`.
fn sock(pair: &SocketPair, master: bool) -> Sock {
    let (master_socket, worker_socket) = pair.raw_ends();
    if master { master_socket } else { worker_socket }
}

/// `pair->write(data, len)`.
fn pair_write(pair: &SocketPair, data: &[u8]) -> isize {
    socket_pair::write_from(pair, data).map_or(-1, usize::cast_signed)
}

/// `socket->get_out_buffer_length()`.
unsafe fn out_buffer_length(socket: Sock) -> u32 {
    unsafe { (*socket).fields.queued_bytes() }
}

/// A `String str(DATA_SIZE)` holding `DATA_SIZE - 1` random bytes and a NUL.
fn random_data() -> Vec<u8> {
    let mut data = vec![0u8; DATA_SIZE];
    swoole_rs_ffi::random_bytes(&mut data[..DATA_SIZE - 1]);
    data
}

/// `reactor->get_handler(fd_type, event)`, as its address.
fn get_handler(reactor: Running<'_>, fd_type: c_int, event: c_int) -> usize {
    reactor_upstream::reactor_get_handler(reactor, fd_type, swoole_rs_ffi::Events::from_bits(event))
        .map_or(0, |handler| handler as usize)
}

fn add_hook(kind: swoole_rs_ffi::HookType, f: unsafe extern "C" fn(*mut c_void)) {
    swoole_rs_ffi::swoole_add_hook(kind, f, 1);
}

static REACTOR_CREATE_COUNT: AtomicI32 = AtomicI32::new(0);
static REACTOR_DESTROY_COUNT: AtomicI32 = AtomicI32::new(0);

unsafe fn create() {
    unsafe {
        let _ = swoole_rs_ffi::swoole_event_init(0);
        let reactor = tg();
        let view = &*fields(reactor);
        assert_eq!(view.max_event_num, SW_REACTOR_MAXEVENTS);
        assert!(view.ready);
        assert!(view.close.is_some());
        assert!(view.defer_tasks.is_none());
        assert!(reactor_upstream::reactor_default_write_handler(reactor).is_some());
        // coroutine socket reactor, then the system reactor
        let all = [SW_EVENT_READ, SW_EVENT_WRITE, SW_EVENT_ERROR];
        for (fd_type, events) in [
            (SW_FD_CO_SOCKET, &all[..]),
            (SW_FD_CO_POLL, &all[..]),
            (SW_FD_CO_EVENT, &all[..]),
            (SW_FD_AIO, &all[..1]),
        ] {
            for &event in events {
                assert_ne!(get_handler(reactor, fd_type, event), 0);
            }
        }
        // `reactor->write != nullptr`: the direct Rust write path must be usable.
        let pair = unix_socket(true, SOCK_STREAM);
        assert_eq!(
            event_api::event_write(handle(sock(&pair, true)), b"x"),
            Some(1)
        );
        let mut byte = [0];
        assert_eq!(sock_read(sock(&pair, false), &mut byte), 1);
        assert_eq!(&byte, b"x");
        pair_delete(pair);
        let _ = swoole_rs_ffi::swoole_event_free();
    }
}

extern "C" fn count_destroy(_: *mut c_void) {
    REACTOR_DESTROY_COUNT.fetch_add(1, Relaxed);
}

/// ON_SCOPE_EXIT { setrlimit(RLIMIT_NOFILE, &original_limit); }
struct RestoreLimit(libc::rlimit);

impl Drop for RestoreLimit {
    fn drop(&mut self) {
        // SAFETY: setrlimit(2) with a readable limit.
        unsafe { libc::setrlimit(RLIMIT_NOFILE, &self.0) };
    }
}

unsafe fn create_failure() {
    unsafe {
        assert!(tg_reactor().is_null());
        REACTOR_DESTROY_COUNT.store(0, Relaxed);
        add_hook(swoole_rs_ffi::HookType::ON_REACTOR_DESTROY, count_destroy);

        let mut original_limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        assert_eq!(libc::getrlimit(RLIMIT_NOFILE, &mut original_limit), 0);
        let limit = libc::rlimit {
            rlim_cur: 0,
            ..original_limit
        };
        assert_eq!(libc::setrlimit(RLIMIT_NOFILE, &limit), 0);
        let _restore = RestoreLimit(original_limit);

        swoole_rs_ffi::log::set_last_error(0);
        let retval = swoole_rs_ffi::swoole_event_init(0);
        let error = last_error();
        let restore_result = libc::setrlimit(RLIMIT_NOFILE, &original_limit);

        assert_eq!(restore_result, 0);
        assert_eq!(retval, Err(swoole_rs_ffi::InitError::Open));
        assert_eq!(error, EMFILE);
        assert!(tg_reactor().is_null());
        assert_eq!(REACTOR_DESTROY_COUNT.load(Relaxed), 1);

        assert_eq!(swoole_rs_ffi::swoole_event_init(0), Ok(()));
        assert!(swoole_rs_ffi::swoole_event_free());
        assert_eq!(REACTOR_DESTROY_COUNT.load(Relaxed), 2);
    }
}

unsafe fn set_handler() {
    unsafe {
        let reactor = reactor_new(SW_REACTOR_MAXEVENTS as c_int, TYPE_AUTO);
        // Upstream compares these sentinel addresses without calling them.
        let [read, write, error] = [1usize, 2, 3].map(|n| std::mem::transmute::<usize, Handler>(n));
        reactor_upstream::set_handlers(
            reactor,
            SW_FD_SESSION,
            Some(read),
            Some(write),
            Callback(error),
        );
        for (event, fake) in [
            (SW_EVENT_READ, 1usize),
            (SW_EVENT_WRITE, 2),
            (SW_EVENT_ERROR, 3),
        ] {
            assert!(reactor_upstream::isset_handler(
                reactor,
                SW_FD_SESSION,
                Events::from_bits(event)
            ));
            assert_eq!(get_handler(reactor, SW_FD_SESSION, event), fake);
        }
        reactor_delete(reactor);
    }
}

/// wait's and write's handler: one "hello world" datagram, then the socket leaves.
fn read_hello(reactor: Running<'_>, event: &mut Event) -> bool {
    let mut buffer = [0u8; 16];
    // SAFETY: the event's socket, live during dispatch.
    unsafe {
        let socket = ev_socket(event);
        let n = sock_read(socket, &mut buffer);
        expect_eq!(n, HELLO.len() as isize);
        expect_eq!(
            CStr::from_bytes_until_nul(&buffer).ok(),
            Some(c"hello world")
        );
        del(reactor, socket);
    }
    true
}

unsafe fn wait() {
    unsafe {
        let p = unix_socket(true, SOCK_DGRAM);
        assert!(ready(&p));

        assert_eq!(
            swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
            Ok(())
        );
        assert!(!tg_reactor().is_null());
        assert!((*fields(tg())).ready);

        event_api::set_handlers(SW_FD_PIPE, Some(read_hello), None, ConnectionDefault);

        let ret = event_api::event_add(handle(sock(&p, false)), Events::READ);
        assert_eq!(
            event_api::swoole_event_get_socket(handle(sock(&p, false)).fd()),
            sock(&p, false).cast()
        );
        assert!(ret);

        assert_eq!(pair_write(&p, HELLO), HELLO.len() as isize);

        assert_eq!(event_api::swoole_event_wait(), Ok(()));
        assert!(tg_reactor().is_null());
        pair_delete(p);
    }
}

unsafe fn get_missing_socket() {
    unsafe {
        let p = unix_socket(true, SOCK_DGRAM);
        assert!(ready(&p));
        assert_eq!(swoole_rs_ffi::swoole_event_init(0), Ok(()));

        let socket = sock(&p, false);
        let fd = handle(socket).fd();

        expect_eq!(event_api::swoole_event_get_socket(fd), null_mut());
        expect_eq!(!get_socket(tg(), fd).is_null(), false);
        expect_eq!(event_num(tg()), 0);
        expect_eq!(event_api::event_add(handle(socket), Events::READ), true);
        expect_eq!(event_api::swoole_event_get_socket(fd), socket.cast());
        expect_eq!(event_api::event_del(*handle(socket)), true);
        expect_eq!(swoole_rs_ffi::swoole_event_free(), true);
        pair_delete(p);
    }
}

unsafe fn write_case() {
    unsafe {
        let mut p = unix_socket(true, SOCK_DGRAM);
        assert!(ready(&p));
        socket_pair::set_blocking(&mut p, false);
        let _ = socket_pair::unix_socket_set_buffer_size(&p, 65536);

        assert_eq!(
            swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
            Ok(())
        );
        assert!(!tg_reactor().is_null());

        event_api::set_handlers(SW_FD_PIPE, Some(read_hello), None, ConnectionDefault);
        assert!(event_api::event_add(handle(sock(&p, false)), Events::READ));

        let n = event_api::event_write(handle(sock(&p, true)), HELLO);
        assert_eq!(n, Some(HELLO.len()));

        assert_eq!(event_api::swoole_event_wait(), Ok(()));
        assert!(tg_reactor().is_null());
        pair_delete(p);
    }
}

unsafe fn wait_timeout() {
    assert_eq!(
        swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
        Ok(())
    );
    assert!(!tg_reactor().is_null());

    tg().set_timeout_msec(30);
    let started_at = microtime();
    assert_eq!(swoole_rs_ffi::reactor_wait(tg()), Ok(()));

    let dr = microtime() - started_at;
    assert!(dr >= 0.03, "{dr}");
    assert!(dr < 0.05, "{dr}");

    let _ = swoole_rs_ffi::swoole_event_free();
}

unsafe fn wait_error() {
    unsafe {
        assert_eq!(
            swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
            Ok(())
        );
        assert!(!tg_reactor().is_null());

        // EINVAL: maxevents is less than or equal to zero.
        (*fields(tg())).max_event_num = 0;
        assert_eq!(
            swoole_rs_ffi::reactor_wait(tg()),
            Err(swoole_rs_ffi::LoopError::Failed)
        );
        assert_eq!(errno(), EINVAL);

        let _ = swoole_rs_ffi::swoole_event_free();
    }
}

unsafe fn writev() {
    unsafe {
        let p = unix_socket(true, SOCK_DGRAM);
        assert!(ready(&p));

        // `network::Socket fake_sock{}` over the pair's master descriptor: a record on
        // upstream's stack, never freed.
        let fake_sock = SocketRecord::over_fd(handle(sock(&p, true)).fd()).into_raw();

        let _ = swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT);

        let iov = [IoSlice::new(b"hello "), IoSlice::new(b"world\n")];
        assert_eq!(
            event_api::swoole_event_writev(handle(fake_sock), &iov),
            Some(12)
        );

        let mut buf = [0u8; 32];
        assert_eq!(sock_read(sock(&p, false), &mut buf), 12);
        assert_eq!(&buf[..12], b"hello world\n");

        // `fake_sock.ssl = (SSL *) -1`: a non-null SSL the write refuses before using.
        let stub = std::mem::transmute::<usize, swoole_rs_ffi::SocketSsl>(usize::MAX);
        (*fake_sock).fields.set_ssl(Some(stub));
        assert_eq!(
            event_api::swoole_event_writev(handle(fake_sock), &iov),
            None
        );
        assert_eq!(
            last_error(),
            error(ErrorCode::SW_ERROR_OPERATION_NOT_SUPPORT)
        );

        let _ = event_api::swoole_event_wait();
        pair_delete(p);
    }
}

/// write_2m's handler: fill the thread buffer until DATA_SIZE bytes arrived.
fn read_2m(reactor: Running<'_>, event: &mut Event) -> bool {
    // SAFETY: the event's socket and the thread buffer, live during dispatch.
    unsafe {
        let tg_buf = swoole_rs_ffi::thread_buffer().cast::<StringBuffer>();
        let socket = ev_socket(event);
        let n = read(
            handle(socket).fd(),
            (*tg_buf).str.add((*tg_buf).length).cast(),
            (*tg_buf).size - (*tg_buf).length,
        );
        if n <= 0 {
            return false;
        }
        // `String::grow`: count the bytes read, doubling a buffer they fill.
        (*tg_buf).length += n as usize;
        if (*tg_buf).length == (*tg_buf).size {
            (*tg_buf.cast::<swoole_rs_ffi::string::StringBuffer>()).reserve((*tg_buf).size * 2);
        }
        if (*tg_buf).length == DATA_SIZE {
            (*tg_buf.cast::<swoole_rs_ffi::string::StringBuffer>()).append(b"\0");
            del(reactor, socket);
        }
    }
    true
}

unsafe fn write_2m() {
    unsafe {
        let mut p = unix_socket(true, SOCK_STREAM);
        assert!(ready(&p));

        assert_eq!(
            swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
            Ok(())
        );
        assert!(!tg_reactor().is_null());

        event_api::set_handlers(SW_FD_PIPE, Some(read_2m), None, ConnectionDefault);

        socket_pair::set_blocking(&mut p, false);
        let _ = socket_pair::unix_socket_set_buffer_size(&p, 65536);

        assert!(event_api::event_add(handle(sock(&p, false)), Events::READ));

        let data = random_data();

        let tg_buf = swoole_rs_ffi::thread_buffer().cast::<StringBuffer>();
        (*tg_buf).length = 0;
        (*tg_buf).offset = 0;

        let socket = sock(&p, true);
        (*socket).fields.limit_output(2 * 1024 * 1024);

        let n = event_api::event_write(handle(socket), &data);
        assert_eq!(n, Some(data.len()));
        assert!(out_buffer_length(socket) > 1024);

        println!("{}", out_buffer_length(socket));

        assert_eq!(
            event_api::event_write(handle(socket), &data[..256 * 1024]),
            None
        );
        assert_eq!(
            last_error(),
            error(ErrorCode::SW_ERROR_OUTPUT_BUFFER_OVERFLOW)
        );

        // Upstream's length, past its data's end, which the write refuses unread: here
        // bytes of that length (SW_ERR is `None`).
        let oversize = vec![0; (*socket).fields.output_limit() as usize + 8192];
        assert_eq!(event_api::event_write(handle(socket), &oversize), None);
        assert_eq!(
            last_error(),
            error(ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE)
        );

        assert_eq!(event_api::swoole_event_wait(), Ok(()));
        assert!(!event_api::swoole_event_is_available());
        // ASSERT_STREQ: the two as C strings.
        assert_eq!(
            CStr::from_ptr((*swoole_rs_ffi::thread_buffer().cast::<StringBuffer>()).str),
            CStr::from_bytes_until_nul(&data).unwrap()
        );
        pair_delete(p);
    }
}

unsafe fn bad_fd() {
    unsafe {
        let _ = swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT);
        let socket = SocketRecord::with_fd(999999, SW_FD_STREAM_CLIENT).into_raw();
        (*socket).fields.note_nonblocking(true);
        let n = event_api::event_write(handle(socket), b"hello world");
        assert_eq!(n, None);
        assert_eq!(last_error(), EBADF);
        let _ = swoole_rs_ffi::swoole_event_free();
        // `socket->move_fd()`.
        (*socket).fields.forget_descriptor();
        swoole_rs_ffi::upstream::socket_free(Some(OwnedSocket::from_socket(*handle(socket))));
    }
}

fn pipe_read(reactor: Running<'_>, event: &mut Event) -> bool {
    let mut buf = [0u8; 1024];
    // SAFETY: the event's socket, live during dispatch.
    unsafe {
        let socket = ev_socket(event);
        let n = sock_read(socket, &mut buf);
        expect_eq!(n, PKT.len() as isize);
        expect_eq!(&buf[..n.max(0) as usize], PKT);
        del(reactor, socket);
    }
    true
}

fn pipe_write(reactor: Running<'_>, event: &mut Event) -> bool {
    // SAFETY: the event's socket, live during dispatch.
    unsafe {
        let socket = ev_socket(event);
        expect_eq!(sock_write(socket, PKT), PKT.len() as isize);
        del(reactor, socket);
    }
    true
}

fn count_write(_: Running<'_>, event: &mut Event) -> bool {
    // SAFETY: the socket's object is reactor_test_func's write_count.
    unsafe { *(*ev_socket(event)).fields.attached_object::<c_int>() += 1 };
    true
}

/// Upstream's reactor_test_func.
unsafe fn reactor_test_func(reactor: Running<'_>) {
    unsafe {
        let p = pipe_pair(false);
        assert!(ready(&p));

        reactor_upstream::set_handlers(
            reactor,
            SW_FD_PIPE,
            Some(pipe_read),
            Some(pipe_write),
            ConnectionDefault,
        );

        assert_eq!(add(reactor, sock(&p, false), SW_EVENT_READ), SW_OK);
        assert_eq!(add(reactor, sock(&p, true), SW_EVENT_WRITE), SW_OK);

        let unsock = unix_socket_for(SW_FD_STREAM, false, SOCK_STREAM);
        assert!(ready(&unsock));

        let write_count: *mut c_int = Box::into_raw(Box::new(0));
        let sock2 = sock(&unsock, false);
        (*sock2).fields.attach_object(write_count);

        reactor_upstream::set_handlers(
            reactor,
            SW_FD_STREAM,
            None,
            Some(count_write),
            ConnectionDefault,
        );
        assert_eq!(
            add(
                reactor,
                sock2,
                SW_FD_STREAM | SW_EVENT_WRITE | SW_EVENT_ONCE
            ),
            SW_OK
        );

        assert_eq!(*write_count, 0);
        assert_eq!(swoole_rs_ffi::reactor_wait(reactor), Ok(()));
        assert_eq!(*write_count, 1);

        drop(Box::from_raw(write_count));
        pair_delete(unsock);
        pair_delete(p);
    }
}

unsafe fn local_reactor(kind: c_int, body: impl FnOnce(Running<'static>)) {
    unsafe {
        let reactor = reactor_new(1024, kind);
        reactor.set_wait_exit(true);
        body(reactor);
        reactor_delete(reactor);
    }
}

unsafe fn epoll() {
    unsafe { local_reactor(TYPE_EPOLL, |r| reactor_test_func(r)) }
}

unsafe fn poll() {
    unsafe { local_reactor(TYPE_POLL, |r| reactor_test_func(r)) }
}

struct PollSocketState {
    sockets: [Sock; 2],
    dispatched_socket: Sock,
    replacement_socket: Sock,
    source_fd: c_int,
    replacement_count: c_int,
}

fn reuse_read(reactor: Running<'_>, event: &mut Event) -> bool {
    // SAFETY: the socket's object is the case's PollSocketState.
    unsafe {
        let socket = ev_socket(event);
        let state = &mut *(*socket).fields.attached_object::<PollSocketState>();
        let mut data = [0u8; 1];
        expect_eq!(sock_read(socket, &mut data), 1);
        state.dispatched_socket = socket;

        let other_socket = if socket == state.sockets[0] {
            state.sockets[1]
        } else {
            state.sockets[0]
        };
        expect_eq!(del(reactor, other_socket), SW_OK);
        // `other_socket->move_fd()`.
        let fd = handle(other_socket).fd();
        (*other_socket).fields.forget_descriptor();
        expect_eq!(dup2(state.source_fd, fd), fd);

        state.replacement_socket = SocketRecord::with_fd(fd, SW_FD_USER).into_raw();
        (*state.replacement_socket)
            .fields
            .attach_object(&raw mut state.replacement_count);
        expect_eq!(add(reactor, state.replacement_socket, SW_EVENT_READ), SW_OK);
    }
    true
}

fn count_user(_: Running<'_>, event: &mut Event) -> bool {
    // SAFETY: the socket's object is the state's replacement_count.
    unsafe { *(*ev_socket(event)).fields.attached_object::<c_int>() += 1 };
    true
}

unsafe fn poll_readiness_after_fd_reuse() {
    unsafe {
        let sockets = [
            unix_socket_for(SW_FD_STREAM, false, SOCK_STREAM),
            unix_socket_for(SW_FD_STREAM, false, SOCK_STREAM),
        ];
        assert!(ready(&sockets[0]));
        assert!(ready(&sockets[1]));

        let mut pipe_fds: [c_int; 2] = [0; 2];
        assert_eq!(pipe(pipe_fds.as_mut_ptr()), 0);

        let reactor = reactor_new(32, TYPE_POLL);
        (*fields(reactor)).once = true;

        let state = Box::into_raw(Box::new(PollSocketState {
            sockets: [sock(&sockets[0], false), sock(&sockets[1], false)],
            dispatched_socket: null_mut(),
            replacement_socket: null_mut(),
            source_fd: pipe_fds[0],
            replacement_count: 0,
        }));
        for &socket in &(*state).sockets {
            (*socket).fields.attach_object(state);
        }

        reactor_upstream::set_handlers(
            reactor,
            SW_FD_STREAM,
            Some(reuse_read),
            None,
            ConnectionDefault,
        );
        reactor_upstream::set_handlers(
            reactor,
            SW_FD_USER,
            Some(count_user),
            None,
            ConnectionDefault,
        );

        assert_eq!(add(reactor, (*state).sockets[0], SW_EVENT_READ), SW_OK);
        assert_eq!(add(reactor, (*state).sockets[1], SW_EVENT_READ), SW_OK);
        assert_eq!(sock_write(sock(&sockets[0], true), b"x"), 1);
        assert_eq!(sock_write(sock(&sockets[1], true), b"x"), 1);
        assert_eq!(swoole_rs_ffi::reactor_wait(reactor), Ok(()));

        assert_eq!((*state).replacement_count, 0);
        assert!(!(*state).dispatched_socket.is_null());
        assert!(!(*state).replacement_socket.is_null());

        // A local Reactor does not defer Socket::free(), so release sockets after the batch.
        assert_eq!(del(reactor, (*state).dispatched_socket), SW_OK);
        assert_eq!(del(reactor, (*state).replacement_socket), SW_OK);
        swoole_rs_ffi::upstream::socket_free(Some(OwnedSocket::from_socket(*handle(
            (*state).replacement_socket,
        ))));
        assert_eq!(close(pipe_fds[0]), 0);
        assert_eq!(close(pipe_fds[1]), 0);

        reactor_delete(reactor);
        drop(Box::from_raw(state));
        let [sockets0, sockets1] = sockets;
        pair_delete(sockets1);
        pair_delete(sockets0);
    }
}

/// `network::Socket s{}; s.fd = fd;`: records on upstream's stack, never freed.
fn fake_socket(fd: c_int) -> Sock {
    SocketRecord::over_fd(fd).into_raw()
}

unsafe fn poll_extra() {
    unsafe {
        let reactor = reactor_new(32, TYPE_POLL);

        let fake_sock1 = fake_socket(12345);
        let fake_sock2 = fake_socket(99999);

        assert_eq!(add(reactor, fake_sock1, SW_EVENT_READ), SW_OK);
        assert_eq!(add(reactor, fake_sock2, SW_EVENT_READ), SW_OK);

        assert_eq!(add(reactor, fake_sock1, SW_EVENT_READ), SW_ERR);

        assert_eq!(event_num(reactor), 2);

        assert_eq!(
            set(
                reactor,
                fake_sock2,
                SW_EVENT_READ | SW_EVENT_WRITE | SW_EVENT_ERROR
            ),
            SW_OK
        );

        assert_eq!(del(reactor, fake_sock2), SW_OK);
        assert_eq!(event_num(reactor), 1);

        let fake_sock3 = fake_socket(88888);

        assert_eq!(
            set(reactor, fake_sock3, SW_EVENT_READ | SW_EVENT_WRITE),
            SW_ERR
        );
        assert_eq!(last_error(), error(ErrorCode::SW_ERROR_SOCKET_NOT_EXISTS));

        assert_eq!(del(reactor, fake_sock3), SW_ERR);
        assert_eq!(last_error(), error(ErrorCode::SW_ERROR_SOCKET_NOT_EXISTS));

        let fake_socks: Vec<Sock> = (0..32).map(|i| fake_socket(i + 1024)).collect();
        for (i, &socket) in fake_socks.iter().enumerate() {
            assert_eq!(
                add(reactor, socket, SW_EVENT_READ),
                if i <= 30 { SW_OK } else { SW_ERR }
            );
        }
        for (i, &socket) in fake_socks.iter().enumerate().rev() {
            assert_eq!(del(reactor, socket), if i <= 30 { SW_OK } else { SW_ERR });
        }
        reactor_delete(reactor);
    }
}

/// The reactor whose end callback [`end_timed_out`] is (end callbacks take no argument).
static END_REACTOR: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

fn end_timed_out() {
    let reactor = END_REACTOR.load(Relaxed);
    // SAFETY: the reactor running its end callbacks.
    assert!(unsafe { (*ReactorPrepared::of(reactor).fields).timed_out });
}

extern "C" fn on_sigio(_: c_int) {}

/// `reactor->set_end_callback(id, fn)`, or `erase_end_callback(id)` without one.
unsafe fn set_end_callback(reactor: Running<'_>, id: c_int, f: Option<fn()>) {
    // SAFETY: the live reactor's state, which nothing else borrows meanwhile.
    let state = unsafe { &mut *reactor.as_ptr().cast::<ReactorState>() };
    swoole_rs_ffi::swr_v1_reactor_set_end(state, id, f);
}

unsafe fn poll_extra2() {
    unsafe {
        let reactor = reactor_new(32, TYPE_POLL);
        (*fields(reactor)).once = true;
        reactor.set_timeout_msec(10);
        END_REACTOR.store(reactor.as_ptr(), Relaxed);
        set_end_callback(reactor, PRIORITY_DEFER_TASK, Some(end_timed_out));
        assert_eq!(swoole_rs_ffi::reactor_wait(reactor), Ok(()));

        let handler: extern "C" fn(c_int) = on_sigio;
        let _ = swoole_rs_ffi::signal::swoole_signal_set_action(SIGIO, handler as usize, 0, 0);

        set_end_callback(reactor, PRIORITY_DEFER_TASK, None);
        reactor.set_timeout_msec(1000);

        let t = std::thread::spawn(|| {
            swoole_rs_ffi::signal_block_all();
            usleep(10000);
            kill(getpid(), SIGIO);
        });
        *__errno_location() = 0;
        assert_eq!(swoole_rs_ffi::reactor_wait(reactor), Ok(()));
        assert_eq!(errno(), EINTR);

        t.join().unwrap();
        reactor_delete(reactor);
    }
}

unsafe fn add_or_update() {
    unsafe {
        let p = unix_socket(true, SOCK_DGRAM);
        assert!(ready(&p));

        assert_eq!(
            swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
            Ok(())
        );
        assert!(!tg_reactor().is_null());

        let socket = sock(&p, false);
        assert!(event_api::add_or_update(handle(socket), Events::READ));
        assert!((*socket).fields.registered_for(Events::READ));

        assert!(event_api::add_or_update(handle(socket), Events::WRITE));
        assert!((*socket).fields.registered_for(Events::READ));
        assert!((*socket).fields.registered_for(Events::WRITE));

        let _ = swoole_rs_ffi::swoole_event_free();
        pair_delete(p);
    }
}

/// `[&count](void *) { count++; }`.
struct Increment(std::rc::Rc<std::cell::Cell<c_int>>);

impl event_api::Deferred for Increment {
    fn run(self) {
        self.0.set(self.0.get() + 1);
    }

    fn dispose(self) {}
}

unsafe fn defer_task() {
    unsafe {
        let _ = swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT);
        let reactor = tg();
        assert_eq!((*fields(reactor)).max_event_num, SW_REACTOR_MAXEVENTS);

        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        // `reactor->defer(fn)` on the thread's reactor, which `reactor` is.
        assert!(event_api::swoole_event_defer_value(Increment(count.clone())).is_ok());
        let _ = event_api::swoole_event_wait();
        assert_eq!(count.get(), 1);
        let _ = swoole_rs_ffi::swoole_event_free();
    }
}

static EVENT_LOOP_COUNT: AtomicI32 = AtomicI32::new(0);

fn future_task(data: &CStr) {
    assert_eq!(data, c"hello world");
    EVENT_LOOP_COUNT.fetch_add(1, Relaxed);
}

/// A task's `{callback, data}`.
struct Task(fn(&CStr), &'static CStr);

impl event_api::CycleTask for Task {
    fn run(self: std::rc::Rc<Self>) {
        (self.0)(self.1);
    }

    fn retire(self: std::rc::Rc<Self>) {}
}

/// `reactor->future_task` (`before`) or `idle_task` = `{callback, "hello world"}`.
unsafe fn set_task(reactor: Running<'_>, before: bool, callback: fn(&CStr)) {
    let task: Option<std::rc::Rc<dyn event_api::CycleTask>> =
        Some(std::rc::Rc::new(Task(callback, c"hello world")));
    // SAFETY: the live reactor's fields, which nothing else borrows meanwhile.
    let fields = unsafe { &mut *fields(reactor) };
    if before {
        fields.future_task = task;
    } else {
        fields.idle_task = task;
    }
}

unsafe fn cycle() {
    unsafe {
        local_reactor(TYPE_POLL, |reactor| {
            set_task(reactor, true, future_task);
            reactor_test_func(reactor);
            assert!(EVENT_LOOP_COUNT.load(Relaxed) > 0);
        })
    }
}

fn event_idle_callback(data: &CStr) {
    assert_eq!(data, c"hello world");
}

unsafe fn priority_idle_task() {
    unsafe {
        local_reactor(TYPE_POLL, |reactor| {
            set_task(reactor, false, event_idle_callback);
            reactor_test_func(reactor);
        })
    }
}

extern "C" fn hook_create(data: *mut c_void) {
    // SAFETY: the hook's data is the Reactor being created.
    assert_eq!(TYPE_POLL, unsafe {
        (*ReactorPrepared::of(data).fields).kind
    });
    REACTOR_CREATE_COUNT.fetch_add(1, Relaxed);
}

extern "C" fn hook_destroy(data: *mut c_void) {
    // SAFETY: the hook's data is the Reactor being destroyed.
    assert_eq!(TYPE_POLL, unsafe {
        (*ReactorPrepared::of(data).fields).kind
    });
    REACTOR_DESTROY_COUNT.fetch_add(1, Relaxed);
}

unsafe fn hook() {
    unsafe {
        REACTOR_CREATE_COUNT.store(0, Relaxed);
        REACTOR_DESTROY_COUNT.store(0, Relaxed);

        add_hook(swoole_rs_ffi::HookType::ON_REACTOR_CREATE, hook_create);
        add_hook(swoole_rs_ffi::HookType::ON_REACTOR_DESTROY, hook_destroy);

        local_reactor(TYPE_POLL, |reactor| reactor_test_func(reactor));

        assert_eq!(REACTOR_CREATE_COUNT.load(Relaxed), 1);
        assert_eq!(REACTOR_DESTROY_COUNT.load(Relaxed), 1);
    }
}

unsafe fn set_fd() {
    unsafe {
        let p = unix_socket(true, SOCK_DGRAM);
        for kind in [TYPE_EPOLL, TYPE_POLL] {
            let reactor = reactor_new(1024, kind);
            assert_eq!(add(reactor, sock(&p, false), SW_EVENT_READ), SW_OK);
            assert_eq!(set(reactor, sock(&p, false), SW_EVENT_WRITE), SW_OK);
            reactor_delete(reactor);
        }
        pair_delete(p);
    }
}

fn error_event_handler(reactor: Running<'_>, event: &mut Event) -> bool {
    // SAFETY: the reactor's ptr is test_error_event's retval.
    unsafe {
        expect_eq!(del(reactor, ev_socket(event)), SW_OK);
        reactor.set_running(false);
        *reactor.object().cast::<c_int>() >= SW_OK
    }
}

unsafe fn test_error_event(kind: c_int, mut retval: c_int) {
    unsafe {
        let mut p = pipe_pair(true);
        assert!(ready(&p));

        let reactor = reactor_new(1024, kind);
        swoole_rs_ffi::set_thread_reactor(reactor.as_ptr());

        reactor.set_object((&raw mut retval).cast());

        reactor_upstream::set_handlers(
            reactor,
            SW_FD_PIPE,
            None,
            None,
            Callback(error_event_handler),
        );

        add(reactor, sock(&p, true), SW_EVENT_ERROR);
        add(reactor, sock(&p, false), SW_EVENT_ERROR);

        socket_pair::close(&mut p, SW_PIPE_CLOSE_WORKER);
        assert_eq!(swoole_rs_ffi::reactor_wait(reactor), Ok(()));
        reactor_delete(reactor);
        swoole_rs_ffi::set_thread_reactor(null_mut());
        pair_delete(p);
    }
}

unsafe fn error_event() {
    unsafe {
        test_error_event(TYPE_EPOLL, SW_OK);
        test_error_event(TYPE_POLL, SW_OK);

        test_error_event(TYPE_EPOLL, SW_ERR);
        test_error_event(TYPE_POLL, SW_ERR);
    }
}

unsafe fn error_case() {
    unsafe {
        let p = unix_socket(true, SOCK_DGRAM);
        let worker = sock(&p, false);

        swoole_rs_ffi::swoole_set_print_backtrace_on_error(true);

        let reactor = reactor_new(1024, TYPE_EPOLL);
        assert_eq!(add(reactor, worker, SW_EVENT_READ), SW_OK);
        assert_eq!(add(reactor, worker, SW_EVENT_WRITE), SW_ERR);
        assert_eq!(errno(), EEXIST);

        // `network::Socket bad_sock;`: a record on upstream's stack, never freed.
        let bad_sock = SocketRecord::with_fd(dup(handle(worker).fd()), SW_FD_PIPE).into_raw();
        assert_eq!(del(reactor, bad_sock), SW_ERR);
        assert_eq!(last_error(), error(ErrorCode::SW_ERROR_EVENT_REMOVE_FAILED));

        assert_eq!(add(reactor, bad_sock, SW_EVENT_READ), SW_OK);
        close(handle(bad_sock).fd());

        #[expect(clippy::eq_op, reason = "upstream's input, base.cpp line 721")]
        let events = SW_EVENT_READ | SW_EVENT_READ;
        assert_eq!(set(reactor, bad_sock, events), SW_ERR);
        assert_eq!(errno(), EBADF);

        assert_eq!(del(reactor, bad_sock), SW_OK);

        reactor_delete(reactor);

        let reactor = reactor_new(1024, TYPE_POLL);
        assert_eq!(add(reactor, worker, SW_EVENT_READ), SW_OK);
        assert_eq!(del(reactor, worker), SW_OK);
        assert_eq!(del(reactor, worker), SW_ERR);
        assert_eq!(last_error(), error(ErrorCode::SW_ERROR_SOCKET_NOT_EXISTS));
        reactor_delete(reactor);
        pair_delete(p);
    }
}

unsafe fn drain_write_buffer() {
    unsafe {
        let mut p = unix_socket(true, SOCK_STREAM);
        assert!(ready(&p));

        assert_eq!(
            swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
            Ok(())
        );

        socket_pair::set_blocking(&mut p, false);
        let _ = socket_pair::unix_socket_set_buffer_size(&p, 65536);

        let data = random_data();

        let wsock = sock(&p, true);

        let n = event_api::event_write(handle(wsock), &data);
        assert_eq!(n, Some(data.len()));
        assert!(out_buffer_length(wsock) > 1024);

        let queued = out_buffer_length(wsock);
        swoole_rs_ffi::reactor_write::reactor_drain_write_buffer_until(tg(), handle(wsock), || {
            None
        });
        assert_eq!(out_buffer_length(wsock), queued);

        let rsock = sock(&p, false) as usize;
        std::thread::scope(|scope| {
            let t = scope.spawn(|| {
                usleep(10000);
                let rsock = rsock as Sock;
                let mut rbuf = vec![0u8; DATA_SIZE];
                let mut length = 0;
                loop {
                    let _ = handle(rsock).wait_event(1000, Events::READ);
                    let n = sock_read(rsock, &mut rbuf[length..]);
                    if n > 0 {
                        length += n as usize;
                        if length == rbuf.len() {
                            break;
                        }
                    }
                }
                assert!(rbuf == data);
            });

            swoole_rs_ffi::reactor_write::reactor_drain_write_buffer(tg(), handle(wsock));

            assert_eq!(event_api::swoole_event_wait(), Ok(()));
            assert!(!event_api::swoole_event_is_available());
            t.join().unwrap();
        });
        pair_delete(p);
    }
}

fn write_pkt(pair: *mut c_void) {
    // SAFETY: the timer's data is handle_fail's UnixSocket.
    unsafe { sock_write(sock(&*pair.cast::<SocketPair>(), true), PKT) };
}

fn fail_read(reactor: Running<'_>, event: &mut Event) -> bool {
    let mut buffer = [0u8; 16];
    // SAFETY: the event's socket, live during dispatch.
    unsafe {
        let socket = ev_socket(event);
        let n = sock_read(socket, &mut buffer);
        expect_eq!(n, PKT.len() as isize);
        expect_eq!(&buffer[..n.max(0) as usize], PKT);
        expect_eq!(del(reactor, socket), 0);

        expect_eq!(event_num(reactor), 0);
    }
    false
}

fn fail_write(reactor: Running<'_>, event: &mut Event) -> bool {
    // SAFETY: the socket's object is handle_fail's UnixSocket.
    unsafe {
        let socket = ev_socket(event);
        expect_eq!(set(reactor, socket, SW_EVENT_READ), 0);
        let pair = (*socket).fields.attached_object::<c_void>();
        assert!(swoole_rs_ffi::add_fn(10, false, move || write_pkt(pair)).is_some());
    }
    false
}

unsafe fn handle_fail() {
    unsafe {
        let p = unix_socket(true, SOCK_DGRAM);
        assert!(ready(&p));

        assert_eq!(
            swoole_rs_ffi::swoole_event_init(SW_EVENTLOOP_WAIT_EXIT),
            Ok(())
        );
        assert!(!tg_reactor().is_null());

        event_api::set_handlers(
            SW_FD_PIPE,
            Some(fail_read),
            Some(fail_write),
            ConnectionDefault,
        );

        let socket = sock(&p, false);
        (*socket)
            .fields
            .attach_object(ptr::from_ref::<SocketPair>(&p).cast_mut());

        assert!(event_api::event_add(handle(socket), Events::RDWR));

        assert_eq!(event_api::swoole_event_wait(), Ok(()));
        assert!(tg_reactor().is_null());
        pair_delete(p);
    }
}

const CASES: &[(&str, unsafe fn())] = &[
    ("create", create),
    ("create_failure", create_failure),
    ("set_handler", set_handler),
    ("wait", wait),
    ("get_missing_socket", get_missing_socket),
    ("write", write_case),
    ("wait_timeout", wait_timeout),
    ("wait_error", wait_error),
    ("writev", writev),
    ("write_2m", write_2m),
    ("bad_fd", bad_fd),
    ("epoll", epoll),
    ("poll", poll),
    (
        "poll_readiness_after_fd_reuse",
        poll_readiness_after_fd_reuse,
    ),
    ("poll_extra", poll_extra),
    ("poll_extra2", poll_extra2),
    ("add_or_update", add_or_update),
    ("defer_task", defer_task),
    ("cycle", cycle),
    ("priority_idle_task", priority_idle_task),
    ("hook", hook),
    ("set_fd", set_fd),
    ("error_event", error_event),
    ("error", error_case),
    ("drain_write_buffer", drain_write_buffer),
    ("handle_fail", handle_fail),
];

fn main() {
    let name = std::env::args().nth(1).expect("usage: main --list | NAME");
    if name == "--list" {
        for (case, _) in CASES {
            println!("reactor.{case}");
        }
        return;
    }
    let case = name.strip_prefix("reactor.").expect("reactor.NAME");
    let (_, body) = CASES
        .iter()
        .find(|(known, _)| *known == case)
        .expect("unknown case");
    // core-tests' main sets SwooleG.max_sockets = 20000 after swoole_init; swoole_init takes
    // it from the soft descriptor limit.
    // SAFETY: setrlimit(2) with a readable limit.
    unsafe {
        libc::setrlimit(
            RLIMIT_NOFILE,
            &libc::rlimit {
                rlim_cur: 20000,
                rlim_max: 20000,
            },
        )
    };
    swoole_rs_ffi::swoole_init();
    // SAFETY: the selected case runs after process initialization and before cleanup.
    unsafe { body() };
    swoole_rs_ffi::swoole_clean();
    if EXPECT_FAILED.load(Relaxed) {
        std::process::exit(1);
    }
}
