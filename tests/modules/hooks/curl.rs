use super::*;
use std::{cell::RefCell, ffi::CString, net::TcpListener};
use swoole_rs_curl_sys::{CURLOPT_URL, curl_easy_cleanup, curl_easy_init, curl_easy_setopt};

thread_local! {
    /// What the fake host saw, and whether its event loop runs.
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LOOP: Cell<bool> = const { Cell::new(true) };
}

fn log(entry: String) {
    LOG.with(|log| log.borrow_mut().push(entry));
}

fn take() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// Recording effects on the same owned socket records used by the native host.
mod recording {
    use super::{LOOP, Multi, log};
    use std::ffi::{c_long, c_void};
    use std::{cell::Cell, ptr};
    use swoole_rs_corebase::reactor::{ChangeOp, SocketFields};
    use swoole_rs_corebase::tls::event_socket::EventSocket;

    pub(super) static OPS: crate::host::Ops = crate::host::Ops {
        event_available,
        install_handlers: || (),
        socket_new: |fd| {
            log(format!("new {fd}"));
            (crate::host::NATIVE.socket_new)(fd)
        },
        socket_add: |socket, events| {
            log(format!("add {events}"));
            socket
                .socket()
                .edit(|record| record.note_change(ChangeOp::Add, events));
            true
        },
        socket_set: |socket, events| {
            log(format!("set {events}"));
            socket
                .socket()
                .edit(|record| record.note_change(ChangeOp::Set, events));
            true
        },
        socket_del: |socket| {
            log("del".into());
            socket.socket().edit(SocketFields::note_deregistered);
            true
        },
        socket_release: |socket: EventSocket| {
            log("free".into());
            socket.release();
        },
        timer_available: || true,
        timer_add,
        timer_del,
        current,
        current_cid,
        yield_,
        wake,
        defer,
    };

    pub(crate) fn event_available() -> bool {
        LOOP.with(Cell::get)
    }
    #[expect(clippy::unnecessary_wraps, reason = "the host's signature")]
    pub(crate) fn timer_add(ms: c_long, _multi: &Multi) -> Option<swoole_rs_corebase::timer::Held> {
        log(format!("timer {ms}"));
        Some(swoole_rs_corebase::timer::Held::detached(1))
    }
    pub(crate) fn timer_del(_timer: swoole_rs_corebase::timer::Held) {
        log("timer del".into());
    }
    pub(crate) fn current() -> *mut c_void {
        ptr::null_mut()
    }
    pub(crate) fn current_cid() -> c_long {
        -1
    }
    pub(crate) fn yield_(
        _co: *mut c_void,
        _deadline: swoole_rs_corebase::timer::Deadline,
        _arm: &mut dyn FnMut(swoole_rs_corebase::coroutine::Waker),
    ) -> bool {
        false
    }
    pub(crate) fn wake(_waker: swoole_rs_corebase::coroutine::Waker) {}
    /// Holds a reference for the wake-up, as the real one does; the test's
    /// `deliver` plays the wake-up's run with it.
    pub(crate) fn defer(multi: &Multi) {
        log("defer".into());
        unsafe { std::rc::Rc::increment_strong_count(multi) };
    }
}

/// An easy handle for `url`, with its Swoole handle.
fn easy(url: &str) -> *mut CURL {
    let cp = curl_easy_init();
    let url = CString::new(url).unwrap();
    unsafe { curl_easy_setopt(cp, CURLOPT_URL, url.as_ptr()) };
    swr_v1_curl_create_handle(Easy(cp, PhantomData));
    cp
}

fn close(cp: *mut CURL) {
    swr_v1_curl_destroy_handle(Retired(Easy(cp, PhantomData)));
    assert!(
        swr_v1_curl_get_handle(Easy(cp, PhantomData)).is_null(),
        "destroyed"
    );
    unsafe { curl_easy_cleanup(cp) };
}

fn new_multi() -> &'static Multi {
    unsafe { &*Rc::into_raw(Multi::with_host(&recording::OPS)) }
}

fn free(multi: &Multi) {
    swr_v1_curl_multi_free(Some(Released(ptr::NonNull::from(multi))));
}

