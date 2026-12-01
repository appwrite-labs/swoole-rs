//! The public `Server` methods of `src/server/master.cc`, and the `BaseFactory`
//! methods that were `src/server/base.cc`, that are one operation over a fresh
//! context. Each method fills the context the way its C++ forward did and runs over
//! it in Rust.

use crate::Mode;
use crate::factory::{CLOSE_ACTIVELY, CLOSE_RESET};
use crate::records::Lookup;
use core::ffi::{c_int, c_long};
use std::ffi::CString;
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::ServerEvent;

use crate::hybrid::hybrid;
use crate::view;
use swoole_rs_corebase::{DataHead, log};

/// `Server::start()`: false when it could not start.
#[must_use]
pub fn start(serv: view::Server<'_>) -> bool {
    crate::startup::start(serv)
}

/// `Server::store_listen_socket()`.
pub fn store_listen_socket(serv: view::Server<'_>) {
    crate::startup::store_listen_socket(serv);
}

/// Which process's signal handler runs: each is one of [`on_signal`]'s bodies.
#[derive(Clone, Copy)]
pub(crate) enum SignalBody {
    /// `Server::master_signal_handler`.
    Master,
    /// `Manager_signal_handler`.
    Manager,
    /// `Server::worker_signal_handler`.
    Worker,
}

/// The server's signal handlers: `body` over `SwooleG.server`, when there is one.
pub(crate) fn on_signal(body: SignalBody, signo: c_int) {
    let serv = swoole_rs_corebase::swr_v1_core_server();
    if serv.is_null() {
        return;
    }
    // SAFETY: the process's server (only `SharedServer::new` sets it), which its last
    // share's drop stops naming before the server is freed. The view lives for the
    // body below, which runs the server's own reaction to the signal and ends no share.
    let serv = unsafe { view::Server::from_raw(serv) };
    match body {
        SignalBody::Master => crate::control::signal(serv, signo),
        SignalBody::Manager => crate::manager::native::signal(serv, signo),
        SignalBody::Worker => crate::event_worker::native::signal(serv, signo),
    }
}

/// `Server::master_signal_handler(signo)`: the signal over `SwooleG.server`.
pub extern "C" fn master_signal_handler(signo: c_int) {
    on_signal(SignalBody::Master, signo);
}

pub use crate::control::shutdown;

/// `Server::create()`: false once created, else the hook and then startup's create.
#[must_use]
pub fn create(serv: view::Server<'_>) -> bool {
    if !serv.config().factory_.get().is_null() {
        return false;
    }
    serv.call_hook(view::ServerHook::BeforeCreate);
    crate::startup::create(serv)
}

/// `Server::destroy()`: nothing before the server is created.
pub fn destroy(serv: view::Server<'_>) {
    if !serv.config().factory_.get().is_null() {
        crate::startup::destroy(serv);
    }
}

/// `delete serv`'s first step: [`destroy`] a server still running in its master,
/// which runs its shutdown callbacks. Nothing the second time.
pub fn destroy_running(serv: view::Server<'_>) {
    let counters = serv.counters();
    let master = std::process::id().cast_signed()
        == counters
            .master_pid
            .load(core::sync::atomic::Ordering::Relaxed);
    if master
        && !counters
            .shutdown
            .load(core::sync::atomic::Ordering::Relaxed)
    {
        destroy(serv);
    }
}

/// `Server::start_master_thread(reactor)`, on the master's reactor: whether its loop
/// ran and ended cleanly.
#[must_use]
pub(crate) fn start_master_thread(
    serv: view::Server<'_>,
    reactor: crate::reactor_handle::Reactor,
) -> bool {
    crate::startup::start_master_thread(serv, reactor)
}

