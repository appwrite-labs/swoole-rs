//! The manager's native side: its fork, the workers it spawns, reaps and kills, the
//! reap loop's host, its signals and the workers' messages.
use crate::Mode;
use core::ffi::c_int;
use core::sync::atomic::Ordering::Relaxed;
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::process;

use process::methods::{self, ExitStatus};
use process::os::kill;
use process::process_pool::{Hooks, PoolRef, WORKER_MESSAGE_STOP};
use process::reaper::{self, Reap, ReloadStart, Waited};
use process::reload_task::{ReloadTask, Warn};
use process::worker_record::{Worker, WorkerType};
use swoole_rs_corebase::waits::wait_upstream::swoole_waitpid;
use swoole_rs_corebase::{DataHead, log};
use swoole_rs_error::ErrorCode as E;

use super::{Manager, Reload, stop_message, worker_ids};
use crate::callbacks::ServerSlot;
use crate::event_worker::sigrtmin;
use crate::process_factory::native::{
    check_exit_status, kill_task_workers, spawn_event_worker, spawn_user_worker,
};
use crate::{view, worker_methods};
use process::signal_upstream::{self, Handler};
use swoole_rs_corebase::log::LogLevel::{SW_LOG_ERROR as ERROR, SW_LOG_WARNING as WARNING};

/// `SWR_WORKER_EVENT`, `SWR_WORKER_USER`: the registry's categories.
const REGISTRY_EVENT: c_int = 1;
const REGISTRY_USER: c_int = 2;
const MESSAGE_BOX_SIZE: usize = swoole_rs_corebase::constants::SW_MESSAGE_BOX_SIZE as usize;
/// `sizeof(EventData)`.
const EVENT_DATA_SIZE: usize = swoole_rs_corebase::constants::SW_IPC_MAX_SIZE as usize;

/// `swoole::EventData`, aligned for its head, to pop a message into.
#[repr(align(8))]
struct EventData([u8; EVENT_DATA_SIZE]);

impl EventData {
    /// The message's type.
    fn kind(&self) -> u8 {
        self.0[core::mem::offset_of!(DataHead, kind)]
    }
    /// Only the bytes supplied by this pop belong to the current message.
    fn payload(&self, received: usize) -> Option<&[u8]> {
        let bytes = self.0.get(..received)?;
        let head = DataHead::from_bytes(bytes.first_chunk()?);
        bytes.get(size_of::<DataHead>()..)?.get(..head.len as usize)
    }
}

// libc's `alarm(3)`, which only (re)arms this process's SIGALRM timer: it takes a
// plain value and touches no caller memory.
unsafe extern "C" {
    safe fn alarm(seconds: libc::c_uint) -> libc::c_uint;
}

/// `Server::manager`, while the manager runs in this process.
fn manager(serv: view::Server<'_>) -> Option<&Manager> {
    serv.config().manager.live()
}

/// Whether this process is the server's manager.
fn is_manager(serv: view::Server<'_>) -> bool {
    std::process::id().cast_signed() == serv.counters().manager_pid.load(Relaxed)
}

/// `Factory::kill_event_workers()` (`origin` `kill_event_workers`) and
/// `kill_user_workers()`: SIGTERM each worker of `category`, then wait for each.
fn kill_workers(serv: view::Server<'_>, category: c_int, origin: &core::ffi::CStr) {
    let wait = |pid| swoole_waitpid(pid, None, 0);
    let warn = |pid| log::sys_warning(origin, format_args!("waitpid({pid}) failed"));
    serv.registry()
        .terminate(category, libc::SIGTERM, kill, wait, warn);
}

