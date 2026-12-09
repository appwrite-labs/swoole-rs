//! The task pool's native side: its callbacks (`TaskWorker_*`), the coroutine loop
//! over its pipe, the commands sent to it and `Server::finish`, which sends a task's
//! result back to the worker that dispatched it.
use crate::Mode;
use core::cell::Cell;
use core::ffi::c_int;
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::constants::TaskFlag;
use swoole_rs_corebase::locks::SharedMutex;
use swoole_rs_corebase::process::methods::{
    send_pipe_message, set_worker_type, swoole_get_worker_id, swoole_set_worker_id,
    worker_set_max_request,
};
use swoole_rs_corebase::process::pool::PIPE_MASTER;
use swoole_rs_corebase::process::process_pool::{Hooks, PoolRef};
use swoole_rs_corebase::process::task_file::{Packed, TaskBuffer};
use swoole_rs_corebase::process::task_sync::ResultSlot;
use swoole_rs_corebase::process::worker_record::{
    Worker, WorkerStatus, WorkerType, swr_v1_worker_init, swr_v1_worker_shutdown,
};
use swoole_rs_corebase::reactor::ErrorHandler::ConnectionDefault;
use swoole_rs_corebase::reactor::Events;
use swoole_rs_corebase::reactor::{Event, Running, Socket};
use swoole_rs_corebase::{CCast, DataHead, log};
use swoole_rs_error::ErrorCode as E;

use crate::callbacks::{CallbackError, CallbackResult, TaskSlot};
use crate::event_worker::native::{
    call_worker_stop_callback, stop_async_worker, swr_workers_signal_set, worker_signal_handler,
    worker_start_callback,
};
use crate::objects::{Reactor, in_worker_bus, set_nonblock, worker_pipe};
use crate::view;
use swoole_rs_corebase::log::LogLevel::{SW_LOG_ERROR, SW_LOG_WARNING};

#[cfg(test)]
#[path = "../../../../tests/modules/ports/task_worker_lifecycle.rs"]
mod lifecycle_tests;

/// `SW_FD_PIPE` and `SW_EVENT_WRITE`.
const FD_PIPE: c_int = swoole_rs_corebase::constants::FdType::SW_FD_PIPE as c_int;
/// `SW_LOG_WARNING`, `SW_LOG_ERROR`, `SW_ERROR_SOCKET_POLL_TIMEOUT` and
/// `SW_ERROR_SERVER_SEND_TO_WOKER_TIMEOUT`.
const POLL_TIMEOUT: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SOCKET_POLL_TIMEOUT as c_int;
const SEND_TO_WORKER_TIMEOUT: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_SERVER_SEND_TO_WOKER_TIMEOUT as c_int;
/// `sizeof(EventData)`.
const EVENT_DATA_SIZE: usize = swoole_rs_corebase::constants::SW_IPC_MAX_SIZE as usize;

/// `swoole::EventData`, aligned for its head, to read a task into.
#[repr(align(8))]
struct EventData([u8; EVENT_DATA_SIZE]);

thread_local! {
    /// The current task callback's head, restored when nested dispatch returns.
    static LATEST_TASK: Cell<Option<DataHead>> = const { Cell::new(None) };
}

/// `Server::init_task_workers()`, after the task pool is made and before it starts:
/// its callbacks, its scheduling and its workers.
pub(crate) fn init(serv: view::Server<'_>) -> bool {
    let config = serv.config();
    let (mode, coroutine) = (config.task_ipc(), config.task_enable_coroutine.get());
    if !super::coroutines_allowed(mode, coroutine) {
        return false;
    }
    let pool = serv.task_pool_ref();
    crate::shared::hold_server(serv);
    let hooks = Hooks {
        on_task: Some(on_task),
        on_worker_start: Some(on_start),
        on_worker_stop: Some(on_stop),
        // A coroutine task worker runs its tasks in an event loop.
        main_loop: coroutine.then_some(loop_async),
        ..Hooks::default()
    };
    pool.install(&hooks);
    if super::schedule_by_sysvmsg(mode) {
        pool.set_schedule_by_sysvmsg(true);
    }
    for index in 0..config.task_worker_num.get() as usize {
        if let Some(worker) = pool.worker(index) {
            crate::server_methods::store_pipe_fd(serv, worker);
        }
    }
    true
}

/// `TaskWorker_onTask`: the pool's task callback.
fn on_task(pool: PoolRef<'_>, worker: Worker<'_>, task: Packed<'_>) -> CallbackResult {
    run_task(
        crate::shared::pool_server(pool).ok_or(CallbackError::Missing)?,
        worker,
        task,
    )
}

