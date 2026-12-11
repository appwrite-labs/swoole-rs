//! Thread mode's native side: the thread factory and its connections, the worker,
//! user, task and manager threads' bodies, the manager thread's loop and the reloads
//! it walks.
use crate::Mode;
use core::ffi::{c_int, c_void};
use core::sync::atomic::Ordering;
use std::rc::Rc;
use swoole_rs_corebase::reactor::Events;

use swoole_rs_corebase::process::methods::{
    ExitStatus, set_worker_type, start_check, swoole_set_worker_id, swoole_set_worker_pid,
};
use swoole_rs_corebase::process::worker_record::{WorkerStatus, WorkerType};
use swoole_rs_corebase::{CCast, log};
use swoole_rs_error::ErrorCode as E;

use super::{Reload, ThreadManager, Wake, worker_thread_start};
use crate::callbacks::ServerSlot;
use crate::objects::{Bus, Reactor};
use crate::reactor_ops::PoolBus;
use crate::records::ConnectionRecord;
use crate::worker_methods::{create_event_workers, create_user_workers};
use crate::{SharedServer, factory, pool_native, server_methods, view};
use swoole_rs_corebase::log::LogLevel::{SW_LOG_ERROR as ERROR, SW_LOG_WARNING as WARNING};

/// The server's thread factory's manager; thread mode's server has one.
fn manager(serv: view::Server<'_>) -> std::sync::Arc<ThreadManager> {
    let manager = (serv.config().mode_ == Mode::Thread)
        .then(|| factory::manager(serv.state()))
        .flatten();
    manager.unwrap_or_else(|| swoole_rs_corebase::fatal("thread mode without its factory"))
}

/// `serv->get_all_worker_num()`.
fn all_worker_num(serv: view::Server<'_>) -> u32 {
    let workers = serv.workers();
    let users = u32::try_from(workers.user_count()).unwrap_or(u32::MAX);
    workers.event_count() + workers.task_count() + users
}

/// The manager thread's slot, after every worker's; the master's is next.
pub(crate) fn manager_thread_id(serv: view::Server<'_>) -> u32 {
    all_worker_num(serv)
}

/// The event and task workers: the threads `kill_worker` and reloads reach.
fn all_core_worker_num(serv: view::Server<'_>) -> u16 {
    let config = serv.config();
    let all = config.worker_num.get() + config.task_worker_num.get();
    u16::try_from(all).unwrap_or(u16::MAX)
}

/// `Server::create_thread_factory`: one reactor per worker over a private
/// connection list and one pipe each; null without thread support or memory.
pub(crate) fn create_factory(serv: view::Server<'_>) -> *mut c_void {
    const ORIGIN: &core::ffi::CStr = c"Server::create_thread_factory";
    let (state, config) = (serv.state(), serv.config());
    if !crate::THREAD_SUPPORTED.load(Ordering::Relaxed) {
        log::error_log(
            ERROR,
            E::SW_ERROR_OPERATION_NOT_SUPPORT as c_int,
            ORIGIN,
            format_args!("Thread support is not enabled, cannot create server with Mode::Thread"),
        );
        return core::ptr::null_mut();
    }
    config
        .reactor_num
        .set(config.worker_num.get().c_cast::<u16>());
    // Private, as `sw_calloc`'s memory was.
    let max = state.tables_ref().max_connection() as usize;
    let list = crate::table::Table::<ConnectionRecord>::calloc_private(max);
    if list.is_null() {
        let size = (max * size_of::<ConnectionRecord>()).c_cast::<c_int>();
        log::sys_warning(ORIGIN, format_args!("calloc[2]({size}) failed"));
        return core::ptr::null_mut();
    }
    let threads =
        crate::process_factory::native::new_reactor_threads(state, config.reactor_num.get());
    let tables = state.tables_ref();
    tables.map_connections(list);
    tables.install_reactor_threads(threads);
    tables.reactor_pipe_num.set(1);
    factory::new_thread(state, all_worker_num(serv) as usize + 1)
}

/// `ThreadFactory::start`: the pipes and the event, task and user workers' records.
pub(crate) fn factory_start(serv: view::Server<'_>) -> bool {
    let config = serv.config();
    crate::process_factory::native::create_worker_pipes(serv)
        && create_event_workers(serv)
        && (config.task_worker_num.get() == 0
            || start_check(crate::process_pool_native(), serv.task_pool_ref()))
        && (serv.user_worker_num() == 0 || create_user_workers(serv))
}