/// `Server::start_manager_process()`: fork the manager (the base mode's master is
/// its own manager).
#[must_use]
pub(crate) fn start_manager_process(serv: view::Server<'_>) -> bool {
    if !worker_methods::create_event_workers(serv) {
        return false;
    }
    let pool = serv.event_pool_ref();
    if pool.message_box().is_null()
        && !methods::create_message_box(crate::process_pool_native(), pool, MESSAGE_BOX_SIZE)
    {
        return false;
    }
    if serv.workers().user_count() > 0 && !worker_methods::create_user_workers(serv) {
        return false;
    }
    if serv.config().mode_ == Mode::Base {
        main(serv);
    } else {
        let forked = swoole_rs_corebase::fork_exec(|| {
            main(serv);
            if process::pool::bailout_pending() {
                Err(process::pool::Bailed)
            } else {
                Ok(())
            }
        });
        match forked {
            Err(_) => return false,
            Ok(pid) if pid < 0 => {
                let m = format_args!("failed fork manager process");
                log::sys_warning(c"Server::start_manager_process", m);
                return false;
            }
            Ok(_) => {}
        }
    }
    !process::pool::bailout_pending()
}

/// The manager process: start the task pool, fork the workers, then reap.
fn main(serv: view::Server<'_>) {
    const ORIGIN: &core::ffi::CStr = c"Server::start_manager_process";
    let config = serv.config();
    init(serv, &config.manager);
    if swoole_rs_corebase::timer::swoole_timer_is_available() {
        swoole_rs_corebase::timer::swoole_timer_free();
    }
    swoole_rs_corebase::reactor::swoole_event_free();
    _ = signal_upstream::set(libc::SIGHUP, Handler::IGNORE, false);
    for signo in [libc::SIGCHLD, libc::SIGTERM, libc::SIGIO] {
        _ = signal_upstream::set(signo, Handler::new(signal_handler), false);
    }
    for signo in [libc::SIGUSR1, libc::SIGUSR2, libc::SIGALRM, libc::SIGWINCH]
        .into_iter()
        .chain(sigrtmin())
    {
        _ = signal_upstream::set(signo, Handler::new(signal_handler), true);
    }
    if crate::control::StartupSignals::needed(config.mode_) {
        crate::control::StartupSignals::unblock();
    }
    if config.task_worker_num.get() > 0
        && !methods::start(crate::process_pool_native(), serv.task_pool_ref())
    {
        if !process::pool::bailout_pending() {
            log::sys_error(ORIGIN, format_args!("failed to start task worker"));
        }
        return;
    }
    // After the task pool starts, which sets the process type to SW_MASTER.
    methods::set_worker_type(WorkerType::Manager);
    for id in worker_ids(true, config.worker_num.get(), 0) {
        if spawn(serv, spawn_event_worker, worker_at(serv, id)).is_none() {
            if !process::pool::bailout_pending() {
                log::sys_error(ORIGIN, format_args!("failed to fork event worker"));
            }
            return;
        }
    }
    for at in 0..serv.user_worker_num() {
        if spawn(serv, spawn_user_worker, serv.pending_worker(at)).is_none() {
            if !process::pool::bailout_pending() {
                log::sys_error(ORIGIN, format_args!("failed to fork user worker"));
            }
            return;
        }
    }
    wait(serv);
}

/// `serv->get_worker(id)`, or `None` past the last.
fn worker_at(serv: view::Server<'_>, id: u32) -> Option<Worker<'_>> {
    serv.worker_record(u16::try_from(id).unwrap_or(u16::MAX))
}

/// `Factory::spawn_*_worker(worker)`: the child's pid, none without a worker or a fork.
fn spawn<'a>(
    serv: view::Server<'a>,
    spawn: fn(view::Server<'_>, Worker<'_>) -> Option<c_int>,
    worker: Option<Worker<'a>>,
) -> Option<c_int> {
    worker.and_then(|worker| spawn(serv, worker))
}

