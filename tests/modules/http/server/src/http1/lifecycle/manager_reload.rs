//! Final-tag process manager cases from core-tests/src/server/server.cpp.
use super::*;
use swoole_rs_corebase::timer::del_id;

fn server(
    events: u32,
    tasks: u32,
    timeout: u32,
    asynchronous: bool,
    coroutine_tasks: bool,
) -> Server {
    let serv = Server::new(MODE_PROCESS);
    serv.config().worker_num.set(events);
    serv.config().task_worker_num.set(tasks);
    serv.config().reload_async.set(asynchronous);
    serv.config().max_wait_time.set(timeout);
    serv.config().task_enable_coroutine.set(coroutine_tasks);
    counter_init();
    assert!(serv.add_port(SW_SOCK_TCP, TEST_HOST, 0).is_some());
    assert_eq!(serv.create(), SW_OK);
    serv.set_callback(Callback::Receive(status_callback!(receive_ok)));
    if tasks > 0 {
        serv.set_callback(Callback::Task(status_callback!(task_ok)));
    }
    serv.set_callback(Callback::AfterReload(|_| {
        counter_incr(25, 1);
    }));
    serv
}

fn run(serv: Server) {
    assert_eq!(serv.start(), SW_OK);
    assert_eq!(counter_get(31), 0, "watchdog expired");
    assert_eq!(counter_get(26), 0, "manager or worker callback failed");
    assert_no_failure();
    serv.delete();
}

fn request(serv: view::Server<'_>, all: bool) {
    if !manager::native::reload(serv, all) {
        counter_incr(26, 1);
    }
}

fn snapshot(serv: view::Server<'_>, slot: usize) {
    for i in 0..4u16 {
        counter_set(slot + usize::from(i), serv.worker_record(i).unwrap().pid());
    }
}

fn test_reload_all_workers(coroutines: bool) {
    let serv = server(2, 2, 1, true, coroutines);
    serv.set_callback(Callback::WorkerStart(|_, w| {
        counter_set(8 + w.id() as usize, pid());
        counter_incr(w.id() as usize, 1);
    }));
    serv.set_callback(Callback::BeforeReload(|_| {
        counter_incr(24, 1);
    }));
    serv.set_callback(Callback::ManagerStart(|s| {
        let serv = Server(s.raw());
        _ = case::schedule(10, true, move |held| {
            if (0..4).all(|i| counter_get(i) == 1) {
                del_id(held);
                snapshot(serv.view(), 4);
                if swoole_rs_corebase::sys::kill(master_pid(serv), SIGUSR2).is_err() {
                    counter_incr(26, 1);
                }
            }
        });
    }));
    serv.set_callback(Callback::AfterReload(|s| {
        if counter_incr(25, 1) == 1 {
            let serv = Server(s.raw());
            _ = case::schedule(10, true, move |held| {
                if counter_get(2) == 2 && counter_get(3) == 2 {
                    del_id(held);
                    snapshot(serv.view(), 12);
                    if swoole_rs_corebase::sys::kill(master_pid(serv), SIGUSR1).is_err() {
                        counter_incr(26, 1);
                    }
                }
            });
        }
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || {
            counter_get(25) == 2 && [0, 1, 2, 3].map(counter_get) == [2, 2, 3, 3]
        });
    }));
    run(serv);
    assert_eq!([24, 25].map(counter_get), [2, 2]);
    for i in 0..4 {
        assert_eq!(counter_get(i), if i < 2 { 2 } else { 3 });
        assert!(counter_get(4 + i) > 0);
        assert_ne!(counter_get(8 + i), counter_get(4 + i));
        if i < 2 {
            assert_eq!(counter_get(12 + i), counter_get(4 + i));
        } else {
            assert_ne!(counter_get(12 + i), counter_get(4 + i));
            assert_ne!(counter_get(8 + i), counter_get(12 + i));
        }
    }
}

fn reload_all_workers() {
    test_reload_all_workers(true);
}
fn reload_all_workers2() {
    test_reload_all_workers(false);
}

extern "C" fn reload_on_child_exit(_: c_int) {
    if counter_incr(10, 1) == 1 {
        let serv = Server(swoole_rs_corebase::swr_v1_core_server());
        request(serv.view(), counter_get(9) == 0);
    }
}