/// `Server::init_pipe_sockets(mb)`, once the server has started, and `mb`'s own
/// record of the pipe `command` too.
pub(crate) fn init_pipe_sockets(
    serv: view::Server<'_>,
    mb: crate::objects::Bus<'_>,
    command: Option<c_int>,
) {
    if !serv.is_started() {
        // upstream's `assert(is_started())`.
        swoole_rs_corebase::fatal("pipe sockets set up before the server started");
    }
    let config = serv.config();
    let workers = config.worker_num.get();
    // Task workers have pipes only when they talk over unix sockets.
    let task_pipes = config.task_ipc() == Some(crate::TaskIpcMode::UnixSock);
    let total = if task_pipes {
        workers + config.task_worker_num.get()
    } else {
        workers
    };
    let ends = (0..total).flat_map(|id| {
        let id = u16::try_from(id).unwrap_or(u16::MAX);
        [true, false].map(|master| serv.worker_pipe(id, master).map(|end| end.fd()))
    });
    mb.init_pipe_sockets(ends.flatten().chain(command));
}

/// `Server::connection_incoming(reactor, conn)`, over the port `conn` arrived on:
/// `reactor`, this thread's, takes one of `serv`'s live connections.
pub(crate) fn connection_incoming(
    serv: view::Server<'_>,
    reactor: crate::reactor_handle::Reactor,
    conn: crate::Connection<'_>,
) -> bool {
    serv.port_by_server_fd(conn.server_fd())
        .is_some_and(|port| crate::connection::incoming(serv, reactor, port, conn))
}

/// `Server::accept_connection(reactor, event)`: the master reactor's read handler
/// for listening sockets, over the server the reactor carries.
///
/// Registered only on a server's reactor (its `ptr` is the live `Server`) for its
/// listening sockets.
pub(crate) fn accept_connection(
    reactor: swoole_rs_corebase::reactor::Running<'_>,
    event: &mut swoole_rs_corebase::reactor::Event,
) -> bool {
    let reactor = crate::reactor_handle::Reactor::running(reactor);
    let Some(serv) = reactor.server() else {
        return false;
    };
    crate::connection::accept(serv, reactor, event);
    true
}

/// `Server::get_startup_error_message()`.
#[must_use]
pub fn get_startup_error_message() -> CString {
    let message = swoole_rs_error::last_error_message();
    crate::state::startup_error(message, log::last_error())
}

pub use crate::connection::{add as add_connection, set_max_connection};

pub use crate::dispatch::{feedback, sendwait};

/// `Server::store_pipe_fd(worker->pipe_object)`, when `worker` has a pipe: both ends
/// map to the pipe, and the highest fd grows to cover them.
pub(crate) fn store_pipe_fd(
    serv: view::Server<'_>,
    worker: swoole_rs_corebase::process::worker_record::Worker<'_>,
) {
    let pipe = worker.pipe_object();
    if pipe.is_null() {
        return;
    }
    let bounds = serv.fd_bounds();
    for master in [true, false] {
        let fd = view::worker_pipe(worker, master).map_or(-1, |end| end.fd());
        if let Some(conn) = serv.state().tables_ref().connection_at(fd) {
            conn.set_pipe(pipe);
        }
        if fd > bounds.max_fd() {
            bounds
                .max_fd
                .store(fd, core::sync::atomic::Ordering::Relaxed);
        }
    }
}

pub use crate::dispatch::schedule_worker;

/// `Server::get_idle_worker_num()`.
#[must_use]
pub fn get_idle_worker_num(serv: view::Server<'_>) -> u32 {
    crate::dispatch::idle_workers(serv, false)
}

/// `Server::get_idle_task_worker_num()`.
#[must_use]
pub fn get_idle_task_worker_num(serv: view::Server<'_>) -> u32 {
    crate::dispatch::idle_workers(serv, true)
}

/// `Server::get_tasking_num()`.
#[must_use]
pub fn get_tasking_num(serv: view::Server<'_>) -> u32 {
    crate::dispatch::tasking(serv)
}

pub use crate::dispatch::{add_port, add_systemd_socket};

pub use crate::send::{send, send_event_to_connection, send_parts, send_to_connection};