/// `Manager::wait`: the manager's life after forking.
fn wait(serv: view::Server<'_>) {
    let (state, config) = (serv.state(), serv.config());
    let manager = &config.manager;
    if config.mode_ == Mode::Process {
        swoole_rs_corebase::ossupport::swr_v1_os_set_process_death_signal(libc::SIGTERM);
        swoole_rs_corebase::locks::barrier_wait(crate::server_object::barrier(serv, true));
        if config.reload_async.get()
            && swoole_rs_corebase::ossupport::swr_v1_os_is_root_user()
            && !state.text(crate::ServerText::User).is_empty()
            && !state.set_isolation()
        {
            crate::event_worker::native::worker_start_failed();
        }
    }
    state.callbacks.call_server(ServerSlot::ManagerStart, serv);

    if reaper::run(&mut Reaping { serv, manager }).is_err() {
        return;
    }

    methods::drop_reload_task(crate::process_pool_native(), serv.event_pool_ref());
    if swoole_rs_corebase::timer::swoole_timer_is_available() {
        swoole_rs_corebase::timer::swoole_timer_free();
    }
    // Wait for the children.
    let max_wait_time = config.max_wait_time.get();
    if max_wait_time != 0 {
        let events = worker_ids(true, config.worker_num.get(), 0);
        let mut pids: Vec<c_int> = events
            .map(|id| worker_at(serv, id).map_or(0, Worker::pid))
            .collect();
        if config.task_worker_num.get() > 0 {
            let pool = serv.task_pool_ref();
            let count = pool.worker_num() as usize;
            pids.extend((0..count).map(|at| pool.worker(at).map_or(0, Worker::pid)));
        }
        pids.extend(serv.registry().pids(REGISTRY_USER));
        manager.arm_kill(pids);
        // Twice max_wait_time, so as not to race the workers' own deadline.
        // Blocking shutdown waits have no loop to dispatch a deferred alarm.
        _ = signal_upstream::set(libc::SIGALRM, Handler::new(signal_handler), false);
        alarm(max_wait_time.saturating_mul(2));
    }
    kill_workers(serv, REGISTRY_EVENT, c"Factory::kill_event_workers");
    kill_task_workers(serv);
    kill_workers(serv, REGISTRY_USER, c"Factory::kill_user_workers");
    // Force kill.
    if max_wait_time != 0 {
        alarm(0);
        if manager.finish_shutdown() {
            log::error_log(
                WARNING,
                E::SW_ERROR_SERVER_WORKER_EXIT_TIMEOUT as c_int,
                c"Manager::terminate_all_worker",
                format_args!("wait timeout, all worker processes will be forcibly terminated"),
            );
        }
    }
    state.callbacks.call_server(ServerSlot::ManagerStop, serv);
    manager.leave();
}

/// The manager's start: its pid, the event pool's message hook and its master pid,
/// and `Server::manager`.
fn init(serv: view::Server<'_>, manager: &Manager) {
    let config = serv.config();
    let pid = std::process::id().cast_signed();
    serv.counters().manager_pid.store(pid, Relaxed);
    let event_pool = serv.event_pool_ref();
    let hooks = Hooks {
        on_worker_message: Some(read_worker_message),
        ..Hooks::default()
    };
    event_pool.install(&hooks);
    event_pool.set_max_wait_time(config.max_wait_time.get());
    event_pool.set_master_pid(pid);
    serv.task_pool_ref().set_master_pid(pid);
    manager.enter();
}

/// The reap loop's host over the manager's server.
struct Reaping<'a> {
    serv: view::Server<'a>,
    manager: &'a Manager,
}

impl Reaping<'_> {
    /// Adds the event workers' (`events`) or the task workers' records to the reload.
    fn add_workers(&mut self, events: bool) {
        let config = self.serv.config();
        let (workers, tasks) = (config.worker_num.get(), config.task_worker_num.get());
        for id in worker_ids(events, workers, tasks) {
            let Some(worker) = worker_at(self.serv, id) else {
                continue;
            };
            // The task snapshots its pid and id.
            self.with_reload(|task| task.add_workers(&[worker]));
        }
    }

    /// Starts a reload: the log, `onBeforeReload` and the workers it restarts.
    fn begin(&mut self, which: &str, events: bool) {
        let serv = self.serv;
        log::info(format_args!("Server is reloading {which} workers now"));
        serv.state()
            .callbacks
            .call_server(ServerSlot::BeforeReload, serv);
        if process::pool::bailout_pending() || !serv.state().running() {
            return;
        }
        if events {
            self.add_workers(true);
        }
        if serv.config().task_worker_num.get() > 0 {
            self.add_workers(false);
        }
    }
}