fn test_reload_reaped_worker(task_only: bool) {
    use swoole_rs_corebase::process::signal_upstream::{self, Handler};
    let serv = server(1, 1, 1, false, false);
    counter_set(9, i32::from(task_only));
    serv.set_callback(Callback::WorkerStart(|_, w| {
        if counter_incr(w.id() as usize, 1) == 1 && w.id() == 0 {
            while counter_get(8) == 0 {
                sleep(0.001);
            }
            // SAFETY: end only this forked worker, without parent cleanup.
            unsafe { _exit(0) }
        }
    }));
    serv.set_callback(Callback::ManagerStart(|s| {
        _ = signal_upstream::set(libc::SIGCHLD, Handler::new(reload_on_child_exit), true);
        counter_set(8, 1);
        let child = s.worker_record(0).unwrap().pid();
        let mut info = std::mem::MaybeUninit::uninit();
        // Observe the exit but leave it for the manager's first wait.
        loop {
            // SAFETY: waitid writes to valid siginfo storage and leaves the child waitable.
            if unsafe {
                libc::waitid(
                    libc::P_PID,
                    child.cast_unsigned(),
                    info.as_mut_ptr(),
                    libc::WEXITED | libc::WNOWAIT,
                )
            } == 0
            {
                break;
            }
            if std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                counter_incr(26, 1);
                break;
            }
        }
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || [0, 1, 25].map(counter_get) == [2, 2, 1]);
    }));
    run(serv);
    assert_eq!([0, 1, 25].map(counter_get), [2, 2, 1]);
}

fn reload_reaped_worker_task_only() {
    test_reload_reaped_worker(true);
}
fn reload_reaped_worker_sync() {
    test_reload_reaped_worker(false);
}

fn reload_task_during_worker_start() {
    let serv = server(1, 1, 1, true, false);
    serv.set_callback(Callback::WorkerStart(|_, w| {
        if counter_incr(w.id() as usize, 1) == 1 && w.id() == 1 {
            counter_set(8, 1);
            while !swoole_rs_corebase::process::methods::worker_is_shutdown() {
                sleep(0.001);
            }
            counter_set(9, 1);
        }
    }));
    serv.set_callback(Callback::ManagerStart(|s| {
        let serv = Server(s.raw());
        _ = case::schedule(10, true, move |held| {
            if counter_get(8) != 0 {
                del_id(held);
                request(serv.view(), false);
            }
        });
    }));
    serv.set_callback(Callback::WorkerError(|_, _, _| {
        counter_incr(26, 1);
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || {
            counter_get(25) == 1 && counter_get(1) == 2
        });
    }));
    run(serv);
    assert_eq!([9, 1, 25].map(counter_get), [1, 2, 1]);
}

fn reload_from_manager_callbacks() {
    let serv = server(1, 1, 0, true, false);
    serv.set_callback(Callback::WorkerStart(|_, w| {
        counter_incr(w.id() as usize, 1);
    }));
    serv.set_callback(Callback::ManagerStart(|s| {
        while Server(s.raw()).config().running.load(Ordering::Relaxed)
            && (counter_get(0) < 1 || counter_get(1) < 1)
        {
            sleep(0.001);
        }
        request(s, false);
    }));
    serv.set_callback(Callback::AfterReload(|s| {
        if counter_incr(25, 1) == 1 {
            while Server(s.raw()).config().running.load(Ordering::Relaxed) && counter_get(1) < 2 {
                sleep(0.001);
            }
            request(s, true);
        }
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || [0, 1, 25].map(counter_get) == [2, 3, 2]);
    }));
    run(serv);
    assert_eq!([0, 1, 25].map(counter_get), [2, 3, 2]);
}

fn record_generation(_: view::Server<'_>, w: Worker<'_>) {
    if counter_incr(w.id() as usize, 1) == 1 {
        counter_set(4 + w.id() as usize, pid());
    }
}