/// `Server::set_document_root(path)`, before the server starts.
#[expect(
    clippy::must_use_candidate,
    reason = "`swoole_server_set` ignores the result, as upstream's does"
)]
pub fn set_document_root(serv: view::Server<'_>, path: &[u8]) -> bool {
    serv.state().set_document_root(path)
}

/// Arms the master timer on this thread, the master's: each second it runs
/// `Server::timer_callback` over the server its reactor holds. The timer, or none.
pub(crate) fn master_timer() -> Option<swoole_rs_corebase::timer::Held> {
    use crate::reactor_handle::Reactor;
    swoole_rs_corebase::timer::add_fn(1000, true, || {
        if let Some(serv) = Reactor::current().and_then(Reactor::server) {
            crate::control::master_timer(serv);
        }
    })
}

/// `Server::has_kernel_nobufs_error(session_id)`: whether a send to the session's
/// socket, or the sending worker's pipe when forwarded, hit `ENOBUFS` since the
/// last call (which clears it). Only the sending thread's socket records may be
/// read: another worker can close the destination while a send is in flight.
#[must_use]
pub fn has_kernel_nobufs_error(serv: view::Server<'_>, session_id: c_long) -> bool {
    let state = serv.state();
    let Some(session) = state.session(session_id) else {
        return false;
    };
    let fd = session.fd();
    if fd == 0 || session.id() != session_id {
        return false;
    }
    let owner = session.reactor_bits() & 0xff;
    let config = state.config_ref();
    if config.mode_ != Mode::Process {
        if owner == swoole_rs_corebase::process::methods::swoole_get_worker_id() {
            return state
                .connection(c_long::from(fd), Lookup::ByFd)
                .filter(|conn| conn.is_active() && conn.session_id() == session_id)
                .and_then(crate::Connection::socket)
                .is_some_and(|socket| socket.take_kernel_nobufs());
        }
        return crate::objects::in_worker_bus(
            state,
            config,
            serv.worker_pipe(u16::try_from(owner).unwrap_or(u16::MAX), true),
            |pipe| pipe.take_kernel_nobufs(),
        )
        .unwrap_or(false);
    }
    // Process workers send through their own reactor pipe, never the client's socket.
    let pipes = i64::from(state.tables_ref().reactor_pipe_num.get());
    let Some(index) = session_id.checked_rem(pipes) else {
        return false;
    };
    let id = i64::from(owner) + index * i64::from(config.reactor_num.get());
    let id = u16::try_from(id).unwrap_or(u16::MAX);
    serv.worker_pipe(id, false)
        .is_some_and(|pipe| pipe.take_kernel_nobufs())
}

pub use crate::dispatch::{sendfile, sendfile_with_cleanup};

/// `serv->reactor_thread_barrier.wait()`.
pub(crate) fn reactor_barrier(serv: view::Server<'_>) {
    swoole_rs_corebase::locks::barrier_wait(crate::server_object::barrier(serv, false));
}

/// `Server::get_package_max_length(conn)`, over the fd of one of `serv`'s connections.
#[must_use]
pub fn package_max_length(serv: view::Server<'_>, fd: c_int) -> u32 {
    // The connection's live port, as in C++, which doesn't check it either.
    serv.port_of_fd(fd)
        .map_or(0, |port| port.protocol.get().package_max_length)
}

/// `Server::close(session_id, reset)`: the factory ends the session, actively.
#[expect(
    clippy::must_use_candidate,
    reason = "callers ignore the result where upstream's do"
)]
pub fn close(serv: view::Server<'_>, session_id: c_long, reset: bool) -> bool {
    let flags = CLOSE_ACTIVELY | if reset { CLOSE_RESET } else { 0 };
    hybrid().factory_end(serv, session_id, flags)
}

/// `Server::notify(conn, event)`: the factory hears `event` for `conn`.
#[expect(
    clippy::must_use_candidate,
    reason = "callers ignore the result where upstream's do"
)]
pub fn notify(serv: view::Server<'_>, conn: crate::Connection<'_>, event: ServerEvent) -> bool {
    let mut head = DataHead {
        fd: conn.fd().into(),
        reactor_id: conn.reactor_id().into(),
        kind: event.code(),
        server_fd: conn.server_fd().c_cast::<u16>(),
        ..DataHead::default()
    };
    hybrid().factory_notify(serv, &mut head)
}