impl Reap for Reaping<'_> {
    fn forget_reaped(&mut self, pid: c_int) {
        let serv = self.serv;
        if let Some(w) = serv.own_worker(worker_methods::get_worker_by_pid(serv, pid)) {
            retire(serv, w);
        }
        serv.registry().unregister(pid);
    }

    fn running(&mut self) -> bool {
        self.serv.state().running()
    }

    fn reload_requested(&mut self) -> bool {
        self.serv.event_pool_ref().reload_init()
    }

    fn with_reload<R>(&mut self, f: impl FnOnce(&mut ReloadTask) -> R) -> Option<R> {
        self.serv.event_pool_ref().with_reload_task(f)
    }

    fn wait(&mut self, nonblock: bool) -> Waited {
        let pool = self.serv.event_pool_ref();
        reaper::wait_manager_child(|| {
            !nonblock && self.serv.state().running() && !pool.reload_init() && !pool.read_message()
        })
    }

    /// Dispatch signals, take the workers' messages (a stopping worker's asks for
    /// its replacement) and run the timers.
    fn service(&mut self) {
        let serv = self.serv;
        process::signal::swoole_signal_dispatch();
        if process::pool::bailout_pending() {
            return;
        }
        let pool = serv.event_pool_ref();
        if pool.read_message() {
            pool.set_read_message(false);
            let mut msg = EventData([0; EVENT_DATA_SIZE]);
            while let Some(length) = methods::pop_message(pool, &mut msg.0).filter(|&len| len > 0) {
                if process::pool::bailout_pending() {
                    return;
                }
                if !serv.state().running() {
                    continue;
                }
                let Some(data) = msg.payload(length) else {
                    continue;
                };
                if msg.kind() != WORKER_MESSAGE_STOP {
                    pool.call_on_worker_message(&msg.0);
                    continue;
                }
                let Some((pid, id)) = stop_message(data) else {
                    continue;
                };
                let Some(worker) = serv.worker_record(id).filter(|w| w.pid() == pid) else {
                    continue;
                };
                let replacement = match worker.kind() {
                    Some(WorkerType::Event) => spawn_event_worker(serv, worker),
                    Some(WorkerType::Task) => methods::spawn(
                        crate::process_pool_native(),
                        serv.task_pool_ref(),
                        worker.raw(),
                    ),
                    _ => None,
                };
                if process::pool::bailout_pending() {
                    return;
                }
                if replacement.is_none() {
                    continue;
                }
                serv.registry().detach(pid);
                pool.with_reload_task(|task| task.remove(pid));
            }
        }
        swoole_rs_corebase::swr_v1_core_set_signal_alarm(false);
        if swoole_rs_corebase::timer::swoole_timer_is_available() {
            swoole_rs_corebase::timer::swoole_timer_select();
        }
    }

    fn wait_failed(&mut self) {
        log::sys_warning(c"Manager::wait", format_args!("wait() failed"));
    }

    /// Start a requested reload: of every worker, or of the task workers only.
    fn start_reload(&mut self) -> ReloadStart {
        let config = self.serv.config();
        let reload = self.manager.take_reload(config.task_worker_num.get());
        if reload != Reload::None {
            self.serv.event_pool_ref().set_reload_init(false);
        }
        match reload {
            Reload::None => ReloadStart::None,
            Reload::All => {
                self.begin("all", true);
                ReloadStart::KillOne
            }
            Reload::NoTaskWorkers => {
                methods::drop_reload_task(crate::process_pool_native(), self.serv.event_pool_ref());
                let m = format_args!("cannot reload task workers, task workers is not started");
                log::warning(c"Manager::wait", m);
                ReloadStart::Skip
            }
            Reload::Tasks => {
                self.begin("task", false);
                ReloadStart::KillOne
            }
        }
    }

    /// A child exited: restart it in place (not through a signal: `wait` names it).
    fn reap(&mut self, pid: c_int, status: c_int) -> bool {
        restart_worker_process(self.serv, &ExitStatus::new(pid, status));
        true
    }

    fn finish_reload(&mut self) {
        let serv = self.serv;
        methods::drop_reload_task(crate::process_pool_native(), serv.event_pool_ref());
        serv.state()
            .callbacks
            .call_server(ServerSlot::AfterReload, serv);
    }

    fn warn(&self) -> Warn {
        methods::reload_warn
    }
}

