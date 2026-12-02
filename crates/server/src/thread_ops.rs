//! The reactor-thread ops over a thread's own state that were master.cc's: its
//! entry and setup, its message bus and worker pipes, the messages workers send
//! it, its timers and the server methods it calls. Each is a Rust call: the bus
//! is crates/bus', the methods are this crate's and `corebase::process`' and
//! crates/ports', reached under their upstream symbols.
use crate::Mode;
use crate::reactor_thread::{connections, send_event};
use core::ffi::{c_int, c_long};
use swoole_rs_corebase::constants::SocketTypeCode;
use swoole_rs_corebase::reactor::ErrorHandler::ConnectionDefault;
use swoole_rs_corebase::reactor::Events;
use swoole_rs_corebase::reactor::SocketFields;
use swoole_rs_corebase::tls::socket_pair;
use swoole_rs_corebase::{DataHead, ServerEvent};

use crate::objects::worker_pipe;
use crate::reactor_handle::Reactor;
use crate::reactor_io::owns;
use swoole_rs_corebase::process::worker_record::Worker;
use swoole_rs_corebase::reactor::{Event, Running};

use crate::callbacks::TaskSlot;
use crate::event_worker::native::{
    call_worker_start_callback, call_worker_stop_callback, stop_async_worker,
};
use crate::reactor_entry as entry;
use crate::reactor_ops::ReactorContext;
use crate::{ServerState, SharedServer, factory, server_methods as methods, view};

const FD_PIPE: c_int = swoole_rs_corebase::constants::FdType::SW_FD_PIPE as c_int;

/// `thread->message_bus.get_pipe_socket(sock)`.
fn pipe_socket<'b>(
    bus: &'b crate::objects::Bus<'_>,
    pipe: Option<swoole_rs_corebase::reactor::Heap<'_>>,
) -> Option<swoole_rs_corebase::reactor::Heap<'b>> {
    bus.pipe_socket(*pipe?)
}