fn reload_workers_sequential() {
    let serv = server(3, 0, 1, false, false);
    serv.set_callback(Callback::WorkerStart(record_generation));
    serv.set_callback(Callback::WorkerError(|_, _, _| {
        counter_incr(26, 1);
    }));
    serv.set_callback(Callback::WorkerStop(|s, w| {
        let id = w.id() as usize;
        if counter_get(4 + id) == pid() {
            counter_set(8 + id, 1);
            while Server(s.raw()).config().running.load(Ordering::Relaxed)
                && counter_get(12 + id) == 0
            {
                sleep(0.001);
            }
        }
    }));
    serv.set_callback(Callback::ManagerStart(|s| {
        let serv = Server(s.raw());
        _ = case::schedule(10, true, move |held| {
            if counter_get(24) == 0 {
                if (0..3).all(|i| counter_get(i) >= 1) {
                    counter_set(24, 1);
                    request(serv.view(), true);
                }
                return;
            }
            let current = usize::try_from(counter_get(20)).unwrap();
            if current == 3 {
                del_id(held);
                return;
            }
            if counter_get(8 + current) == 0 {
                return;
            }
            for next in current + 1..3 {
                if counter_get(8 + next) != 0 || counter_get(next) != 1 {
                    counter_incr(26, 1);
                }
            }
            signal(pid(), libc::SIGIO);
            if counter_incr(21, 1) == 5 {
                counter_set(12 + current, 1);
                counter_incr(20, 1);
                counter_set(21, 0);
            }
        });
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || {
            [0, 1, 2, 25].map(counter_get) == [2, 2, 2, 1]
        });
    }));
    run(serv);
    assert_eq!([20, 25].map(counter_get), [3, 1]);
}

fn reload_async_detached_workers() {
    let serv = server(3, 0, 1, true, false);
    serv.set_callback(Callback::WorkerStart(record_generation));
    serv.set_callback(Callback::WorkerError(|_, _, _| {
        counter_incr(26, 1);
    }));
    serv.set_callback(Callback::WorkerStop(|_, w| {
        let id = w.id() as usize;
        if pid() == counter_get(4 + id) {
            counter_set(8 + id, 1);
            let deadline = now() + 5.0;
            while counter_get(12) == 0 && now() < deadline {
                sleep(0.001);
            }
        }
    }));
    serv.set_callback(Callback::ManagerStart(|s| {
        let serv = Server(s.raw());
        _ = case::schedule(10, true, move |held| {
            if [0, 1, 2].map(counter_get) == [1, 1, 1] {
                del_id(held);
                request(serv.view(), true);
            }
        });
    }));
    serv.set_callback(Callback::AfterReload(|s| {
        counter_incr(25, 1);
        let serv = Server(s.raw());
        _ = case::schedule(10, true, move |held| {
            if !serv.view().registry().has_detached() {
                del_id(held);
                counter_set(29, 1);
            }
        });
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || {
            if counter_get(28) == 0 {
                if counter_get(25) != 1
                    || !(0..3).all(|i| counter_get(i) == 2 && counter_get(8 + i) != 0)
                {
                    return false;
                }
                for i in 0..3 {
                    if swoole_rs_corebase::sys::kill(counter_get(4 + i), 0).is_err() {
                        counter_incr(26, 1);
                    }
                }
                counter_set(28, 1);
                counter_set(12, 1);
            }
            counter_get(29) == 1
        });
    }));
    run(serv);
    assert_eq!([25, 28, 29].map(counter_get), [1, 1, 1]);
}

fn manager_signal_in_forked_child() {
    let serv = Server::new(MODE_BASE);
    serv.config().worker_num.set(2);
    counter_init();
    assert!(serv.add_port(SW_SOCK_TCP, TEST_HOST, 0).is_some());
    serv.set_callback(Callback::ManagerStart(|_| {
        // SAFETY: the isolated manager child only raises SIGTERM and exits.
        let child = unsafe { libc::fork() };
        assert!(child >= 0);
        if child == 0 {
            // SAFETY: raise the inherited signal in this child.
            unsafe { libc::raise(SIGTERM) };
            // SAFETY: exit without running the parent's cleanup.
            unsafe { _exit(0) }
        }
        let mut status = 0;
        assert_eq!(
            swoole_rs_corebase::waits::wait_upstream::swoole_waitpid(child, Some(&mut status), 0),
            child
        );
        counter_set(0, status);
    }));
    serv.set_callback(Callback::WorkerStart(|s, _| {
        if counter_incr(1, 1) == 2 {
            shutdown(Server(s.raw()));
        }
    }));
    serv.set_callback(Callback::Receive(status_callback!(receive_ok)));
    assert_eq!(serv.create(), SW_OK);
    assert_eq!(serv.start(), SW_OK);
    assert!(libc::WIFSIGNALED(counter_get(0)));
    assert_eq!(libc::WTERMSIG(counter_get(0)), SIGTERM);
    serv.delete();
}