/// `Manager_signal_handler`, over `SwooleG.server`. A newly forked worker briefly
/// inherits these handlers; it must not act as the manager (reopening the log
/// would send SIGWINCH back to itself forever).
extern "C" fn signal_handler(signo: c_int) {
    crate::server_methods::on_signal(crate::server_methods::SignalBody::Manager, signo);
}

/// [`signal_handler`]'s body over the server.
pub(crate) fn signal(serv: view::Server<'_>, signo: c_int) {
    if signo == libc::SIGTERM {
        if is_manager(serv) {
            serv.state().set_running(false);
        } else {
            // A child can receive shutdown before fork cleanup resets its handlers.
            _ = process::signal::swoole_signal_set_action(libc::SIGTERM, usize::MAX, 0, 0);
            _ = kill(process::os::getpid(), libc::SIGTERM);
        }
        return;
    }
    let Some(manager) = manager(serv).filter(|_| is_manager(serv)) else {
        return;
    };
    match signo {
        libc::SIGUSR1 | libc::SIGUSR2 => _ = reload(serv, signo == libc::SIGUSR1),
        libc::SIGIO => serv.event_pool_ref().set_read_message(true),
        libc::SIGALRM => {
            // Manager::terminate_all_worker
            manager.force_shutdown(|pid| {
                _ = kill(pid, libc::SIGKILL);
            });
        }
        _ if signo == libc::SIGWINCH || sigrtmin() == Some(signo) => {
            // Manager::reopen_logger
            if let Some(logger) = swoole_rs_corebase::utilities::process_logger() {
                logger.reopen();
            }
            let config = serv.config();
            let all = config.worker_num.get() + config.task_worker_num.get();
            let all = all + u32::try_from(serv.workers().user_count()).unwrap_or(u32::MAX);
            for id in 0..all {
                if let Some(pid) = worker_at(serv, id).map(Worker::pid).filter(|&pid| pid > 0) {
                    _ = kill(pid, libc::SIGWINCH);
                }
            }
        }
        _ => {}
    }
}

/// The `N` bytes of `msg`'s head at `offset`.
fn head_field<const N: usize>(msg: &[u8; EVENT_DATA_SIZE], offset: usize) -> [u8; N] {
    msg.get(offset..)
        .and_then(<[u8]>::first_chunk)
        .copied()
        .unwrap_or([0; N])
}