/// Prepare the listeners, then enter the master's loop, which starts the manager.
pub(crate) fn start_worker_threads(serv: view::Server<'_>) -> bool {
    if swoole_rs_corebase::reactor::swoole_event_init(0).is_err() {
        return false;
    }
    let reactor = Reactor::thread();
    for at in 0..serv.ports().len() {
        let Some(port) = serv.port_at(at) else {
            continue;
        };
        if matches!(port.config().r#type, 2 | 4 | 6) {
            continue;
        }
        if !(crate::port_config::methods().listen)(port.config()) {
            swoole_rs_corebase::reactor::swoole_event_free();
            return false;
        }
        if let Some(socket) = serv.port_socket_at(at) {
            reactor.add(socket, Events::READ);
        }
    }
    let id = u16::try_from(all_worker_num(serv) + 1).unwrap_or(u16::MAX);
    swoole_rs_corebase::set_thread(swoole_rs_corebase::thread_kind(), id);
    reactor.handle().set_id(id);
    server_methods::store_listen_socket(serv);
    server_methods::start_master_thread(serv, reactor)
}

/// After the master reactor drains, ask the manager to stop and join its workers.
pub(crate) fn stop_worker_threads(serv: view::Server<'_>, manager: &ThreadManager) {
    let id = manager_thread_id(serv);
    if manager.thread(id as usize).joinable() {
        manager.push(Wake::Exit);
        join(manager, id);
    }
}

/// Notify all core workers before joining any. User workers finish cooperatively.
fn shutdown_workers(serv: view::Server<'_>, manager: &ThreadManager) {
    for id in 0..all_core_worker_num(serv) {
        if manager.thread(usize::from(id)).joinable() {
            _ = crate::event_worker::native::kill_worker(serv, id.into());
        }
    }
    for id in 0..all_worker_num(serv) {
        if manager.thread(id as usize).joinable() {
            join(manager, id);
        }
    }
}

/// Joins slot `id`'s thread; a failed join was an uncaught `std::system_error`.
fn join(manager: &ThreadManager, id: u32) {
    if manager.thread(id as usize).join().is_err() {
        swoole_rs_corebase::fatal("a worker thread's join failed");
    }
}

/// `ThreadFactory::spawn_*`: start slot `id`'s thread as a worker of `kind`.
pub(crate) fn spawn(serv: view::Server<'_>, id: u32, kind: WorkerType) {
    let share = SharedServer::of(serv);
    // ManagerStart can run before the new worker enters PHP.
    let active = worker_thread_start().map(|_| swoole_rs_corebase::ActiveThread::reserve());
    let body = move |fresh| {
        body(&share, id, kind, fresh);
        drop(active);
    };
    // An uncaught `std::system_error` upstream: the process ends.
    if manager(serv).thread(id as usize).start(body).is_err() {
        swoole_rs_corebase::fatal("a worker thread can't start");
    }
}