/// Runs the wake-up the recording host queued, with the reference it holds.
fn deliver(multi: &Multi) {
    unsafe { Rc::from_raw(multi) }.deliver_wake_up();
}

fn raw(multi: &Multi) -> *mut Multi {
    ptr::from_ref(multi).cast_mut()
}

#[test]
fn poll_actions_map_to_reactor_events() {
    assert_eq!(events(CURL_POLL_IN), Events::READ, "in");
    assert_eq!(events(CURL_POLL_OUT), Events::WRITE, "out");
    assert_eq!(
        events(CURL_POLL_INOUT),
        Events::READ | Events::WRITE,
        "inout"
    );
    assert_eq!(events(CURL_POLL_REMOVE), Events::NONE, "remove");
    assert_eq!(
        poll_events(Events::READ | Events::WRITE),
        libc::POLLIN | libc::POLLOUT,
        "poll"
    );
    assert_eq!(select_bits(libc::POLLHUP), CURL_CSELECT_IN, "hangup reads");
    assert_eq!(
        select_bits(libc::POLLNVAL | libc::POLLOUT),
        CURL_CSELECT_ERR | CURL_CSELECT_OUT,
        "error"
    );
}

#[test]
fn a_handle_survives_reset_and_is_destroyed() {
    let cp = easy("http://127.0.0.1/");
    let handle = swr_v1_curl_get_handle(Easy(cp, PhantomData));
    assert!(!handle.is_null(), "created");
    swoole_curl_easy_reset(Idle(Easy(cp, PhantomData)));
    assert_eq!(
        swr_v1_curl_get_handle(Easy(cp, PhantomData)),
        handle,
        "kept across reset"
    );
    close(cp);
}

#[test]
fn exec_without_a_coroutine_asks_cxx_for_the_fatal_error() {
    LOOP.with(|on| on.set(true));
    take();
    let cp = easy("http://127.0.0.1:1/");
    let handle = owner(Easy(cp, PhantomData)).unwrap();
    let multi = new_multi();
    assert_eq!(
        swr_v1_curl_multi_exec(multi, &handle),
        EXEC_NEEDS_COROUTINE,
        "needs one"
    );
    assert_eq!(
        handle.multi().map(|multi| Rc::as_ptr(&multi)),
        Some(raw(multi).cast_const()),
        "left in the multi"
    );
    assert_eq!(
        take().first().map(String::as_str),
        Some("timer 1"),
        "curl's immediate timeout"
    );
    assert_eq!(multi.remove_handle(&handle), CURLM_OK, "removed");
    assert!(handle.multi().is_none(), "detached");
    free(multi);
    close(cp);
}

/// A transfer to a server that accepts and never answers, performed until
/// curl watches its socket.
struct Transfer {
    _listener: TcpListener,
    cp: *mut CURL,
    handle: *mut Handle,
    multi: &'static Multi,
}