/// `TaskWorker_onTask`: one task, pipe message, shutdown or command.
fn run_task(serv: view::Server<'_>, worker: Worker<'_>, task: Packed<'_>) -> CallbackResult {
    struct RestoreTask(Option<DataHead>);
    impl Drop for RestoreTask {
        fn drop(&mut self) {
            LATEST_TASK.set(self.0);
        }
    }
    let head = task.head();
    // Restore the enclosing task on every exit, including a PHP bailout.
    let _restore = RestoreTask(LATEST_TASK.replace(Some(head)));
    worker.set_status(WorkerStatus::busy(true));
    let callbacks = &serv.state().callbacks;
    let ret = match head.event() {
        Some(ServerEvent::PipeMessage) => {
            callbacks.pipe_message(serv, task);
            Ok(())
        }
        Some(ServerEvent::Shutdown) => {
            if swoole_rs_corebase::reactor::event_api::swoole_event_is_available() {
                stop_async_worker(serv, worker);
            } else {
                swr_v1_worker_shutdown(worker);
            }
            return Ok(());
        }
        Some(ServerEvent::CommandRequest) => command(serv, worker, task)
            .then_some(())
            .ok_or(CallbackError::Failed),
        _ => {
            let ret = callbacks.task(TaskSlot::Task, serv, task);
            if swoole_rs_corebase::process::pool::bailout_pending() {
                return ret;
            }
            // Only server tasks count as requests, not pipe messages or commands.
            worker.add_request_count();
            ret
        }
    };
    if swoole_rs_corebase::process::pool::bailout_pending() {
        return ret;
    }
    worker.set_status(WorkerStatus::busy(false));
    ret
}

/// `TaskWorker_call_command_handler`: the command `task` names, answered over the
/// command reply socket; false when no reply could be sent.
fn command(serv: view::Server<'_>, worker: Worker<'_>, task: Packed<'_>) -> bool {
    let head = task.head();
    let state = serv.state();
    let Some(handler) = crate::commands::handler(state, i32::from(head.server_fd)) else {
        log::error_log(
            SW_LOG_ERROR,
            E::SW_ERROR_SERVER_INVALID_COMMAND as c_int,
            c"TaskWorker_call_command_handler",
            format_args!("Unknown command[{}]", head.server_fd),
        );
        return true;
    };
    // A copy: the handler may use the thread buffer the message unpacks into.
    let message = swoole_rs_corebase::buffer::string::with_thread_buffer(|buffer| {
        task.unpack(buffer).map(|(data, _)| data.to_vec())
    });
    let Some(message) = message else {
        return true;
    };
    let Some(sock) = crate::commands::reply_socket(state, serv) else {
        return false;
    };
    let id = u16::try_from(worker.id()).unwrap_or(u16::MAX);
    let reply = (state.message_bus(), sock);
    crate::commands::answer(&handler, serv, &message, reply, head.fd, id)
}

/// `TaskWorker_onStart`.
fn on_start(pool: PoolRef<'_>, worker: Worker<'_>) {
    let Some(serv) = crate::shared::pool_server(pool) else {
        return;
    };
    swoole_set_worker_id(worker.id());
    set_worker_type(WorkerType::Task);
    // Make the task worker support asynchronous.
    let coroutine = serv.config().task_enable_coroutine.get();
    if coroutine && swoole_rs_corebase::reactor::swoole_event_init(0).is_err() {
        let m = format_args!("[TaskWorker] create reactor failed");
        log::error(c"TaskWorker_onStart", m);
        return;
    }
    if serv.config().mode_ != Mode::Thread {
        swoole_rs_corebase::swr_v1_core_set_enable_signalfd(coroutine);
    }
    if !coroutine {
        swoole_rs_corebase::reactor::set_thread_reactor(core::ptr::null_mut());
    }
    swr_v1_worker_init(worker);
    worker_set_max_request(pool.max_request(), pool.max_request_grace());
    signal_init(serv);
    worker_start_callback(serv, worker);
}

/// `Server::worker_signal_init`, leaving SIGPIPE to a task's own code; none in
/// thread mode, where the process's signals are the master's.
fn signal_init(serv: view::Server<'_>) {
    if serv.config().mode_ == Mode::Thread {
        return;
    }
    let none = crate::event_worker::SignalHandler::None;
    for (signo, handler) in crate::event_worker::signals(none) {
        if handler == crate::event_worker::SignalHandler::Own && signo != libc::SIGTERM {
            use swoole_rs_corebase::process::signal_upstream::{self, Handler};
            _ = signal_upstream::set(signo, Handler::new(worker_signal_handler), true);
        } else {
            swr_workers_signal_set(signo, handler, worker_signal_handler);
        }
    }
}