/// A STOP for an unknown PID or the wrong slot must leave both generations alone.
fn reload_stale_acknowledgements() {
    let serv = server(2, 0, 1, true, false);
    serv.set_callback(Callback::WorkerStart(record_generation));
    serv.set_callback(Callback::ManagerStart(|s| {
        let serv = Server(s.raw());
        _ = case::schedule(10, true, move |held| {
            if [0, 1].map(counter_get) != [1, 1] {
                return;
            }
            del_id(held);
            let pool = serv.view().event_pool_ref();
            let native = swoole_rs_server::process_pool_native();
            for (worker_pid, id) in [(pid(), 0), (counter_get(4), 1), (counter_get(4), u16::MAX)] {
                if !swoole_rs_corebase::process::methods::push_stop(native, pool, worker_pid, id) {
                    counter_incr(26, 1);
                }
            }
            _ = case::schedule(10, true, move |held| {
                if !pool.read_message() {
                    del_id(held);
                    for slot in 0..2u16 {
                        if serv.view().worker_record(slot).unwrap().pid()
                            != counter_get(4 + usize::from(slot))
                        {
                            counter_incr(26, 1);
                        }
                    }
                    counter_set(24, 1);
                }
            });
        });
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || counter_get(24) == 1);
    }));
    run(serv);
    assert_eq!([0, 1].map(counter_get), [1, 1]);
}

fn restart_worker_process_stopped_by_error_callback() {
    let serv = server(1, 0, 1, true, false);
    serv.set_callback(Callback::WorkerStart(|_, _| {
        if counter_incr(0, 1) == 1 {
            while counter_get(8) == 0 {
                sleep(0.001);
            }
            // SAFETY: end this worker so its manager calls WorkerError.
            unsafe { _exit(42) }
        }
    }));
    serv.set_callback(Callback::ManagerStart(|_| counter_set(8, 1)));
    serv.set_callback(Callback::WorkerError(|_, w, status| {
        if w.pid() != status.pid() || status.status() != 42 << 8 {
            counter_incr(26, 1);
        }
        counter_incr(1, 1);
        signal(pid(), SIGTERM);
    }));
    serv.set_callback(Callback::ManagerStop(|s| {
        counter_set(2, s.worker_record(0).unwrap().pid());
        counter_set(3, 1);
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || counter_get(3) == 1);
    }));
    run(serv);
    assert_eq!([0, 1, 2, 3].map(counter_get), [1, 1, 0, 1]);
}

fn manager_signal_defers_reload() {
    let serv = server(1, 0, 1, true, false);
    serv.set_callback(Callback::WorkerStart(record_generation));
    serv.set_callback(Callback::ManagerStart(|s| {
        signal(pid(), SIGUSR1);
        let pool = s.event_pool_ref();
        if pool.reload_init() {
            counter_incr(26, 1);
        }
        swoole_rs_corebase::process::signal::swoole_signal_dispatch();
        if !pool.reload_init() {
            counter_incr(26, 1);
        }
    }));
    serv.set_callback(Callback::Start(|s| {
        reload_watchdog(Server(s.raw()), || counter_get(25) == 1);
    }));
    run(serv);
}

pub(crate) const CASES: &[(&str, fn())] = &[
    ("manager_signal_defers_reload", manager_signal_defers_reload),
    (
        "restart_worker_process_stopped_by_error_callback",
        restart_worker_process_stopped_by_error_callback,
    ),
    (
        "reload_stale_acknowledgements",
        reload_stale_acknowledgements,
    ),
    ("reload_all_workers", reload_all_workers),
    ("reload_all_workers2", reload_all_workers2),
    (
        "reload_reaped_worker_task_only",
        reload_reaped_worker_task_only,
    ),
    ("reload_reaped_worker_sync", reload_reaped_worker_sync),
    (
        "reload_task_during_worker_start",
        reload_task_during_worker_start,
    ),
    (
        "reload_from_manager_callbacks",
        reload_from_manager_callbacks,
    ),
    ("reload_workers_sequential", reload_workers_sequential),
    (
        "reload_async_detached_workers",
        reload_async_detached_workers,
    ),
    (
        "manager_signal_in_forked_child",
        manager_signal_in_forked_child,
    ),
];