/// `Server::send_pipe_message(worker_id, msg)`: `msg` to that worker, through the master.
pub fn send_pipe_message(
    serv: view::Server<'_>,
    worker_id: u32,
    msg: &mut swoole_rs_corebase::process::task_file::TaskBuffer,
) -> bool {
    msg.set_event(ServerEvent::PipeMessage, msg.head().fd);
    hybrid().pipe_to_worker(serv, worker_id, msg)
}

/// `Server::add_command(name, accepted_process_types, handler)`: whether the
/// command joined. The server keeps the handler for its life.
pub fn swr_v1_server_add_command(
    serv: view::Server<'_>,
    name: &[u8],
    accepted_types: c_int,
    handler: crate::CommandHandler,
) -> bool {
    let add = crate::commands::AddCommand {
        name,
        accepted_types: accepted_types.into(),
        handler,
    };
    crate::commands::add_command(serv, &add)
}

/// `Server::command(process_id, process_type, name, message, callback)`: whether
/// the request went. Its reply reaches `callback` once, perhaps before this returns.
pub fn swr_v1_server_command(
    serv: view::Server<'_>,
    process_id: u32,
    process_type: c_int,
    name: &[u8],
    message: &[u8],
    callback: crate::CommandCallback,
) -> bool {
    let send = crate::commands::SendCommand {
        serv,
        process_id,
        process_type: process_type.into(),
        name,
        message,
        callback,
    };
    crate::commands::command(&send)
}

/// Forget `callback`, given to [`swr_v1_server_command`], whose caller stopped
/// waiting for the reply.
pub fn swr_v1_server_command_forget(serv: view::Server<'_>, callback: &crate::CommandCallback) {
    crate::commands::forget(serv.state(), callback);
}