/// `pool->onWorkerMessage`: `Server::read_worker_message` over the pool's server
/// and the message it popped: a command request from a worker.
fn read_worker_message(pool: PoolRef<'_>, msg: &[u8; EVENT_DATA_SIZE]) {
    use core::mem::offset_of;
    let Some(serv) = crate::shared::pool_server(pool) else {
        return;
    };
    let kind = msg[offset_of!(DataHead, kind)];
    if ServerEvent::from_code(kind) != Some(ServerEvent::CommandRequest) {
        let m = format_args!("unknown worker message type[{kind}]");
        log::warning(c"Server::read_worker_message", m);
        return;
    }
    let command = u16::from_ne_bytes(head_field(msg, offset_of!(DataHead, server_fd)));
    let state = serv.state();
    let Some(handler) = crate::commands::handler(state, i32::from(command)) else {
        log::error_log(
            ERROR,
            E::SW_ERROR_SERVER_INVALID_COMMAND as c_int,
            c"Server::read_worker_message",
            format_args!("Unknown command[command_id={command}]"),
        );
        return;
    };
    let len = u32::from_ne_bytes(head_field(msg, offset_of!(DataHead, len)));
    let fd = core::ffi::c_long::from_ne_bytes(head_field(msg, offset_of!(DataHead, fd)));
    let data = msg.get(size_of::<DataHead>()..).unwrap_or_default();
    let message = data.get(..len as usize).unwrap_or(data);
    if let Some(sock) = crate::commands::reply_socket(state, serv) {
        let bus = (state.message_bus(), sock);
        crate::commands::answer(&handler, serv, message, bus, fd, 0);
    }
}

/// Shutdown must no longer signal or wait for a child the manager has reaped.
fn retire(serv: view::Server<'_>, worker: Worker<'_>) {
    if worker.kind() == Some(WorkerType::Task) {
        serv.task_pool_ref().retire_worker(worker);
    } else {
        worker.set_pid(0);
    }
}

/// `Server::restart_worker_process(exit_status)`: replace the worker whose process
/// exited. Upstream's result, -1 or the new pid, has no reader.
pub fn restart_worker_process(serv: view::Server<'_>, status: &ExitStatus) {
    const ORIGIN: &core::ffi::CStr = c"Server::restart_worker_process";
    let pid = status.pid();
    crate::event_worker::native::cleanup_task_result_socket(serv, pid);
    serv.counters()
        .worker_exits
        .fetch_add(1, core::sync::atomic::Ordering::Release);
    let worker = worker_methods::get_worker_by_pid(serv, pid);
    let Some(worker) = serv.own_worker(worker) else {
        // A child that is not a worker: a detached worker finishing, or unknown.
        if !serv.registry().reap_detached(pid) {
            let m = format_args!("Unknown type child process [{pid}] exited");
            log::warning(ORIGIN, m);
        }
        return;
    };
    // Drop the stale pid; the respawn registers the new one.
    serv.registry().unregister(pid);
    check_exit_status(serv, Some(worker), status);
    retire(serv, worker);
    if process::pool::bailout_pending() || !serv.state().running() {
        return;
    }
    match worker.kind() {
        Some(WorkerType::Event) => _ = spawn_event_worker(serv, worker),
        Some(WorkerType::Task) => {
            _ = methods::spawn(
                crate::process_pool_native(),
                serv.task_pool_ref(),
                worker.raw(),
            );
        }
        Some(WorkerType::User) => _ = spawn_user_worker(serv, worker),
        _ => log::warning(
            ORIGIN,
            format_args!("Unknown worker [pid={pid}] type [{}]", worker.kind_code()),
        ),
    }
}

/// `Server::reload(reload_all_workers)`: ask the manager to reload every worker, or
/// the task workers.
#[must_use]
pub fn reload(serv: view::Server<'_>, reload_all_workers: bool) -> bool {
    if serv.config().mode_ == Mode::Thread {
        return crate::thread_mode::native::reload_worker_threads(serv, reload_all_workers);
    }
    let manager_pid = serv.counters().manager_pid.load(Relaxed);
    if manager_pid == 0 {
        log::error_log(
            WARNING,
            E::SW_ERROR_OPERATION_NOT_SUPPORT as c_int,
            c"Server::reload",
            format_args!("not supported with single process mode"),
        );
        return false;
    }
    if process::os::getpid() != manager_pid {
        let signo = if reload_all_workers {
            libc::SIGUSR1
        } else {
            libc::SIGUSR2
        };
        return kill(manager_pid, signo).is_ok();
    }
    if !methods::reload(crate::process_pool_native(), serv.event_pool_ref()) {
        return false;
    }
    if let Some(manager) = manager(serv) {
        manager.request(reload_all_workers);
    }
    true
}
