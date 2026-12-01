use super::*;
use crate::fixture::LiveServer;
use swoole_rs_corebase::process::signal_upstream::{self, Handler};
use swoole_rs_corebase::process::{methods, process_pool::IpcMode, worker_record::WorkerRecord};

include!("../../support/run_in_child.rs");

#[test]
#[cfg_attr(miri, ignore = "Miri has no subprocesses")]
fn start_initializes_before_callback_and_keeps_callback_shutdown() {
    if run_in_child(
        "task_worker::native::lifecycle_tests::start_initializes_before_callback_and_keeps_callback_shutdown",
    ) {
        return;
    }
    let mut live = LiveServer::new();
    live.config_mut().mode_ = Mode::Thread;
    let serv = live.server();
    let pool = serv.task_pool_ref();
    crate::shared::hold_server(serv);
    methods::set_max_request(crate::process_pool_native(), pool, 2, 0);
    let record = WorkerRecord::boxed();
    let worker = Worker::from(&*record);
    worker.set_request_count(9);
    worker.shutdown();
    serv.set_callback(crate::callbacks::Callback::WorkerStart(|_, worker| {
        assert_eq!(worker.request_count(), 0);
        assert!(worker.start_time() > 0);
        assert!(!methods::worker_is_shutdown());
        worker.add_request_count();
        assert!(!worker.exceeded_max_request());
        worker.add_request_count();
        assert!(worker.exceeded_max_request());
        worker.shutdown();
    }));
    swoole_rs_corebase::swr_v1_core_set_enable_signalfd(true);
    on_start(pool, worker);
    assert!(
        methods::worker_is_shutdown(),
        "WorkerStart's shutdown survives startup"
    );
    assert_eq!(worker.request_count(), 2);
    assert!(
        swoole_rs_corebase::swr_v1_core_enable_signalfd(),
        "thread workers retain the master's setting"
    );
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no AF_UNIX sockets")]
fn finish_rejects_task_worker_sources_before_sending() {
    let live = LiveServer::new();
    let serv = live.server();
    serv.config().worker_num.set(1);
    serv.config().task_worker_num.set(1);
    let pool = serv.task_pool_ref();
    let native = crate::process_pool_native();
    assert!(methods::create(
        native,
        pool,
        1,
        0,
        IpcMode::UnixSock.code().into()
    ));
    methods::set_start_id(native, pool, 1);
    assert!(
        serv.worker_record(1).is_some(),
        "a task worker is a real worker slot"
    );
    for source in [1, 2, -1] {
        let task = DataHead {
            kind: ServerEvent::Task.code(),
            reactor_id: source,
            ext_flags: TaskFlag::SW_TASK_NONBLOCK.bits(),
            ..DataHead::default()
        };
        assert!(!finish(serv, b"result", 0, Some(&task)));
    }
    methods::destroy(native, pool);
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no subprocesses")]
fn synchronous_task_workers_defer_log_signals_only() {
    if run_in_child(
        "task_worker::native::lifecycle_tests::synchronous_task_workers_defer_log_signals_only",
    ) {
        return;
    }
    let mut live = LiveServer::new();
    live.config_mut().mode_ = Mode::Base;
    swoole_rs_corebase::reactor::set_thread_reactor(core::ptr::null_mut());
    swoole_rs_corebase::swr_v1_core_set_enable_signalfd(false);
    let action = |signo| unsafe {
        let mut action: libc::sigaction = core::mem::zeroed();
        assert_eq!(
            libc::sigaction(signo, core::ptr::null(), &raw mut action),
            0
        );
        action.sa_sigaction
    };
    _ = signal_upstream::set(libc::SIGWINCH, Handler::new(worker_signal_handler), true);
    let deferred = action(libc::SIGWINCH);
    _ = signal_upstream::set(libc::SIGTERM, Handler::new(worker_signal_handler), false);
    let immediate = action(libc::SIGTERM);
    assert_ne!(deferred, immediate);
    signal_init(live.server());
    assert_eq!(action(libc::SIGTERM), immediate);
    assert_eq!(action(libc::SIGWINCH), deferred);
    if let Some(signo) = crate::event_worker::sigrtmin() {
        assert_eq!(action(signo), deferred);
    }
}

#[test]
fn task_count_queries_conserve_concurrent_dispatches_and_completions() {
    use std::sync::atomic::Ordering::SeqCst;
    let live = LiveServer::new();
    let counter = &live.counters().tasking_num;
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..50_000 {
                counter.fetch_add(1, SeqCst);
            }
        });
        scope.spawn(|| {
            for _ in 0..50_000 {
                counter.fetch_sub(1, SeqCst);
            }
        });
        for _ in 0..50_000 {
            std::hint::black_box(crate::dispatch::tasking(live.server()));
        }
    });
    assert_eq!(crate::dispatch::tasking(live.server()), 0);
}