/// `Server::call_command_callback(request_id, message)`: the reply to `request_id`
/// reaches its callback, or the server logs an invalid command result.
pub fn swr_v1_server_command_result(serv: view::Server<'_>, request_id: i64, message: &[u8]) {
    crate::commands::command_result(serv.state(), request_id, message);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::ConnectionRecord;
    use core::ffi::c_void;

    /// A server whose state and config are null: the methods under test read neither.
    static FAKE: [usize; 2] = [0; 2];

    fn fake_serv() -> *mut c_void {
        (&raw const FAKE).cast_mut().cast()
    }

    fn server() -> view::Server<'static> {
        unsafe { view::Server::from_raw(fake_serv()) }
    }

    #[test]
    fn close_notify_and_pipe_messages() {
        use crate::hybrid::tests::{Call, calls};
        calls();
        let serv = server();
        assert!(close(serv, 21, true), "close result");
        close(serv, 21, false);
        let active = CLOSE_ACTIVELY;
        assert_eq!(
            calls(),
            [Call::End(21, active | CLOSE_RESET), Call::End(21, active)],
            "close ends the session actively, reset or not"
        );

        let mut conn = ConnectionRecord::default();
        conn.fd.set(22);
        conn.reactor_id.set(3);
        conn.server_fd.set(0x1_0005);
        assert!(
            notify(serv, (&mut conn).into(), ServerEvent::Close),
            "notify result"
        );
        assert_eq!(
            calls(),
            [Call::Notify(22, 3, 4, 5)],
            "notify head keeps the low bits"
        );

        let mut message = swoole_rs_corebase::process::task_file::TaskBuffer::default();
        assert!(message.pack(b"abc"), "packs inline");
        assert!(send_pipe_message(serv, 2, &mut message), "pipe result");
        assert_eq!(
            calls(),
            [Call::Pipe(2, ServerEvent::PipeMessage.code(), 43)],
            "the packed message goes to the worker as a pipe message, with its size"
        );
    }

    #[test]
    fn kernel_nobufs_takes_the_sockets_flag_or_in_process_mode_the_reactor_pipes() {
        use crate::records::tests::naming;
        use crate::records::{ConnectionRecord, SessionRecord};
        use core::sync::atomic::Ordering::Relaxed;
        use swoole_rs_corebase::process::methods::{swoole_get_worker_id, swoole_set_worker_id};
        use swoole_rs_corebase::process::worker_record::WorkerRecord;
        use swoole_rs_corebase::reactor::SocketRecord;
        fn session(serv: view::Server<'_>) -> swoole_rs_corebase::reactor::Socket<'_> {
            let conn = serv.state().connection(3, Lookup::ByFd).unwrap();
            *conn.socket().unwrap()
        }

        let (mut sock, mut pipe) = (SocketRecord::with_fd(-1, 0), SocketRecord::new());
        sock.kernel_nobufs = true;
        pipe.kernel_nobufs = true;
        let mut connections: [ConnectionRecord; 4] = Default::default();
        let owned = swoole_rs_corebase::reactor::OwnedSocket::new(Box::new(sock));
        crate::Connection::from(&connections[3]).hold_socket(owned);
        connections[3].reactor_id.set(1);
        connections[3].session_id.set(7);
        connections[3].active.store(true, Relaxed);
        let mut sessions: Vec<_> = (0..8)
            .map(|id| SessionRecord {
                id: i64::from(id).into(),
                fd: if id == 7 { 3 } else { 0 }.into(),
                reactor_bits: 1.into(),
            })
            .collect();
        let _guard_worker = core::mem::DropGuard::new(swoole_get_worker_id(), swoole_set_worker_id);
        swoole_set_worker_id(1);
        let mut workers: [WorkerRecord; 4] = std::array::from_fn(|_| WorkerRecord::empty());
        // Session 7 names fd 3 on reactor 1 of 2: pipe 1 + (7 % 2) * 2.
        // SAFETY: a live record, and a pipe socket that outlives every send below.
        unsafe {
            swoole_rs_corebase::process::worker_record::Worker::from(&workers[3]).set_pipes(
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                (&raw mut pipe).cast(),
            );
        }
        let mut server = crate::TestServer::new();
        let config = server.config_mut();
        // The whole `serv->gs`, as `ServerObject` maps it: the worker lookup reads its
        // zeroed event pool, past the counters.
        config.gs = crate::table::Table::calloc(1);
        config.worker_num.set(4);
        config.reactor_num.set(2);
        config.mode_ = Mode::Base;
        let tables = server.tables_mut();
        tables.workers = naming(&mut workers);
        *tables.connection_list_mut() = naming(&mut connections);
        *tables.session_list_mut() = naming(&mut sessions);
        tables.reactor_pipe_num.set(2);
        // SAFETY: the table just named holds 4 records.
        unsafe { tables.set_max_connection_unchecked(4) };

        let serv = server.serv();
        assert!(!has_kernel_nobufs_error(serv, 2), "no socket");
        assert!(!has_kernel_nobufs_error(serv, 4), "past the table");
        assert!(
            !has_kernel_nobufs_error(serv, 3),
            "a descriptor is not a session ID"
        );
        assert!(has_kernel_nobufs_error(serv, 7), "the socket's flag");
        assert!(!has_kernel_nobufs_error(serv, 7), "taken");
        assert!(pipe.kernel_nobufs, "base mode leaves the pipe");

        session(serv).edit(|s| s.kernel_nobufs = true);
        server.config_mut().mode_ = Mode::Process;
        let serv = server.serv();
        assert!(has_kernel_nobufs_error(serv, 7), "the reactor pipe's flag");
        assert!(!has_kernel_nobufs_error(serv, 7), "taken");
        assert!(
            session(serv).read(|s| s.kernel_nobufs),
            "process mode leaves the socket"
        );
        let conn = serv.state().connection(3, Lookup::ByFd).unwrap();
        conn.free_socket(|| {});
        pipe.kernel_nobufs = true;
        assert!(
            has_kernel_nobufs_error(serv, 7),
            "process mode never needs the client socket"
        );

        server.config_mut().gs.free();
    }

    #[test]
    fn forwarded_kernel_nobufs_uses_the_threads_own_pipe() {
        use crate::objects::{ThreadBus, set_thread_bus};
        use crate::records::tests::naming;
        use std::os::fd::IntoRawFd;
        use std::rc::Rc;
        use swoole_rs_corebase::process::methods::{swoole_get_worker_id, swoole_set_worker_id};
        use swoole_rs_corebase::process::worker_record::{Worker, WorkerRecord};
        use swoole_rs_corebase::reactor::SocketRecord;

        let (mut live, _clients) = crate::conn_io::tests::accepted();
        live.config_mut().mode_ = Mode::Thread;
        live.config_mut().worker_num.set(1);
        let (pipe, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let fd = pipe.into_raw_fd();
        let mut master = SocketRecord::with_fd(fd, 0);
        master.kernel_nobufs = true;
        let mut workers = [WorkerRecord::empty()];
        unsafe {
            Worker::from(&workers[0]).set_pipes(
                core::ptr::null_mut(),
                (&raw mut master).cast(),
                core::ptr::null_mut(),
            );
        }
        live.tables_mut().workers = naming(&mut workers);
        let bus = Rc::new(crate::reactor_ops::PoolBus::std(
            swoole_rs_bus::MessageBus::create(1024),
        ));
        bus.parts().0.init_pipe_sockets([fd]);
        bus.parts()
            .0
            .pipe(fd)
            .unwrap()
            .edit(|s| s.kernel_nobufs = true);
        set_thread_bus(Some(ThreadBus::Own(bus)));
        let _guard_bus = core::mem::DropGuard::new((), |()| set_thread_bus(None));
        let _guard_worker = core::mem::DropGuard::new(swoole_get_worker_id(), swoole_set_worker_id);
        swoole_set_worker_id(1);
        let conn = crate::conn_io::tests::session(&live, 1);
        conn.socket().unwrap().edit(|socket| {
            socket.kernel_nobufs = true;
            assert!(has_kernel_nobufs_error(live.server(), 1));
            assert!(!has_kernel_nobufs_error(live.server(), 1));
            assert!(socket.kernel_nobufs, "the destination socket is untouched");
        });
        assert!(master.kernel_nobufs, "the shared pipe record is untouched");
        live.tables_mut().workers = crate::table::Table::empty();
    }

    #[test]
    fn pipe_fds_map_to_the_pipe_and_raise_the_highest_fd() {
        use core::sync::atomic::Ordering::Relaxed;
        use swoole_rs_corebase::process::worker_record::{Worker, WorkerRecord};
        use swoole_rs_corebase::reactor::SocketRecord;
        let live = crate::fixture::LiveServer::new();
        live.server().fd_bounds().max_fd.store(7, Relaxed);
        let (mut master, mut end) = (SocketRecord::new(), SocketRecord::new());
        let record = WorkerRecord::empty();
        master.fd = 5;
        end.fd = 9;
        let worker = Worker::from(&record);
        store_pipe_fd(live.server(), worker);
        assert_eq!(live.server().fd_bounds().max_fd(), 7, "no pipe, no change");

        // A pipe is a heap object, at least 2-aligned.
        let mut pipe = 0_u64;
        let pipe: *mut c_void = (&raw mut pipe).cast();
        // SAFETY: two sockets that outlive the record's use below.
        unsafe { worker.set_pipes(pipe, (&raw mut master).cast(), (&raw mut end).cast()) };
        store_pipe_fd(live.server(), worker);
        let tables = live.state().tables_ref();
        for fd in [5, 9] {
            assert_eq!(
                tables.connection_at(fd).and_then(crate::Connection::pipe),
                Some(pipe)
            );
        }
        assert_eq!(live.server().fd_bounds().max_fd(), 9, "the highest end");
    }
}