/// A thread's body: enter the thread as its worker (or the manager), run its main
/// inside the server's `worker_thread_start`, then leave, telling the manager
/// thread when a worker exited. The thread's shares drop as it ends, so before
/// the join of it returns.
fn body(share: &SharedServer, id: u32, kind: WorkerType, fresh: swoole_rs_corebase::Fresh) {
    let serv = share.view();
    let slot = u16::try_from(id).unwrap_or(u16::MAX);
    swoole_rs_corebase::swoole_thread_init(false);
    swoole_rs_corebase::set_thread(crate::THREAD_WORKER, slot);
    let pid = swoole_rs_corebase::ossupport::swr_v1_os_thread_native_id().c_cast::<i32>();
    set_worker_type(kind);
    swoole_set_worker_id(id);
    swoole_set_worker_pid(pid);
    // The thread's own bus, which it drops as it ends.
    let own = matches!(kind, WorkerType::Task | WorkerType::User);
    if own {
        let bus = Rc::new(new_bus(serv));
        init_bus(serv, &bus);
        crate::objects::set_thread_bus(Some(crate::objects::ThreadBus::Own(bus)));
    }
    let worker = (kind != WorkerType::Manager).then(|| {
        let worker = serv.worker_record(slot);
        let worker =
            worker.unwrap_or_else(|| swoole_rs_corebase::fatal("no worker for this thread"));
        worker.set_kind(kind);
        worker.set_pid(pid);
        if kind == WorkerType::Task {
            worker.set_status(WorkerStatus::Idle);
        }
        serv.enter_worker(Some(worker));
        worker
    });
    if worker.is_none() {
        swoole_rs_corebase::timer::swoole_timer_create(true);
    }
    let factory = manager(serv);
    let thread = factory.thread(id as usize);
    // `serv->worker_thread_start(thread, fn)`: the registered starter runs the
    // thread's main.
    match worker_thread_start() {
        Some(start) => {
            let share = share.clone();
            start(
                fresh,
                thread,
                Rc::new(move || run_main(share.view(), slot, kind)),
            );
        }
        None => run_main(serv, slot, kind),
    }
    if kind == WorkerType::Event
        && !serv.state().running()
        && let Some(record) = serv.state().tables_ref().reactor_thread(usize::from(slot))
    {
        crate::reactor_io::finish_worker_output(serv, record.message_bus());
    }
    if own || kind == WorkerType::Event {
        crate::objects::set_thread_bus(None);
    }
    if worker.is_some() {
        factory.push(Wake::Exited(slot));
    } else {
        if factory.begin_shutdown() {
            let m = format_args!("Fatal Error: manager thread exits abnormally");
            log::warning(c"ThreadFactory::spawn_manager_thread", m);
            let master = serv.counters().master_pid.load(Ordering::Relaxed);
            _ = swoole_rs_corebase::process::os::kill(master, libc::SIGTERM);
            shutdown_workers(serv, &factory);
        }
        if swoole_rs_corebase::timer::swoole_timer_is_available() {
            swoole_rs_corebase::timer::swoole_timer_free();
        }
    }
    swoole_rs_corebase::swoole_thread_clean(false);
}

/// The task and user workers' own message bus.
fn new_bus(serv: view::Server<'_>) -> PoolBus {
    let counter = serv.state().msg_ids.get().copied();
    pool_native::new_bus(
        counter
            .unwrap_or_else(|| swoole_rs_corebase::fatal("a server without its shared counters")),
    )
}

/// Readies the thread's new bus, used by this thread alone, at the address it keeps.
fn init_bus(serv: view::Server<'_>, bus: &PoolBus) {
    let handle = Bus::over(bus);
    handle.set_always_chunked();
    if !handle.alloc_buffer(serv.config().ipc_max_size() as usize) {
        std::alloc::handle_alloc_error(std::alloc::Layout::new::<u8>());
    }
    server_methods::init_pipe_sockets(serv, handle, None);
}

/// A thread's main inside `worker_thread_start`: its server, slot and kind; the
/// manager has no worker.
fn run_main(serv: view::Server<'_>, slot: u16, kind: WorkerType) {
    let worker = (kind != WorkerType::Manager).then(|| serv.worker_record(slot));
    let Some(worker) = worker.flatten() else {
        let config = serv.config();
        let (workers, tasks) = (config.worker_num.get(), config.task_worker_num.get());
        for id in 0..tasks {
            spawn(serv, workers + id, WorkerType::Task);
        }
        for id in 0..workers {
            spawn(serv, id, WorkerType::Event);
        }
        let users = u32::try_from(serv.workers().user_count()).unwrap_or(u32::MAX);
        for id in 0..users {
            spawn(serv, tasks + workers + id, WorkerType::User);
        }
        let callbacks = &serv.state().callbacks;
        callbacks.call_server(ServerSlot::ManagerStart, serv);
        if swoole_rs_corebase::process::pool::bailout_pending() {
            return;
        }
        let manager = manager(serv);
        wait(serv, &manager);
        if swoole_rs_corebase::process::pool::bailout_pending() {
            return;
        }
        manager.begin_shutdown();
        shutdown_workers(serv, &manager);
        callbacks.call_server(ServerSlot::ManagerStop, serv);
        return;
    };
    // The task pool copies a hook out before it runs it: the pool's own code, every
    // task worker thread and PHP code a hook runs (`$server->stats()`) reach the
    // record meanwhile.
    let pool = serv.task_pool_ref();
    match worker.kind() {
        Some(WorkerType::Event) => crate::thread_ops::main_loop(serv, slot),
        Some(WorkerType::Task) => {
            pool.call_on_worker_start(worker);
            if swoole_rs_corebase::process::pool::bailout_pending() {
                return;
            }
            _ = pool.call_main_loop(worker);
            if swoole_rs_corebase::process::pool::bailout_pending() {
                return;
            }
            pool.call_on_worker_stop(worker);
        }
        _ => serv.state().callbacks.user_worker_start(serv, worker),
    }
}