/// `TaskWorker_onStop`.
fn on_stop(pool: PoolRef<'_>, worker: Worker<'_>) {
    swoole_rs_corebase::reactor::swoole_event_free();
    if let Some(serv) = crate::shared::pool_server(pool) {
        call_worker_stop_callback(serv, worker);
    }
}

/// `TaskWorker_loop_async`: the coroutine task worker's event loop over its pipe.
fn loop_async(pool: PoolRef<'_>, worker: Worker<'_>) -> CallbackResult {
    let serv = crate::shared::pool_server(pool).ok_or(CallbackError::Missing)?;
    let (state, config) = (serv.state(), serv.config());
    worker.set_status(WorkerStatus::busy(false));
    in_worker_bus(state, config, worker_pipe(worker, false), |pipe| {
        set_nonblock(*pipe);
        let reactor = Reactor::thread();
        reactor.hold_server(serv);
        reactor.add(pipe, Events::READ);
        reactor.set_handlers(FD_PIPE, Some(on_pipe_receive), None, ConnectionDefault);
    });
    // A task's result may be larger than a pipe's buffer: let every worker's grow.
    let workers = config.worker_num.get() + config.task_worker_num.get();
    for id in (0..workers).filter_map(|id| u16::try_from(id).ok()) {
        for pipe in [serv.worker_pipe(id, false), serv.worker_pipe(id, true)] {
            in_worker_bus(state, config, pipe, |pipe| {
                pipe.edit(|pipe| pipe.limit_output(u32::MAX));
            });
        }
    }
    swoole_rs_corebase::reactor::event_api::swoole_event_wait().map_err(|_| CallbackError::Failed)
}

/// `TaskWorker_onPipeReceive`: a task from a worker, in the coroutine loop.
fn on_pipe_receive(reactor: Running<'_>, event: &mut Event) -> bool {
    let Some(serv) = Reactor::running(reactor).server() else {
        return false;
    };
    let id = u16::try_from(swoole_get_worker_id()).unwrap_or(u16::MAX);
    let Some(worker) = serv.worker_record(id) else {
        return false;
    };
    let fd = event.socket().map_or(-1, |socket| socket.fd());
    let mut buf = EventData([0; EVENT_DATA_SIZE]);
    let task = swoole_rs_corebase::sys::read(fd, &mut buf.0)
        .filter(|&read| read > 0)
        .and_then(|read| Packed::from_bytes(buf.0.get(..read)?));
    let Some(task) = task else {
        let m = format_args!("read({fd}, {EVENT_DATA_SIZE}) failed");
        log::sys_warning(c"TaskWorker_onPipeReceive", m);
        return false;
    };
    let ret = run_task(serv, worker, task);
    // The maximum number of requests: the worker exits.
    if worker.exceeded_max_request() {
        stop_async_worker(serv, worker);
    }
    ret.is_ok()
}