/// The server's worker `id`, if it has one.
fn worker(serv: view::Server<'_>, id: impl TryInto<u16>) -> Option<Worker<'_>> {
    serv.worker_record(id.try_into().unwrap_or(u16::MAX))
}

/// `Server::heartbeat_check`'s timer, which `reactor` arms for itself and runs on
/// its thread.
fn heartbeat_timer(
    state: &ServerState,
    reactor: Reactor,
) -> Option<swoole_rs_corebase::timer::Held> {
    let msec = c_long::from(state.config_ref().heartbeat_check_interval.get()) * 1000;
    swoole_rs_corebase::timer::add_fn(msec, true, move || {
        if let Some(serv) = reactor.server() {
            crate::reactor_thread::heartbeat_check(serv, reactor);
        }
    })
}

/// `ReactorThread::init`: thread `id`'s reactor handlers, its UDP ports, worker
/// pipes and message bus; `None` when the context lacks its reactor or thread.
fn init_thread(ctx: &mut ReactorContext<'_>, state: &ServerState, id: u16) -> Option<c_int> {
    let (server, handle) = (ctx.serv, ctx.reactor?);
    let (config, tables) = (state.config_ref(), state.tables_ref());
    handle.hold_server(server);
    let reactor = handle.handle();
    reactor.set_id(id);
    reactor.set_wait_exit(false);
    reactor.set_max_socket(tables.max_connection());
    reactor.set_close(Some(entry::close_connection));
    handle.set_error_handler(entry::on_close);
    handle.set_handlers(
        FD_PIPE,
        Some(on_pipe_read),
        Some(entry::on_pipe_write),
        ConnectionDefault,
    );
    let reactors = config.reactor_num.get();
    // Listen on this thread's UDP ports.
    if config.have_dgram_sock.get() {
        for (index, port) in state.ports.iter().enumerate() {
            let dgram = matches!(port.config().r#type, 2 | 4 | 6);
            if !dgram || !owns(i64::from(port.fd()), reactors, id) {
                continue;
            }
            let socket = server.port_socket_at(index)?;
            let fd = socket.fd();
            // The connection table's slot for the listening fd, holding its port.
            let serv_sock = state.hold_port(index, fd)?;
            serv_sock.set_fd(fd);
            serv_sock.set_socket_type(SocketTypeCode(port.config().r#type));
            // The reactor thread that reads the datagram port.
            port.config()
                .thread_id
                .set(crate::reactor_ops::pthread_self());
            if !handle.change(
                socket,
                swoole_rs_corebase::reactor::ChangeOp::Add,
                Events::READ,
            ) {
                return Some(-1);
            }
        }
    }
    crate::reactor_thread::init_reactor(server, handle);
    let thread = ctx.thread_record()?;
    let bus = thread.message_bus();
    // The server's live command pipe, whose end the bus keeps a record of too.
    let command = config
        .command_pipe()
        .and_then(|pipe| Some(pipe.worker_end()?.fd()));
    methods::init_pipe_sockets(server, bus, command);
    if config.mode_ == Mode::Thread {
        bus.rust().set_defer_write();
        let worker = worker(server, id)?;
        crate::worker_methods::init_event_worker(server, worker);
        if let Some(sock) = pipe_socket(&bus, worker_pipe(worker, false)) {
            let _ = handle.add(sock, Events::READ);
        }
        if config.heartbeat_check_interval.get() > 0 {
            thread.heartbeat_timer.set(heartbeat_timer(state, handle));
        }
    }
    if config.command_pipe().is_some() {
        thread.pipe_command.set(bus.pipe_fd(command?).cast());
    }
    bus.rust().count_ids(state.msg_ids.get()?);
    bus.set_always_chunked();
    if !bus.alloc_buffer(config.ipc_max_size() as usize) {
        return Some(-1);
    }
    for w in (0..config.worker_num.get()).filter(|&w| owns(i64::from(w), reactors, id)) {
        let Some(worker) = worker(server, w) else {
            return Some(-1);
        };
        let sock = pipe_socket(&bus, worker_pipe(worker, true));
        if sock.is_none_or(|sock| !handle.add(sock, Events::READ)) {
            return Some(-1);
        }
        // Only synchronous sends go to the notify pipe: thread-safe, no separate memory.
        if thread.notify_worker.get().is_none() && worker_pipe(worker, false).is_some() {
            thread.notify_worker.set(u16::try_from(w).ok());
        }
    }
    if config.mode_ == Mode::Thread
        && !bus.rust().pipes().all(|pipe| {
            pipe.read(SocketFields::output_drained)
                || handle.interest(pipe, swoole_rs_corebase::reactor::Interest::AddWrite)
        })
    {
        return Some(-1);
    }
    if config.mode_ == Mode::Process
        && !config.single_thread.get()
        && config.heartbeat_check_interval.get() > 0
    {
        let mut pipe = socket_pair::unix_socket(false, libc::SOCK_DGRAM);
        let size = swoole_rs_corebase::constants::SW_IPC_BUFFER_MAX_SIZE as usize;
        if !socket_pair::unix_socket_set_buffer_size(&pipe, size)
            || pipe
                .worker_end()
                .is_none_or(|reader| !handle.add(reader, Events::READ))
        {
            socket_pair::drop(&mut pipe);
            return Some(-1);
        }
        // Each PROCESS owner is initialized once, before the master starts the producer.
        if let Err(mut duplicate) = thread.heartbeat_pipe.set(pipe) {
            socket_pair::drop(&mut duplicate);
            return Some(-1);
        }
    }
    Some(0)
}

/// The destroy callback of a reactor thread's reactor: close its connections.
struct CloseConnections(Reactor);

impl swoole_rs_corebase::reactor::event_api::Deferred for CloseConnections {
    fn run(self) {
        // A reactor thread's reactor, which runs its destroy callbacks on its own
        // thread while it lives.
        if let Some(serv) = self.0.server() {
            crate::reactor_thread::close_reactor_connections(serv, self.0);
        }
    }

    /// Queued after the destroy pass, it closes nothing, as the native callback did.
    fn dispose(self) {}
}

/// What a reactor thread Rust starts runs, on its new reactor thread, through the
/// share the thread holds: it drops as the thread ends, before the master's join returns.
fn reactor_thread_entry(server: view::Server<'_>, id: u16) {
    swoole_rs_corebase::swoole_thread_init(false);
    main_loop(server, id);
    swoole_rs_corebase::swoole_thread_clean(false);
}

/// What the heartbeat thread Rust starts runs, its signals blocked, through its
/// share as [`reactor_thread_entry`] does.
pub(crate) fn heartbeat_main(server: view::Server<'_>) {
    // Else a process-directed signal (the shutdown's SIGTERM) can land here rather
    // than on the master's signalfd, and its default action kills the master.
    swoole_rs_corebase::signal_block_all();
    let reactors = server.state().config_ref().reactor_num.get();
    // upstream sets THREAD_HEARTBEAT, then overwrites the type with this.
    let kind = (reactors.wrapping_add(1) & 0xff) as u8;
    swoole_rs_corebase::set_thread(kind, swoole_rs_corebase::thread_id());
    heartbeat_thread(server);
}

/// `Server::start_reactor_threads`, in the master: listen, start the reactor
/// threads (or set up the single one and its timer), then run the master thread.
pub(crate) fn start_reactor_threads(serv: view::Server<'_>) -> bool {
    let state = serv.state();
    let config = state.config_ref();
    if swoole_rs_corebase::reactor::swoole_event_init(0).is_err() {
        return false;
    }
    let reactor = Reactor::thread();
    for (index, port) in state.ports.iter().enumerate() {
        if matches!(port.config().r#type, 2 | 4 | 6) {
            continue;
        }
        if !(crate::port_config::methods().listen)(port.config()) {
            swoole_rs_corebase::reactor::swoole_event_free();
            return false;
        }
        if let Some(socket) = serv.port_socket_at(index) {
            reactor.change(
                socket,
                swoole_rs_corebase::reactor::ChangeOp::Add,
                Events::READ,
            );
        }
    }
    methods::store_listen_socket(serv);
    let single = config.single_thread.get();
    if single {
        // Thread 0's setup over the master's reactor; it runs the one loop.
        let mut init = ReactorContext::new(serv, Some(reactor));
        init.thread = state.tables_ref().reactor_thread(0);
        if let Some(record) = init.thread_record() {
            let id = u16::try_from(record.id.get()).unwrap_or_default();
            let _ = init_thread(&mut init, state, id);
        }
    } else {
        // a special id for the master thread
        let id = config.reactor_num.get();
        reactor.handle().set_id(id);
        swoole_rs_corebase::set_thread(swoole_rs_corebase::thread_kind(), id);
        for id in 0..config.reactor_num.get() {
            let share = SharedServer::of(serv);
            ServerState::start_thread(serv, id.into(), move || {
                reactor_thread_entry(share.view(), id);
            });
        }
    }
    if single && config.heartbeat_check_interval.get() > 0 {
        config
            .heartbeat_timer
            .store(heartbeat_timer(state, reactor));
    }
    methods::start_master_thread(serv, reactor)
}

/// `Server::reactor_thread_main_loop`: reactor thread `id`'s setup, its event loop
/// and its cleanup.
pub(crate) fn main_loop(serv: view::Server<'_>, id: u16) {
    let state = serv.state();
    let mut ctx = ReactorContext::new(serv, None);
    ctx.thread = state.tables_ref().reactor_thread(usize::from(id));
    let Some(record) = ctx.thread_record() else {
        return;
    };
    record.id.set(c_int::from(id));
    crate::objects::set_thread_bus(Some(crate::objects::ThreadBus::Reactor(usize::from(id))));
    let mode = state.config_ref().mode_;
    if swoole_rs_corebase::reactor::swoole_event_init(0).is_err() {
        if mode == Mode::Process {
            methods::reactor_barrier(serv);
        }
        return;
    }
    ctx.reactor = Some(Reactor::thread());
    if mode != Mode::Thread {
        swoole_rs_corebase::set_thread(crate::THREAD_REACTOR, id);
    }
    let initialized = init_thread(&mut ctx, state, id);
    if mode == Mode::Process {
        methods::reactor_barrier(serv);
    }
    if initialized != Some(0) {
        swoole_rs_corebase::reactor::swoole_event_free();
        return;
    }
    let worker = || worker(serv, id);
    if mode == Mode::Thread {
        let Some(worker) = worker() else {
            return;
        };
        // WorkerStart can immediately send through another worker's reactor pipe.
        call_worker_start_callback(serv, worker);
        if swoole_rs_corebase::process::pool::bailout_pending() {
            return;
        }
    }
    #[expect(
        clippy::let_underscore_must_use,
        reason = "upstream's reactor thread ignores its loop's result: it cleans up either way"
    )]
    let _ = swoole_rs_corebase::reactor::event_api::swoole_event_wait();
    if swoole_rs_corebase::process::pool::bailout_pending() {
        // The replacement thread reads the rest of a packet this one began: what it
        // reassembled so far goes back to this thread's allocator while it lives.
        record.message_bus().clear();
        record.message_bus().free_buffer();
        return;
    }
    if mode == Mode::Thread
        && let Some(worker) = worker()
    {
        call_worker_stop_callback(serv, worker);
    }
    record.message_bus().free_buffer();
}

/// The heartbeat thread: every interval, ask reactor threads to force-close
/// connections idle past their port's heartbeat time.
fn heartbeat_thread(serv: view::Server<'_>) {
    let Some(min_idle) = serv
        .ports()
        .iter()
        .map(|port| port.config().heartbeat_idle_time.get())
        .filter(|&idle| idle > 0)
        .min()
    else {
        return;
    };
    let state = serv.state();
    while state.heartbeat_running() {
        let now = swoole_rs_corebase::microtime();
        for (session, owner) in idle_sessions(serv, now, min_idle) {
            if !state.heartbeat_running() {
                break;
            }
            if !send_close_force(serv, owner, session) {
                swoole_rs_corebase::log::sys_warning(
                    c"heartbeat_thread",
                    format_args!("send heartbeat close to reactor#{owner} failed"),
                );
            }
        }
        let interval = state.config_ref().heartbeat_check_interval.get();
        if state.heartbeat_running() {
            std::thread::park_timeout(core::time::Duration::from_secs(u64::from(interval)));
        }
    }
}

/// Recent activity skips the slot lock. Copy the generation and owner under
/// the lock, then release it before the producer can block writing to the pipe.
fn idle_sessions(
    serv: view::Server<'_>,
    now: f64,
    min_idle: u16,
) -> impl Iterator<Item = (c_long, u8)> {
    connections(serv.state())
        .take_while(move |_| serv.state().heartbeat_running())
        .filter_map(move |conn| {
            let last_recv = conn.last_recv_time();
            if last_recv == 0.0 || last_recv > now - f64::from(min_idle) {
                return None;
            }
            let _guard = conn.hold_slot();
            let session = conn.session_id();
            (session > 0 && conn.is_active() && !serv.healthy(now, conn))
                .then(|| (session, conn.reactor_id()))
        })
}

fn send_close_force(serv: view::Server<'_>, owner: u8, session: c_long) -> bool {
    let writer = serv
        .state()
        .tables_ref()
        .reactor_thread(usize::from(owner))
        .and_then(crate::reactor_ops::ThreadRecord::heartbeat_writer);
    let head = DataHead {
        fd: session,
        kind: ServerEvent::CloseForce.code(),
        reactor_id: owner.into(),
        ..DataHead::default()
    };
    writer.is_some_and(|writer| send_event(writer, &head))
}

/// `ReactorThread_onPipeRead`: a worker's message.
fn on_pipe_read(reactor: Running<'_>, event: &mut Event) -> bool {
    let reactor = Reactor::running(reactor);
    // The handler is registered only on reactors that hold a server.
    let Some(serv) = reactor.server() else {
        return false;
    };
    let mut ctx = ReactorContext::new(serv, Some(reactor));
    ctx.thread = serv
        .state()
        .tables_ref()
        .reactor_thread(usize::from(reactor.handle().id()));
    pipe_read(&ctx, event).is_some_and(|status| status >= 0)
}

/// `ReactorThread_onPipeRead`: the messages workers send their reactor thread,
/// until the pipe is drained.
fn pipe_read(ctx: &ReactorContext<'_>, event: &Event) -> Option<c_int> {
    let (serv, reactor) = (ctx.serv, ctx.reactor?);
    let state = serv.state();
    let thread = ctx.thread_record()?;
    let bus = thread.message_bus();
    let sock = event.socket()?;
    let mut closes = 0;
    loop {
        if bus.read_dgram(*sock) <= Some(0) {
            return Some(0);
        }
        let head = bus.head();
        let session = head.fd;
        match head.event() {
            Some(ServerEvent::Incoming) => {
                if let Ok(fd) = c_int::try_from(session) {
                    crate::connection::adopt(serv, reactor, fd, |port, conn| {
                        crate::connection::incoming(serv, reactor, port, conn)
                    });
                }
            }
            Some(ServerEvent::CommandRequest) => {
                let id = u16::try_from(thread.id.get()).unwrap_or_default();
                // The bus's record of the command pipe (`thread.pipe_command`).
                let end = state
                    .config_ref()
                    .command_pipe()
                    .and_then(swoole_rs_corebase::tls::socket_pair::SocketPair::worker_end);
                let pipe = end.and_then(|end| bus.pipe_socket(*end));
                crate::commands::call_command_handler(serv, bus, id, pipe);
            }
            Some(ServerEvent::CommandResponse) => {
                bus.with_packet(|reply| crate::commands::command_result(state, session, reply));
            }
            Some(ServerEvent::Shutdown) => shutdown(ctx)?,
            Some(ServerEvent::ShutdownSignal) => {
                _ = swoole_rs_corebase::process::os::kill(
                    std::process::id().cast_signed(),
                    libc::SIGTERM,
                );
            }
            Some(ServerEvent::Finish) => {
                _ = bus.with_event(|event| state.callbacks.task(TaskSlot::Finish, serv, event));
            }
            Some(ServerEvent::PipeMessage) => {
                _ = bus.with_event(|event| state.callbacks.pipe_message(serv, event));
            }
            Some(ServerEvent::CloseForce) => {
                crate::reactor_thread::close(serv, reactor, session);
                closes += 1;
            }
            Some(ServerEvent::CloseForward) => {
                if serv.config().mode_ == Mode::Process {
                    crate::conn_io::forward_close(serv, reactor, &head);
                } else {
                    factory::end(serv, session, c_int::from(head.ext_flags));
                }
            }
            _ => {
                bus.with_message(&head, |message| {
                    methods::send_event_to_connection(serv, message.info(), message.payload());
                });
            }
        }
        bus.pop();
        if closes == 64 {
            return Some(0);
        }
    }
}

/// `ReactorThread::shutdown`: stop reading this reactor's datagram ports, worker
/// pipes and connections, and let it exit once its writes drain.
pub(crate) fn shutdown(ctx: &ReactorContext<'_>) -> Option<()> {
    let (serv, reactor) = (ctx.serv, ctx.reactor?);
    let state = serv.state();
    let config = state.config_ref();
    let (reactors, id) = (config.reactor_num.get(), reactor.handle().id());
    if config.have_dgram_sock.get() {
        for (index, port) in state.ports.iter().enumerate() {
            let dgram = matches!(port.config().r#type, 2 | 4 | 6);
            if !dgram || !owns(i64::from(port.fd()), reactors, id) {
                continue;
            }
            if let Some(socket) = serv
                .port_socket_at(index)
                .filter(|s| !s.read(SocketFields::has_left_reactor))
            {
                reactor.del(*socket);
            }
        }
    }
    let thread = ctx.thread_record()?;
    if let Some(reader) = thread
        .heartbeat_pipe
        .get()
        .and_then(socket_pair::SocketPair::worker_end)
        && !reader.read(SocketFields::has_left_reactor)
    {
        reactor.del(*reader);
    }
    if let Some(timer) = thread.close_timer.take() {
        swoole_rs_corebase::timer::del_id(timer);
    }
    if let Some(timer) = thread.heartbeat_timer.take() {
        swoole_rs_corebase::timer::del_id(timer);
    }
    swoole_rs_corebase::reactor::defer_destroy_value(reactor.handle(), CloseConnections(reactor));
    if config.mode_ == Mode::Thread {
        stop_async_worker(serv, worker(serv, id)?);
        return Some(());
    }
    let bus = thread.message_bus();
    for w in (0..config.worker_num.get()).filter(|&w| owns(i64::from(w), reactors, id)) {
        if let Some(sock) = pipe_socket(&bus, worker_pipe(worker(serv, w)?, true)) {
            reactor.interest(sock, swoole_rs_corebase::reactor::Interest::RemoveRead);
        }
    }
    crate::reactor_thread::each_connection_on_reactor(state, id, |conn| {
        conn.set_recv_shutdown(true);
        let Some(sock) = conn.socket() else {
            return;
        };
        let reading = !conn.peer_closed() && !sock.read(SocketFields::has_left_reactor);
        if reading {
            reactor.interest(sock, swoole_rs_corebase::reactor::Interest::RemoveRead);
        }
    });
    reactor.handle().set_wait_exit(true);
    Some(())
}

#[cfg(test)]
#[path = "../../../tests/modules/ports/heartbeat_pipe.rs"]
mod heartbeat_tests;