/// `ThreadFactory::wait`: the manager thread's loop.
fn wait(serv: view::Server<'_>, manager: &ThreadManager) {
    let mut reload: Option<Reload> = None;
    loop {
        match manager.next(swoole_rs_corebase::timer::swoole_timer_get_next_msec()) {
            Some(Wake::Reload(all)) => {
                let first = if all {
                    0
                } else {
                    u16::try_from(serv.config().worker_num.get()).unwrap_or(u16::MAX)
                };
                serv.state()
                    .callbacks
                    .call_server(ServerSlot::BeforeReload, serv);
                if swoole_rs_corebase::process::pool::bailout_pending() {
                    return;
                }
                reload = Some(Reload::new(first..all_core_worker_num(serv)));
                advance_reload(serv, manager, &mut reload);
                continue;
            }
            Some(Wake::Exit) => break,
            Some(Wake::Exited(slot)) => {
                restart(serv, manager, slot);
                if let Some(task) = &mut reload {
                    task.complete(slot);
                }
            }
            None => {}
        }
        if swoole_rs_corebase::timer::swoole_timer_is_available() {
            swoole_rs_corebase::timer::swoole_timer_select();
        }
        if swoole_rs_corebase::process::pool::bailout_pending() {
            return;
        }
        if serv.state().running() {
            advance_reload(serv, manager, &mut reload);
        }
    }
}

/// Rejoin an exited worker thread, report an abnormal exit, and respawn it.
fn restart(serv: view::Server<'_>, manager: &ThreadManager, slot: u16) {
    let Some(worker) = serv.worker_record(slot) else {
        swoole_rs_corebase::fatal("an exited thread without its worker");
    };
    let id = worker.id();
    let exit_status = manager.thread(id as usize).exit_status();
    if exit_status != 0 {
        let status = ExitStatus::new(worker.pid(), exit_status << 8);
        crate::event_worker::native::call_worker_error_callback(serv, worker, &status);
    }
    join(manager, id);
    let Some(kind @ (WorkerType::Event | WorkerType::Task | WorkerType::User)) = worker.kind()
    else {
        swoole_rs_corebase::fatal("an exited thread of an unknown worker type");
    };
    spawn(serv, id, kind);
}

/// `ThreadFactory::do_reload`: ask the next worker to stop.
fn advance_reload(serv: view::Server<'_>, manager: &ThreadManager, reload: &mut Option<Reload>) {
    let Some(task) = reload else { return };
    task.advance(|id| crate::event_worker::native::kill_worker(serv, id.into()));
    if task.remaining == 0 {
        *reload = None;
        manager.finish_reload();
        serv.state()
            .callbacks
            .call_server(ServerSlot::AfterReload, serv);
    }
}

pub(crate) fn reload_worker_threads(serv: view::Server<'_>, reload_all_workers: bool) -> bool {
    let which = if reload_all_workers { "all" } else { "task" };
    if serv.config().task_worker_num.get() == 0 && !reload_all_workers {
        log::error_log(
            WARNING,
            E::SW_ERROR_OPERATION_NOT_SUPPORT as c_int,
            c"ThreadFactory::reload",
            format_args!("Cannot reload {which} workers, task workers are not started"),
        );
        return false;
    }
    let manager = &manager(serv);
    // One reload at a time.
    if !manager.begin_reload(reload_all_workers) {
        log::set_last_error(E::SW_ERROR_OPERATION_NOT_SUPPORT as c_int);
        return false;
    }
    log::info(format_args!(
        "Notify the manager thread to restart {which} worker threads."
    ));
    true
}
