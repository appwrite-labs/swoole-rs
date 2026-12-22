//! Base-mode reactor processes (upstream's `src/server/reactor_process.cc`): every
//! worker accepts, reads and runs its callbacks itself. What only the hybrid links
//! runs as its steps; the reads from the server's message bus are in `native`.
use crate::conn_io::peer_close;
use core::ffi::c_int;
use core::sync::atomic::Ordering::Relaxed;
use swoole_rs_corebase::process::worker_record::{Worker, WorkerType};
use swoole_rs_corebase::reactor::ErrorHandler::ConnectionDefault;
use swoole_rs_corebase::reactor::Events;
use swoole_rs_corebase::reactor::{Event, Running};

use crate::callbacks::{CallbackKind, ServerSlot};
use crate::hybrid::{Step, hybrid};
use crate::reactor_handle::Reactor;
use crate::view;

pub(crate) mod native;

/// `SW_FD_SESSION` and `SW_FD_STREAM_SERVER`.
const FD_SESSION: c_int = swoole_rs_corebase::constants::FdType::SW_FD_SESSION as c_int;
const FD_STREAM_SERVER: c_int = swoole_rs_corebase::constants::FdType::SW_FD_STREAM_SERVER as c_int;

/// `Socket::is_stream(type)`.
fn is_stream(port: view::Port<'_>) -> bool {
    matches!(port.config().r#type, 1 | 3 | 5)
}

/// Whether listening ports may use `SO_REUSEPORT` (`enable_reuse_port` on Linux).
fn reuse_port(config: &crate::ServerConfig) -> bool {
    cfg!(target_os = "linux") && config.enable_reuse_port.get()
}

/// `Server::start_reactor_processes()`: the ports, the event worker pool and its
/// workers, run by this process when there is one, else by the manager.
pub(crate) fn start_reactor_processes(serv: view::Server<'_>) -> bool {
    let config = serv.config();
    config.single_thread.set(true);
    // Listen on the TCP ports; with SO_REUSEPORT each worker listens itself.
    if config.have_stream_sock.get() {
        for (index, port) in serv.ports().iter().enumerate() {
            if !is_stream(port) {
                continue;
            }
            if reuse_port(config) {
                hybrid().step(serv, Step::ClosePortSocket(index));
            } else if !hybrid().step(serv, Step::Listen(index)) {
                return false;
            }
        }
    }
    if !hybrid().step(serv, Step::CreateEventPool) {
        return false;
    }
    config.init_ipc_max_size();
    if !hybrid().step(serv, Step::CreatePipeBuffers) {
        return false;
    }
    let started = if serv.is_single_worker() {
        let worker = crate::shared::ServerShared::of(serv).event_pool().worker(0);
        worker.is_some_and(|worker| {
            swoole_rs_corebase::process::worker_globals::with_worker(worker, || {
                main_loop(serv, worker)
            })
        })
    } else {
        hybrid().step(serv, Step::StartManager)
    };
    if started {
        hybrid().step(serv, Step::DestroyEventPool);
    }
    started
}

/// `Server::reactor_process_main_loop`: one base-mode worker, on this thread's
/// reactor, until it stops.
pub(crate) fn main_loop(serv: view::Server<'_>, worker: Worker<'_>) -> bool {
    use swoole_rs_corebase::process::methods as process;
    let id = worker.id();
    process::set_worker_type(WorkerType::Event);
    process::swoole_set_worker_id(id);
    process::swoole_set_worker_pid(std::process::id().cast_signed());
    crate::worker_methods::init_event_worker(serv, worker);
    if swoole_rs_corebase::reactor::thread_reactor().is_null()
        && !hybrid().step(serv, Step::EventInit)
    {
        return false;
    }
    hybrid().step(serv, Step::TimerReinit);
    hybrid().step(serv, Step::WorkerSignalInit);
    let slot = id as usize;
    if let Some(count) = serv.worker_connections(slot) {
        count.store(0, Relaxed);
    }
    let reactor = Reactor::thread();
    let config = serv.config();
    for (index, port) in serv.ports().iter().enumerate() {
        if reuse_port(config) && is_stream(port) {
            if !hybrid().step(serv, Step::CreatePortSocket(index)) {
                hybrid().step(serv, Step::EventFree);
                return false;
            }
            if !hybrid().step(serv, Step::Listen(index)) {
                return false;
            }
        }
        if let Some(count) = serv.port_worker_connections(port, slot) {
            count.store(0, Relaxed);
        }
        if port
            .with_socket(|socket| reactor.add(socket, Events::READ))
            .is_none_or(|added| !added)
        {
            return false;
        }
    }
    let running = reactor.handle();
    running.set_id(u16::try_from(id).unwrap_or(u16::MAX));
    reactor.hold_server(serv);
    running.set_max_socket(serv.state().tables_ref().max_connection());
    running.set_close(Some(crate::reactor_entry::close_connection));
    reactor.set_handlers(
        FD_STREAM_SERVER,
        Some(crate::server_methods::accept_connection),
        None,
        ConnectionDefault,
    );
    reactor.set_error_handler(on_close);
    hybrid().step(serv, Step::PipeHandler);
    crate::server_methods::store_listen_socket(serv);
    if !worker.pipe_worker().is_null() && !add_pipes(reactor, worker) {
        return false;
    }
    if config.task_worker_num.get() > 0 && config.task_ipc() == Some(crate::TaskIpcMode::UnixSock) {
        let pool = crate::shared::ServerShared::of(serv).task_pool();
        for index in 0..usize::try_from(pool.worker_num()).unwrap_or(0) {
            if let Some(pipe) = pool.worker(index).and_then(|w| view::worker_pipe(w, true)) {
                view::set_nonblock(*pipe);
            }
        }
    }
    crate::reactor_thread::init_reactor(serv, reactor);
    if id == 0 {
        let counters = serv.counters();
        counters
            .master_pid
            .store(std::process::id().cast_signed(), Relaxed);
        let callbacks = &serv.state().callbacks;
        let on_start = callbacks.slot(CallbackKind::Start).is_set();
        if on_start && !counters.onstart_called.load(Relaxed) {
            counters.onstart_called.store(true, Relaxed);
            callbacks.call_server(ServerSlot::Start, serv);
        }
    }
    if swoole_rs_corebase::process::pool::bailout_pending() {
        return false;
    }
    if !hybrid().step(serv, Step::MasterTimer) {
        hybrid().step(serv, Step::EventFree);
        return false;
    }
    if !hybrid().step(serv, Step::WorkerStart(id)) {
        if !serv.is_single_worker() {
            crate::event_worker::native::worker_start_failed();
        }
        hybrid().step(serv, Step::EventFree);
        return false;
    }
    if swoole_rs_corebase::process::pool::bailout_pending() {
        return false;
    }
    // The heartbeat check.
    if config.heartbeat_check_interval.get() > 0 && !hybrid().step(serv, Step::HeartbeatTimer) {
        hybrid().step(serv, Step::EventFree);
        return false;
    }
    let waited = hybrid().step(serv, Step::ReactorWait);
    let bailed_out = || {
        if !swoole_rs_corebase::process::pool::bailout_pending() {
            return false;
        }
        // The single worker leaves its worker scope here. Release its accepted
        // sockets while their request buffers and the reactor are still live.
        if serv.ran_its_single_worker_here() {
            crate::event_worker::native::clean_worker_connections(serv);
        }
        true
    };
    if bailed_out() {
        return false;
    }
    // Close every connection.
    crate::reactor_thread::each_connection_on_reactor(
        serv.state(),
        reactor.handle().id(),
        |conn| {
            crate::server_methods::close(serv, conn.session_id(), true);
        },
    );
    if waited {
        if close_callbacks_need_wait(serv, reactor) {
            hybrid().step(serv, Step::ReactorWait);
        }
        if bailed_out() {
            return false;
        }
    }
    hybrid().step(serv, Step::EventFree);
    hybrid().step(serv, Step::WorkerStop(id));
    waited
}

/// Active closes enqueue `onClose` after the first wait. Deliver those callbacks
/// before `WorkerStop`, and let asynchronous work consume only the original budget.
fn close_callbacks_need_wait(serv: view::Server<'_>, reactor: Reactor) -> bool {
    use swoole_rs_corebase::reactor::{event_api, if_exit, run_final_deferred};
    let handle = reactor.handle();
    let remaining = || crate::event_worker::native::exit_timeout(serv.config().max_wait_time.get());
    if event_api::swoole_event_bailed_out() || remaining() <= 0 || !run_final_deferred(handle) {
        return false;
    }
    let limit = remaining();
    if serv.config().reload_async.get()
        && !event_api::swoole_event_bailed_out()
        && limit > 0
        && !if_exit(handle)
    {
        if handle.timeout_msec() < 0 || handle.timeout_msec() > limit {
            handle.set_timeout_msec(limit);
        }
        return true;
    }
    false
}

/// The worker's pipe ends, nonblocking, read by `reactor`: whether both were added.
fn add_pipes(reactor: Reactor, worker: Worker<'_>) -> bool {
    let pipes = (
        view::worker_pipe(worker, false),
        view::worker_pipe(worker, true),
    );
    let (Some(pipe_worker), Some(pipe_master)) = pipes else {
        return false;
    };
    view::set_nonblock(*pipe_worker);
    view::set_nonblock(*pipe_master);
    reactor.add(pipe_worker, Events::READ) && reactor.add(pipe_master, Events::READ)
}

/// `ReactorProcess_onClose`: the reactor's default error handler.
fn on_close(reactor: Running<'_>, event: &mut Event) -> bool {
    let reactor = Reactor::running(reactor);
    reactor
        .server()
        .is_some_and(|serv| peer_close(serv, reactor, event, false))
}

/// `ReactorProcess_onTimeout`: close the connections idle past the heartbeat, or
/// tell their worker.
pub(crate) fn heartbeat(serv: view::Server<'_>, reactor: Reactor) {
    if reactor.handle().wait_exit() {
        return;
    }
    let now = swoole_rs_corebase::microtime();
    crate::reactor_thread::each_connection_on_reactor(
        serv.state(),
        reactor.handle().id(),
        |conn| {
            if serv.healthy(now, conn) {
                return;
            }
            if !crate::connection::begin_idle_close(serv, reactor, conn, Some(conn.session_id())) {
                return;
            }
            peer_close(
                serv,
                reactor,
                &conn.event(i16::from(conn.reactor_id()), FD_SESSION),
                false,
            );
        },
    );
}

/// MSHUTDOWN after `exit()` or a fatal error in a single base-mode worker's callback:
/// the bailout left its loop before `start_reactor_processes` destroyed the event
/// worker pool and `Server::start` the server. That worker is the process that made
/// both, with no manager or other worker to share them, so this frees the pool and
/// what `destroy` would, without the shutdown callbacks upstream never runs on that
/// path. True when `server` is that server, which its owner then deletes; any other
/// server is left alone.
#[must_use]
pub fn release_abandoned(server: view::Server<'_>) -> bool {
    if server.raw() != swoole_rs_corebase::swr_v1_core_server()
        || !server.ran_its_single_worker_here()
    {
        return false;
    }
    hybrid().step(server, Step::DestroyEventPool);
    crate::startup::release_abandoned_base(server);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conn_io::tests::{accepted, closed, session};
    use crate::fixture::LiveServer;
    use crate::hybrid::tests::{Call, calls, fail};
    use Step::*;
    use core::ffi::c_long;
    use swoole_rs_corebase::process::worker_record::WorkerRecord;

    fn steps(steps: &[Step]) -> Vec<Call> {
        steps.iter().map(|&step| Call::Step(step)).collect()
    }

    /// The live server's configuration.
    fn config(live: &LiveServer) -> &crate::ServerConfig {
        live.server().config()
    }

    #[test]
    fn start_listens_then_the_manager_runs_the_workers() {
        let mut live = LiveServer::new();
        live.config_mut().mode_ = crate::Mode::Base;
        config(&live).have_stream_sock.set(true);
        config(&live).worker_num.set(2);
        calls();
        assert!(start_reactor_processes(live.server()));
        assert_eq!(
            calls(),
            steps(&[
                Listen(0),
                CreateEventPool,
                CreatePipeBuffers,
                StartManager,
                DestroyEventPool
            ])
        );
        assert!(config(&live).single_thread.get(), "a single thread");

        for (failing, ran) in [
            (Listen(0), &[Listen(0)][..]),
            (CreateEventPool, &[Listen(0), CreateEventPool]),
            (
                StartManager,
                &[Listen(0), CreateEventPool, CreatePipeBuffers, StartManager],
            ),
        ] {
            fail(Some(failing));
            assert!(!start_reactor_processes(live.server()), "{failing:?}");
            assert_eq!(calls(), steps(ran), "{failing:?}: the pool stays");
        }
        fail(None);

        config(&live).have_stream_sock.set(false);
        config(&live).worker_num.set(1);
        assert!(
            !start_reactor_processes(live.server()),
            "a single worker needs its pool's record"
        );
        assert_eq!(
            calls(),
            steps(&[CreateEventPool, CreatePipeBuffers]),
            "no listening or manager"
        );
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri can't spawn a process")]
    fn worker_start_failure_exits_the_child() {
        const CHILD: &str = "SWR_WORKER_START_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let live = LiveServer::new();
            config(&live).worker_num.set(2);
            assert!(!live.server().is_single_worker());
            let record = WorkerRecord::empty();
            fail(Some(WorkerStart(0)));
            _ = main_loop(live.server(), Worker::from(&record));
            panic!("worker startup returned to the child");
        }
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "reactor_process::tests::worker_start_failure_exits_the_child",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert_eq!(child.status.code(), Some(libc::EXIT_FAILURE), "{child:?}");
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no gethostbyname2_r")]
    fn main_loop_order_and_cleanup() {
        let live = LiveServer::new();
        let record = WorkerRecord::empty();
        let worker = Worker::from(&record);
        calls();
        assert!(main_loop(live.server(), worker));
        assert_eq!(
            calls(),
            steps(&[
                TimerReinit,
                WorkerSignalInit,
                PipeHandler,
                MasterTimer,
                WorkerStart(0),
                ReactorWait,
                EventFree,
                WorkerStop(0),
            ])
        );
        let reactor = live.reactor().handle();
        assert_eq!(reactor.id(), 0, "the worker's reactor");
        assert_eq!(reactor.object(), live.server().raw(), "it holds the server");
        assert_eq!(
            live.counters().master_pid.load(Relaxed),
            std::process::id().cast_signed(),
            "worker 0 is the master"
        );
        assert_eq!(
            swoole_rs_corebase::process::methods::worker_type(),
            Some(WorkerType::Event)
        );
        let fd = live.listener_fd;
        assert_eq!(
            live.server().fd_bounds().max_fd(),
            fd,
            "listen sockets stored"
        );
        live.reactor().del(*live.port_socket());

        fail(Some(MasterTimer));
        assert!(!main_loop(live.server(), worker));
        assert_eq!(calls()[3..], steps(&[MasterTimer, EventFree]), "no loop");
        live.reactor().del(*live.port_socket());

        config(&live).worker_num.set(1);
        assert!(live.server().is_single_worker());
        fail(Some(WorkerStart(0)));
        assert!(!main_loop(live.server(), worker));
        assert_eq!(
            calls()[3..],
            steps(&[MasterTimer, WorkerStart(0), EventFree]),
            "the single worker returns to its caller before entering the loop"
        );
        live.reactor().del(*live.port_socket());

        config(&live).heartbeat_check_interval.set(5);
        fail(Some(HeartbeatTimer));
        assert!(!main_loop(live.server(), worker));
        assert_eq!(
            calls()[3..],
            steps(&[MasterTimer, WorkerStart(0), HeartbeatTimer, EventFree]),
            "the worker started, no loop"
        );
        fail(None);
    }

    #[test]
    fn close_notifies_the_worker_unless_the_close_is_queued() {
        let (live, _clients) = accepted();
        let (serv, reactor) = (live.server(), live.reactor());
        let conn = session(&live, 1);
        let fd = conn.fd();
        assert!(peer_close(serv, reactor, &conn.event(0, 0), false));
        let listener = u16::try_from(live.listener_fd).unwrap();
        let notify = Call::Notify(c_long::from(fd), 0, 4, listener);
        assert_eq!(calls(), [notify], "the worker hears");
        assert!(conn.peer_closed(), "no longer usable");
        assert!(conn.is_active(), "the worker closes it");

        let conn = session(&live, 2);
        conn.set_close_queued(true);
        assert!(peer_close(serv, reactor, &conn.event(0, 0), false));
        assert_eq!(calls(), [], "a queued close closes now");
        assert!(closed(conn));
        assert!(!peer_close(serv, reactor, &conn.event(0, 0), false), "gone");
    }

    #[test]
    fn failed_close_notification_releases_the_transport() {
        let (live, _clients) = accepted();
        let conn = session(&live, 1);
        crate::hybrid::tests::FAIL_NOTIFY.set(true);
        assert!(peer_close(
            live.server(),
            live.reactor(),
            &conn.event(0, 0),
            false
        ));
        assert!(closed(conn));
    }

    #[test]
    fn close_notifies_once_when_reads_are_paused() {
        let (live, _clients) = accepted();
        let (serv, reactor) = (live.server(), live.reactor());
        let conn = session(&live, 1);
        assert!(reactor.del(*conn.socket().unwrap()));
        assert!(peer_close(serv, reactor, &conn.event(0, 0), false));
        let listener = u16::try_from(live.listener_fd).unwrap();
        assert_eq!(
            calls(),
            [Call::Notify(c_long::from(conn.fd()), 0, 4, listener)]
        );
        assert!(peer_close(serv, reactor, &conn.event(0, 0), false));
        assert_eq!(calls(), []);
        assert!(conn.is_active(), "the worker closes it");
    }

    #[test]
    fn heartbeat_closes_or_notifies_idle_connections() {
        let mut worker = swoole_rs_corebase::process::worker_record::WorkerRecord::boxed();
        let (mut live, _clients) = accepted();
        live.config_mut().worker_num.set(1);
        live.tables_mut().workers =
            unsafe { crate::records::tests::naming_at(&raw mut *worker, 1) };
        let (serv, reactor) = (live.server(), live.reactor());
        live.port().heartbeat_idle_time.set(1);
        let (idle, forced) = (session(&live, 1), session(&live, 2));
        idle.set_last_recv_time(1.0);
        forced.set_last_recv_time(1.0);
        forced.set_close_force(true);
        heartbeat(serv, reactor);
        let listener = u16::try_from(live.listener_fd).unwrap();
        let notify = Call::Notify(c_long::from(idle.fd()), 0, 4, listener);
        assert_eq!(calls(), [notify], "the idle one's worker hears");
        assert!(idle.close_force(), "and it closes by force");
        assert!(closed(forced), "a forced close closes now");

        idle.set_last_recv_time(swoole_rs_corebase::microtime());
        heartbeat(serv, reactor);
        assert_eq!(calls(), [], "healthy");

        idle.set_last_recv_time(1.0);
        idle.set_close_worker(Some((0, 123)));
        let owner = serv.worker_record(0).unwrap();
        owner.set_pid(123);
        heartbeat(serv, reactor);
        assert!(idle.is_active(), "the original worker still owes onClose");
        owner.set_pid(124);
        heartbeat(serv, reactor);
        assert!(
            closed(idle),
            "the replacement cannot acknowledge the old close"
        );
    }
}

#[cfg(test)]
#[path = "../../../tests/modules/ports/lifecycle.rs"]
mod lifecycle_tests;