/// `Server::finish(data, data_len, flags, current_task)`: the task's result to the
/// worker that sent it, through its pipe (nonblocking tasks) or the shared result
/// slot and its notify pipe (blocking ones). With no `current_task`, the task this
/// worker is handling; false outside its callback.
#[must_use]
pub fn finish(
    serv: view::Server<'_>,
    data: &[u8],
    flags: c_int,
    current_task: Option<&DataHead>,
) -> bool {
    let latest = LATEST_TASK.get();
    let task = current_task.or(latest.as_ref());
    let Some(task) = super::answerable(serv.config().task_worker_num.get(), task) else {
        return false;
    };
    let source = task.reactor_id.cast_unsigned();
    if u32::from(source) >= serv.config().worker_num.get() {
        log::warning(
            c"Server::finish",
            format_args!("invalid event worker id[{}]", task.reactor_id),
        );
        return false;
    }
    let Some(worker) = serv.worker_record(source) else {
        log::warning(
            c"Server::finish",
            format_args!("invalid worker_id[{source}]"),
        );
        return false;
    };
    let flags = flags.c_cast::<u16>();
    let reply = |buf: &mut TaskBuffer, flags| {
        let packed = buf.pack_result(data, task);
        buf.add_flags(flags);
        packed
    };
    let mut buf = TaskBuffer::default();
    let sent = if TaskFlag::from_bits(task.ext_flags).contains(TaskFlag::SW_TASK_NONBLOCK) {
        if !reply(&mut buf, super::nonblocking_flags(flags, task.ext_flags)) {
            log::warning(c"Server::finish", format_args!("large task pack failed()"));
            return false;
        }
        match stream_connection(worker) {
            Some(connection) => send_stream(connection.socket(), data),
            None => send_pipe_message(
                crate::process_pool_native(),
                worker,
                buf.packed().bytes(),
                PIPE_MASTER,
            ),
        }
    } else {
        let (Some(slot), Some(pipe)) = (
            super::result_slot(serv, source),
            serv.task_notify_pipe(source),
        ) else {
            log::warning(
                c"Server::finish",
                format_args!("no result slot for worker {source}"),
            );
            return false;
        };
        let lock = worker.lock();
        let wait_all = TaskFlag::from_bits(task.ext_flags).contains(TaskFlag::SW_TASK_WAITALL);
        if !wait_all {
            if data.len() >= swoole_rs_corebase::constants::SW_IPC_BUFFER_SIZE {
                _ = lock.map(SharedMutex::lock);
                let waiting = slot.awaits(task);
                _ = lock.map(SharedMutex::unlock);
                if !waiting {
                    return false;
                }
            }
            // File I/O must not keep the waiter from timing out and reusing its slot.
            if !reply(&mut buf, flags) {
                log::warning(c"Server::finish", format_args!("large task pack failed()"));
                return false;
            }
        }
        _ = lock.map(SharedMutex::lock);
        let waiting = slot.awaits(task);
        if waiting {
            if wait_all {
                write_waitall(slot, &mut buf, |buf| reply(buf, flags));
            } else {
                slot.store(buf.packed().bytes());
            }
        }
        _ = lock.map(SharedMutex::unlock);
        if !waiting {
            buf.packed().discard();
            return false;
        }
        let flag = 1u64.to_ne_bytes();
        super::notify(
            || swoole_rs_corebase::tls::socket_pair::write_from(pipe, &flag),
            || {
                let error = errno();
                pipe.master_end().is_some_and(|socket| {
                    socket.catch_error(error) == swoole_rs_corebase::reactor::Caught::Wait
                })
            },
            || {
                pipe.master_end()
                    .is_some_and(|socket| socket.wait_event(-1, Events::WRITE))
            },
        )
    };
    if sent.is_none() {
        let error = errno();
        let timed_out =
            error == libc::EAGAIN || error == libc::ETIMEDOUT || log::last_error() == POLL_TIMEOUT;
        if timed_out {
            let m = format_args!("send result to worker timed out");
            log::error_log(SW_LOG_WARNING, SEND_TO_WORKER_TIMEOUT, c"Server::finish", m);
        } else {
            log::sys_warning(
                c"Server::finish",
                format_args!("send result to worker failed"),
            );
        }
        return false;
    }
    true
}

/// A waitall task's result, appended to the temporary file its result `slot` names,
/// and the slot's count of results raised. An empty result when it can't be packed.
fn write_waitall(
    slot: ResultSlot<'_>,
    buf: &mut TaskBuffer,
    reply: impl FnOnce(&mut TaskBuffer) -> bool,
) {
    let path = slot.result_path();
    let Ok(file) =
        swoole_rs_corebase::ossupport::file_open(-1, &path, libc::O_APPEND | libc::O_WRONLY, 0)
    else {
        return;
    };
    // A failed pack leaves the result empty.
    if !reply(buf) {
        log::warning(c"Server::finish", format_args!("large task pack failed()"));
    }
    let bytes = buf.packed().bytes();
    if swoole_rs_corebase::ossupport::fd_write_all(file, true, bytes) != bytes.len() {
        let (path, len) = (path.to_string_lossy(), bytes.len());
        log::sys_warning(
            c"Server::finish",
            format_args!("write({path}, {len}) failed"),
        );
    }
    slot.add_finished();
    swoole_rs_corebase::ossupport::file_close(file);
}

/// The stream pool's connection for the task `worker` runs: none in an event
/// worker's pool, which has no IPC state.
fn stream_connection(
    worker: Worker<'_>,
) -> Option<std::rc::Rc<swoole_rs_corebase::reactor::OwnedSocket>> {
    let pool = worker.pool_ref()?;
    if !pool.use_socket() {
        return None;
    }
    pool.ipc_connection()?.downcast().ok()
}

/// The result over a stream: its length, big-endian, then its bytes.
fn send_stream(socket: Socket<'_>, data: &[u8]) -> Option<usize> {
    let send = |data: &[u8]| swoole_rs_corebase::tls::upstream::send_sync(socket, data, 0);
    match send(&data.len().c_cast::<u32>().to_be_bytes())? {
        0 => Some(0),
        _ => send(data),
    }
}

use swoole_rs_corebase::sys::errno;