fn transfer() -> Transfer {
    LOOP.with(|on| on.set(true));
    take();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let cp = easy(&format!("http://{}/", listener.local_addr().unwrap()));
    let handle = swr_v1_curl_get_handle(Easy(cp, PhantomData));
    let multi = new_multi();
    assert_eq!(multi.add_handle(unsafe { &*handle }), CURLM_OK, "added");
    for _ in 0..100 {
        assert_eq!(multi.perform(), CURLM_OK, "performed");
        if !multi.sockets.with_taken(|sockets| sockets.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        multi.timer_callback.set(true);
    }
    assert_eq!(multi.running.get(), 1, "running");
    assert_eq!(
        multi.sockets.with_taken(|sockets| sockets.len()),
        1,
        "one socket"
    );
    assert!(
        take().iter().any(|entry| entry.starts_with("new ")),
        "made a reactor socket"
    );
    Transfer {
        _listener: listener,
        cp,
        handle,
        multi,
    }
}

impl Transfer {
    fn finish(self) {
        assert_eq!(
            self.multi.remove_handle(unsafe { &*self.handle }),
            CURLM_OK,
            "removed"
        );
        assert!(
            take().contains(&"free".to_string()),
            "socket freed with the transfer"
        );
        assert!(
            self.multi.sockets.with_taken(|sockets| sockets.is_empty()),
            "no sockets"
        );
        assert_eq!(self.multi.ready(), 0, "no active socket");
        free(self.multi);
        close(self.cp);
    }
}

#[test]
fn perform_registers_the_transfer_socket_and_removal_frees_it() {
    transfer().finish();
}

#[test]
fn a_waiterless_socket_event_leaves_the_reactor() {
    let transfer = transfer();
    let multi = transfer.multi;
    let socket = multi
        .sockets
        .with_taken(|sockets| Rc::as_ptr(sockets.values().next().unwrap()).cast_mut());
    socket_event(unsafe { &*socket }, CURL_CSELECT_IN);
    assert_eq!(take(), ["del"], "no waiter: out of the reactor");
    multi.selector_prepare();
    assert_eq!(take().len(), 1, "back in before waiting");
    multi
        .co
        .set(Waiter::running(ptr::dangling_mut::<u8>().cast(), -1));
    assert_eq!(
        multi.co.get().map(|waiter| waiter.cid),
        Some(-1),
        "the waiter's id"
    );
    socket_event(unsafe { &*socket }, CURL_CSELECT_IN);
    socket_event(unsafe { &*socket }, CURL_CSELECT_OUT);
    assert_eq!(take(), ["defer"], "one deferred wake-up");
    assert_eq!(multi.ready(), 1, "one active socket");
    assert_eq!(
        unsafe { (*socket).bitmask.get() } & (CURL_CSELECT_IN | CURL_CSELECT_OUT),
        CURL_CSELECT_IN | CURL_CSELECT_OUT,
        "both events"
    );
    multi.co.set(None);
    deliver(multi);
    assert!(!multi.defer_callback.get(), "wake-up done");
    assert!(take().is_empty(), "not released: nothing closed");
    transfer.finish();
}

#[test]
fn a_multi_freed_with_a_queued_wake_up_is_freed_by_the_wake_up() {
    LOOP.with(|on| on.set(true));
    let multi = new_multi();
    assert_eq!(handle_timeout(ptr::null_mut(), 0, multi), 0, "a timer");
    multi
        .co
        .set(Waiter::running(ptr::dangling_mut::<u8>().cast(), -1));
    multi.callback(None);
    multi.co.set(None);
    assert_eq!(take(), ["timer 1", "defer"], "a queued wake-up");
    free(multi);
    assert!(multi.released.get(), "released, not freed");
    multi.timer_callback.set(false);
    multi.callback(None);
    assert!(
        !multi.timer_callback.get(),
        "a released multi ignores events"
    );
    assert!(take().is_empty(), "the timer stays until the wake-up");
    deliver(multi);
    assert_eq!(take(), ["timer del"], "the wake-up frees it");
}

#[test]
fn timeouts_without_an_event_loop_fail() {
    LOOP.with(|on| on.set(false));
    take();
    let multi = new_multi();
    assert_eq!(handle_timeout(ptr::null_mut(), 0, multi), -1, "no loop");
    LOOP.with(|on| on.set(true));
    assert_eq!(handle_timeout(ptr::null_mut(), 0, multi), 0, "a loop");
    assert_eq!(handle_timeout(ptr::null_mut(), -1, multi), 0, "cancel");
    assert_eq!(
        take(),
        ["timer 1", "timer del"],
        "zero waits 1 ms; -1 deletes it"
    );
    assert_eq!(
        handle_timeout(ptr::null_mut(), -1, multi),
        0,
        "nothing to cancel"
    );
    assert_eq!(
        take(),
        ["timer 1000"],
        "-1 without a timer polls in a second"
    );
    free(multi);
}

#[test]
fn freeing_a_native_watch_preserves_the_curl_owned_descriptor() {
    use std::os::fd::AsRawFd;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = host::ReactorSocket::new(listener.as_raw_fd(), &host::NATIVE);
    assert!(socket.removed());
    assert!(!socket.has_interest());
    socket.free();
    socket.free();
    assert!(listener.local_addr().is_ok(), "curl still owns the fd");
}
