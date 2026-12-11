use super::*;
use std::os::fd::AsRawFd;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
#[cfg_attr(miri, ignore = "Miri has no socket options on a socketpair")]
fn failed_completion_retains_cancellation_until_and_after_teardown() {
    crate::register_upper_layer();
    let mut pipe = unix_socket_for(FD_AIO, false, libc::SOCK_STREAM);
    let endpoint = Endpoint::new(pipe.master_end().unwrap().fd()).unwrap();
    let event = Dispatched::register(AsyncEvent::empty(), &endpoint).unwrap();
    let held = event.clone();
    crate::sys::shutdown(pipe.worker_end().unwrap().fd(), libc::SHUT_RD).unwrap();
    assert!(!event.send());
    assert_eq!(lock(&endpoint.pending).events.len(), 1);
    held.cancel();
    assert_eq!(held.snapshot().canceled.load(Relaxed), 1);
    endpoint.stop(None);
    assert_eq!(
        Arc::strong_count(&held.0),
        1,
        "all transport owners released"
    );
    held.cancel();
    assert_eq!(held.snapshot().canceled.load(Relaxed), 1);
    assert!(Dispatched::register(AsyncEvent::empty(), &endpoint).is_none());
    drop(&mut pipe);
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no socket options on a socketpair")]
fn full_completion_pipe_teardown_unblocks_its_writer() {
    crate::register_upper_layer();
    let mut pipe = unix_socket_for(FD_AIO, false, libc::SOCK_STREAM);
    let endpoint = Endpoint::new(pipe.master_end().unwrap().fd()).unwrap();
    while crate::sys::send(endpoint.stream.as_raw_fd(), &[0; 4096], libc::MSG_DONTWAIT).is_some() {}
    while crate::sys::send(endpoint.stream.as_raw_fd(), &[0], libc::MSG_DONTWAIT).is_some() {}
    assert_eq!(crate::sys::errno(), libc::EAGAIN);
    let event = Dispatched::register(AsyncEvent::empty(), &endpoint).unwrap();
    let held = event.clone();
    let token = event.into_worker();
    let worker = std::thread::spawn(move || Dispatched::from_worker(token).send());
    let deadline = Instant::now() + Duration::from_secs(5);
    while endpoint.writer.try_lock().is_ok() {
        assert!(Instant::now() < deadline, "worker never entered its write");
        std::thread::yield_now();
    }
    let (done, stopped) = mpsc::channel();
    let stopping = endpoint.clone();
    let closer = std::thread::spawn(move || {
        stopping.stop(None);
        done.send(()).unwrap();
    });
    stopped.recv_timeout(Duration::from_secs(5)).unwrap();
    closer.join().unwrap();
    assert!(!worker.join().unwrap());
    assert_eq!(Arc::strong_count(&held.0), 1);
    assert_eq!(held.snapshot().canceled.load(Relaxed), 1);
    assert!(lock(&endpoint.pending).events.is_empty());
    drop(&mut pipe);
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no socket options on a socketpair")]
fn stopping_one_completion_endpoint_preserves_another() {
    crate::register_upper_layer();
    let mut pipes = [
        unix_socket_for(FD_AIO, false, libc::SOCK_STREAM),
        unix_socket_for(FD_AIO, false, libc::SOCK_STREAM),
    ];
    let first = Endpoint::new(pipes[0].master_end().unwrap().fd()).unwrap();
    let second = Endpoint::new(pipes[1].master_end().unwrap().fd()).unwrap();
    let event = Dispatched::register(AsyncEvent::empty(), &first).unwrap();
    let held = event.clone();
    assert!(event.send());
    first.stop(None);
    assert_eq!(Arc::strong_count(&held.0), 1, "unread completion reclaimed");
    assert_eq!(held.snapshot().canceled.load(Relaxed), 1);
    let event = Dispatched::register(AsyncEvent::empty(), &second).unwrap();
    let held = event.clone();
    assert!(event.send());
    let mut fragment = Vec::new();
    let mut bytes = [0; 128 * size_of::<usize>()];
    let tokens = pool_complete(
        pipes[1].worker_end().unwrap().fd(),
        &mut fragment,
        &mut bytes,
    )
    .unwrap();
    assert_eq!(tokens.len(), 1);
    second.complete(usize::from_ne_bytes(tokens[0]));
    assert_eq!(Arc::strong_count(&held.0), 1);
    assert_eq!(held.snapshot().canceled.load(Relaxed), 0);
    second.stop(None);
    for pipe in &mut pipes {
        drop(pipe);
    }
}

struct Blocked {
    started: mpsc::Sender<()>,
    release: Mutex<mpsc::Receiver<()>>,
}

extern "C" fn blocked(event: &mut AsyncEvent) {
    let state = unsafe { Arc::from_raw(event.object().cast::<Blocked>()) };
    state.started.send(()).unwrap();
    lock(&state.release)
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
}

extern "C" fn forbidden(_: &mut AsyncEvent) {
    panic!("a withdrawn queued handler ran");
}

struct Origin {
    thread: std::thread::ThreadId,
    callbacks: std::sync::atomic::AtomicUsize,
}

extern "C" fn on_origin(event: &AsyncEvent) {
    let state = unsafe { &*event.object().cast::<Origin>() };
    assert_eq!(std::thread::current().id(), state.thread);
    state.callbacks.fetch_add(1, Relaxed);
}

fn in_pool_subprocess() -> bool {
    const CHILD: &str = "SWR_AIO_TEARDOWN_CHILD";
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            std::thread::current().name().unwrap(),
            "--nocapture",
        ])
        .env(CHILD, "1")
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            return false;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("reactor teardown or the surviving reactor stalled");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[cfg_attr(miri, ignore = "isolates the process-wide worker pool in a subprocess")]
fn reactor_teardown_joins_its_jobs_while_another_reactor_keeps_the_pool() {
    if !in_pool_subprocess() {
        return;
    }
    crate::register_upper_layer();
    crate::swr_v1_core_set_aio_core_worker_num(1);
    crate::swr_v1_core_set_aio_worker_num(1);
    crate::reactor::swoole_event_init(1).unwrap();
    crate::reactor::reactor_upstream::set_handlers(
        crate::reactor::event_api::running().unwrap(),
        FD_AIO,
        Some(callback),
        None,
        crate::reactor::ErrorHandler::ConnectionDefault,
    );
    assert!(!ensure().is_null());
    let (started, running) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let (close, closing) = mpsc::channel();
    let (queued, ready) = mpsc::channel();
    let (stopped, done) = mpsc::channel();
    let reactor = std::thread::spawn(move || {
        crate::reactor::swoole_event_init(1).unwrap();
        let state = Arc::new(Blocked {
            started,
            release: Mutex::new(released),
        });
        let mut held = vec![
            dispatch(&AsyncEvent::new(
                Arc::into_raw(state).cast_mut().cast(),
                Some(blocked),
                None,
            ))
            .unwrap(),
        ];
        for _ in 0..32 {
            held.push(dispatch(&AsyncEvent::new(ptr::null_mut(), Some(forbidden), None)).unwrap());
        }
        queued.send(()).unwrap();
        closing.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(crate::reactor::swoole_event_free());
        for event in held {
            assert_eq!(event.snapshot().canceled.load(Relaxed), 1);
            assert_eq!(
                Arc::strong_count(&event.0),
                1,
                "event reclaimed exactly once"
            );
        }
        stopped.send(()).unwrap();
    });
    running.recv_timeout(Duration::from_secs(5)).unwrap();
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    close.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while stats().unwrap().2 != 0 {
        assert!(Instant::now() < deadline, "queued work was not withdrawn");
        std::thread::yield_now();
    }
    assert!(
        done.try_recv().is_err(),
        "teardown must wait for its active handler"
    );
    release.send(()).unwrap();
    done.recv_timeout(Duration::from_secs(5)).unwrap();
    reactor.join().unwrap();
    let state = Origin {
        thread: std::thread::current().id(),
        callbacks: std::sync::atomic::AtomicUsize::new(0),
    };
    let held = dispatch(&AsyncEvent::new(
        (&raw const state).cast_mut().cast(),
        None,
        Some(on_origin),
    ))
    .unwrap();
    crate::reactor::event_api::swoole_event_wait().unwrap();
    assert_eq!(state.callbacks.load(Relaxed), 1);
    assert_eq!(Arc::strong_count(&held.0), 1);
    if !crate::reactor::event_api::swr_v1_event_current().is_null() {
        assert!(crate::reactor::swoole_event_free());
    }
}

#[test]
#[cfg_attr(miri, ignore = "isolates the process-wide worker pool in a subprocess")]
fn reactor_teardown_leaves_pending_retirement_to_the_shared_pool() {
    check_retirement(false);
}

#[test]
#[cfg_attr(miri, ignore = "isolates the process-wide worker pool in a subprocess")]
fn workers_join_retirees_without_notifying_idle_reactors() {
    check_retirement(true);
}

fn check_retirement(join_before_close: bool) {
    if !in_pool_subprocess() {
        return;
    }
    crate::register_upper_layer();
    crate::swr_v1_core_set_aio_core_worker_num(1);
    crate::swr_v1_core_set_aio_worker_num(2);
    crate::swr_v1_core_set_aio_max_idle_time(0.01);
    crate::reactor::swoole_event_init(1).unwrap();
    assert!(!ensure().is_null());

    let (ready, default_ready) = mpsc::channel();
    let (resume, waiting) = mpsc::channel();
    let default = std::thread::spawn(move || {
        crate::reactor::swoole_event_init(1).unwrap();
        assert!(!ensure().is_null());
        ready.send(()).unwrap();
        waiting.recv_timeout(Duration::from_secs(5)).unwrap();
        // Neither parking the retiring worker nor joining it posts a pipe token.
        let fd = with_current(|threads| threads.pipe.worker_end().unwrap().fd()).unwrap();
        let mut read = [libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        }];
        assert_eq!(crate::sys::poll(&mut read, 0).unwrap(), 0);
        assert_eq!(
            pending_release_worker_num(),
            usize::from(!join_before_close)
        );
        assert_eq!(stats().unwrap().0, 0);
        let mut events = 1;
        assert!(pending(&mut events));
        assert_eq!(events, 0);
        assert!(crate::reactor::swoole_event_free());
    });
    default_ready.recv_timeout(Duration::from_secs(5)).unwrap();
    let (started, running) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let core = Arc::new(Blocked {
        started,
        release: Mutex::new(released),
    });
    let _core = dispatch(&AsyncEvent::new(
        Arc::into_raw(core).cast_mut().cast(),
        Some(blocked),
        None,
    ))
    .unwrap();
    running.recv_timeout(Duration::from_secs(5)).unwrap();
    let _extra = dispatch(&AsyncEvent::empty()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while pending_release_worker_num() == 0 {
        assert!(Instant::now() < deadline, "extra worker did not retire");
        std::thread::yield_now();
    }
    if join_before_close {
        release.send(()).unwrap();
        wait_for_join(deadline);
    }
    resume.send(()).unwrap();
    default.join().unwrap();
    if !join_before_close {
        assert_eq!(pending_release_worker_num(), 1);
        release.send(()).unwrap();
        wait_for_join(deadline);
    }
    assert_eq!(stats().unwrap().1, 1, "only the core worker remains");
    assert!(crate::reactor::swoole_event_free());
}

fn wait_for_join(deadline: Instant) {
    while pending_release_worker_num() != 0 {
        assert!(Instant::now() < deadline, "core did not join the retiree");
        std::thread::yield_now();
    }
    assert_eq!(pool_activity().released, 1);
}
