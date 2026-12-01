//! Final v6.3.0 `ConnectionHandoff` cases, using real accepted sockets and pipe queues.
use super::*;
use crate::fixture::LiveServer;
use crate::hybrid::tests::{Call, calls};
use std::cell::Cell;
use swoole_rs_corebase::DataHead;
use swoole_rs_corebase::reactor::event_api;

thread_local! {
    static CONNECTS: Cell<usize> = const { Cell::new(0) };
    static OWNER_REACTOR: Cell<*mut core::ffi::c_void> = const { Cell::new(core::ptr::null_mut()) };
    static CLOSES: Cell<usize> = const { Cell::new(0) };
}

// The original fcntl(EBADF) assertions require a process without unrelated tests
// concurrently accepting a replacement descriptor with the same number.
fn isolated() -> bool {
    let thread = std::thread::current();
    let name = thread.name().unwrap();
    if std::env::var("SWR_HANDOFF_TEST").as_deref() == Ok(name) {
        return false;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("SWR_HANDOFF_TEST", name)
        .status()
        .unwrap();
    assert!(status.success(), "isolated {name}");
    true
}

fn initialize<'a>(
    serv: view::Server<'a>,
    reactor: Reactor,
    port: view::Port<'a>,
    socket: OwnedSocket,
) -> bool {
    super::initialize(serv, reactor, port, socket, |port, conn| {
        incoming(serv, reactor, port, conn)
    })
}

fn adopt(serv: view::Server<'_>, reactor: Reactor, fd: c_int) {
    super::adopt(serv, reactor, fd, |port, conn| {
        incoming(serv, reactor, port, conn)
    });
}

fn fixture() -> LiveServer {
    let mut live = LiveServer::new();
    live.tables_mut().message_bus = Some(Box::new(crate::reactor_ops::PoolBus::std(
        swoole_rs_bus::MessageBus::create(8192),
    )));
    live.server().config().worker_num.set(1);
    let tables = live.state().tables_ref();
    tables.workers.fill(crate::table::Table::calloc(1));
    tables.reactor_pipe_num.set(1);
    let worker = live.server().worker_record(0).unwrap();
    assert!(live.state().push_worker_pipe(worker));
    let fd = live.server().worker_pipe(0, false).unwrap().fd();
    live.state().message_bus().init_pipe_sockets([fd]);
    live.state()
        .callbacks
        .set(crate::callbacks::Callback::Close(|_, _| {
            panic!("no close callback for an unpublished socket")
        }));
    live
}

fn socket(live: &LiveServer) -> OwnedSocket {
    OwnedSocket::new(live.port_socket().edit(SocketFields::accepted).unwrap())
}

fn send(live: &LiveServer, socket: OwnedSocket) -> bool {
    let (kind, id) = (
        swoole_rs_corebase::thread_kind(),
        swoole_rs_corebase::thread_id(),
    );
    swoole_rs_corebase::set_thread(crate::THREAD_MASTER, 0);
    let sent = handoff(live.server(), live.state().ports.get(0).unwrap(), socket);
    swoole_rs_corebase::set_thread(kind, id);
    sent
}

fn receive(live: &LiveServer) -> c_int {
    let pipe = live.server().worker_pipe(0, true).unwrap();
    let mut bytes = [0; size_of::<DataHead>()];
    assert_eq!(
        swoole_rs_corebase::sys::recv(pipe.fd(), &mut bytes, libc::MSG_DONTWAIT),
        Some(bytes.len())
    );
    let head = DataHead::from_bytes(&bytes);
    assert_eq!(head.event(), Some(ServerEvent::Incoming));
    c_int::try_from(head.fd).unwrap()
}

fn end_pass() {
    event_api::swoole_event_set_once(true);
    event_api::swoole_event_set_timeout_msec(0);
    assert!(event_api::swoole_event_run());
}

fn aborted(live: &LiveServer, fd: c_int) {
    end_pass();
    assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);
    assert_eq!(errno(), libc::EBADF);
    assert_eq!(live.counters().accept_count.load(Relaxed), 0);
    assert_eq!(live.counters().abort_count.load(Relaxed), 1);
    assert_eq!(live.port_counters().abort_count.load(Relaxed), 1);
    assert_eq!(live.counters().close_count.load(Relaxed), 0);
    assert_eq!(live.port_counters().close_count.load(Relaxed), 0);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn accept_handoff_is_unpublished_until_the_owner_adopts_it() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let socket = socket(&live);
    let fd = socket.socket().fd();
    CONNECTS.set(0);
    OWNER_REACTOR.set(live.reactor().handle().as_ptr());
    live.state()
        .callbacks
        .set(crate::callbacks::Callback::Connect(|serv, info| {
            CONNECTS.set(CONNECTS.get() + 1);
            assert_eq!(
                swoole_rs_corebase::reactor::thread_reactor(),
                OWNER_REACTOR.get()
            );
            assert!(serv.state().connection(info.fd, Lookup::Verified).is_some());
        }));
    calls();
    assert!(send(&live, socket));
    let conn = live.state().tables_ref().connection_at(fd).unwrap();
    assert!(!conn.is_active());
    assert_eq!(live.counters().accept_count.load(Relaxed), 0);
    assert_eq!(CONNECTS.get(), 0);
    assert_eq!(receive(&live), fd);
    adopt(live.server(), live.reactor(), fd);
    assert!(conn.is_active());
    assert_eq!(
        c_int::from(conn.reactor_id()),
        fd % c_int::from(live.server().config().reactor_num.get())
    );
    assert_eq!(live.counters().accept_count.load(Relaxed), 1);
    assert_eq!(calls().iter().filter(|call| matches!(call, Call::Notify(_, _, kind, _) if *kind == ServerEvent::Connect.code())).count(), 1);
    let event = DataHead {
        kind: ServerEvent::Connect.code(),
        fd: conn.session_id(),
        ..DataHead::default()
    };
    let previous = swoole_rs_corebase::process::worker_globals::current_worker();
    unsafe {
        swoole_rs_corebase::process::worker_globals::set_current_worker(
            live.server().worker_record(0).unwrap().raw(),
        );
    }
    for _ in 0..2 {
        crate::event_worker::native::accept_event(
            live.server(),
            &event,
            crate::event_worker::native::Payload::Passed(&[]),
        );
    }
    unsafe {
        swoole_rs_corebase::process::worker_globals::set_current_worker(previous);
    }
    assert_eq!(CONNECTS.get(), 1);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn failed_accept_send_releases_the_unpublished_socket() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let socket = socket(&live);
    let fd = socket.socket().fd();
    let worker = live.server().worker_record(0).unwrap();
    let pair = unsafe {
        &mut *worker
            .pipe_object()
            .cast::<swoole_rs_corebase::tls::socket_pair::SocketPair>()
    };
    assert!(swoole_rs_corebase::tls::socket_pair::close(pair, 1));
    end_pass();
    assert!(!send(&live, socket));
    aborted(&live, fd);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn kernel_queued_handoff_survives_the_sender_scope() {
    if isolated() {
        return;
    }
    let mut live = fixture();
    let _client = live.connect();
    assert!(send(&live, socket(&live)));
    drop(live.tables_mut().message_bus.take());
    end_pass();
    let fd = receive(&live);
    assert_ne!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);
    adopt(live.server(), live.reactor(), fd);
    assert!(
        live.state()
            .tables_ref()
            .connection_at(fd)
            .unwrap()
            .is_active()
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn discarded_unsent_handoff_closes_without_a_close_callback() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let socket = socket(&live);
    let fd = socket.socket().fd();
    let pipe = live.server().worker_pipe(0, false).unwrap();
    let filler = DataHead::default().to_bytes();
    let mut sent = 0;
    while swoole_rs_corebase::sys::send(pipe.fd(), &filler, libc::MSG_DONTWAIT).is_some() {
        sent += 1;
        assert!(sent < 100_000);
    }
    assert_eq!(errno(), libc::EAGAIN);
    assert!(send(&live, socket));
    let bus = live.state().message_bus();
    let wrapper = bus.pipe_socket(*pipe).unwrap();
    assert!(!wrapper.read(SocketFields::output_drained));
    wrapper.with_output_queue(|queue| crate::reactor_io::discard_queue(live.server(), queue));
    aborted(&live, fd);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn unread_kernel_handoff_is_reclaimed_during_shutdown() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let socket = socket(&live);
    let fd = socket.socket().fd();
    assert!(send(&live, socket));
    crate::reactor_io::discard_shutdown_files(live.server());
    aborted(&live, fd);
}

fn dispatch_fixture(live: &LiveServer) {
    use core::sync::atomic::AtomicU64;
    static IDS: AtomicU64 = AtomicU64::new(0);
    let tables = live.state().tables_ref();
    let receiver = live.state().message_bus();
    assert!(receiver.alloc_buffer(8192));
    tables.install_reactor_threads(crate::reactor_ops::ThreadRecord::new_array(1, receiver));
    let bus = tables.reactor_thread(0).unwrap().message_bus();
    assert!(bus.alloc_buffer(8192));
    bus.rust().count_ids(&IDS);
    bus.rust().set_always_chunked();
    bus.init_pipe_sockets([live.server().worker_pipe(0, true).unwrap().fd()]);
    crate::hybrid::tests::REAL_PROCESS_SEND.set(true);
    swoole_rs_corebase::set_thread(crate::THREAD_REACTOR, 0);
}

fn accepted(live: &LiveServer) -> Connection<'_> {
    assert!(initialize(
        live.server(),
        live.reactor(),
        live.state().ports.get(0).unwrap(),
        socket(live)
    ));
    live.state().connection(1, Lookup::Verified).unwrap()
}

fn dispatch_data(live: &LiveServer, conn: Connection<'_>) -> bool {
    crate::reactor_entry::dispatch_data(
        live.server(),
        conn,
        crate::base_factory::SendData::new(DataHead::default(), b"data"),
        None,
    )
}

fn counted(live: &LiveServer, queued: u32, dispatched: u64) {
    let conn = live.state().connection(1, Lookup::Verified).unwrap();
    assert_eq!(conn.recv_queued_bytes().load(Relaxed), queued);
    assert_eq!(
        live.state()
            .tables_ref()
            .reactor_thread(0)
            .unwrap()
            .dispatch_count
            .get(),
        dispatched
    );
    assert_eq!(live.counters().dispatch_count.load(Relaxed), dispatched);
    assert_eq!(
        live.port_counters().dispatch_count.load(Relaxed),
        dispatched
    );
}

fn deliver(live: &LiveServer, event: &DataHead) {
    let previous = swoole_rs_corebase::process::worker_globals::current_worker();
    unsafe {
        swoole_rs_corebase::process::worker_globals::set_current_worker(
            live.server().worker_record(0).unwrap().raw(),
        );
    }
    crate::event_worker::native::accept_event(
        live.server(),
        event,
        crate::event_worker::native::Payload::Bus,
    );
    unsafe {
        swoole_rs_corebase::process::worker_globals::set_current_worker(previous);
    }
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn process_factory_accounts_once_and_worker_consumes_once() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let conn = accepted(&live);
    dispatch_fixture(&live);
    CONNECTS.set(0);
    live.state()
        .callbacks
        .set(crate::callbacks::Callback::Receive(|serv, data| {
            CONNECTS.set(CONNECTS.get() + 1);
            assert_eq!(data.payload(), b"data");
            assert_eq!(
                serv.state()
                    .connection(data.info().fd, Lookup::Verified)
                    .unwrap()
                    .recv_queued_bytes()
                    .load(Relaxed),
                0
            );
            Ok(())
        }));
    assert!(dispatch_data(&live, conn));
    counted(&live, 4, 1);
    let bus = live.state().message_bus();
    assert!(bus.read_dgram(*live.server().worker_pipe(0, false).unwrap()) > Some(0));
    deliver(&live, &bus.head());
    bus.rust().pop();
    assert_eq!(CONNECTS.get(), 1);
    assert_eq!(conn.recv_queued_bytes().load(Relaxed), 0);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn process_factory_discard_keeps_the_session_and_does_not_count_a_dispatch() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let conn = accepted(&live);
    dispatch_fixture(&live);
    let callbacks = &live.state().callbacks;
    callbacks.set(crate::callbacks::Callback::DispatchFunc(|_, _, _| Err(-1)));
    assert!(dispatch_data(&live, conn));
    assert_eq!(
        live.state()
            .connection(conn.session_id(), Lookup::Verified)
            .unwrap()
            .as_ptr(),
        conn.as_ptr()
    );
    assert!(!conn.close_queued() && conn.closed().load(Relaxed) == 0);
    counted(&live, 0, 0);
    assert_eq!(live.server().worker_record(0).unwrap().dispatch_count(), 0);
    callbacks.set(crate::callbacks::Callback::DispatchFunc(|_, _, _| Ok(0)));
    assert!(dispatch_data(&live, conn));
    counted(&live, 4, 1);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn process_factory_rolls_back_accounting_when_pipe_write_fails() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let conn = accepted(&live);
    dispatch_fixture(&live);
    conn.recv_queued_bytes().store(17, Relaxed);
    let worker = live.server().worker_record(0).unwrap();
    let pair = unsafe {
        &mut *worker
            .pipe_object()
            .cast::<swoole_rs_corebase::tls::socket_pair::SocketPair>()
    };
    assert!(swoole_rs_corebase::tls::socket_pair::close(pair, 2));
    end_pass();
    assert!(!dispatch_data(&live, conn));
    counted(&live, 17, 0);
    assert_eq!(worker.dispatch_count(), 1, "the worker counts the attempt");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn process_factory_does_not_count_connect_certificate_payloads() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let conn = accepted(&live);
    dispatch_fixture(&live);
    conn.recv_queued_bytes().store(17, Relaxed);
    let mut event = crate::base_factory::SendData::new(
        DataHead {
            fd: conn.fd().into(),
            kind: ServerEvent::Connect.code(),
            ..DataHead::default()
        },
        b"cert",
    );
    assert!(crate::process_factory::dispatch(live.server(), &mut event));
    counted(&live, 17, 0);
    let bus = live.state().message_bus();
    assert!(bus.read_dgram(*live.server().worker_pipe(0, false).unwrap()) > Some(0));
    assert_eq!(bus.head().event(), Some(ServerEvent::Connect));
    bus.rust().pop();
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn connect_callback_is_claimed_once_and_late_events_are_discarded() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let conn = accepted(&live);
    CONNECTS.set(0);
    CLOSES.set(0);
    live.state()
        .callbacks
        .set(crate::callbacks::Callback::Close(|_, _| {
            CLOSES.set(CLOSES.get() + 1);
        }));
    live.state()
        .callbacks
        .set(crate::callbacks::Callback::Connect(|_, _| {
            CONNECTS.set(CONNECTS.get() + 1);
        }));
    let mut event = DataHead {
        kind: ServerEvent::Connect.code(),
        fd: conn.session_id(),
        ..DataHead::default()
    };
    deliver(&live, &event);
    deliver(&live, &event);
    assert_eq!(CONNECTS.get(), 1);
    swoole_rs_corebase::process::methods::set_worker_type(
        swoole_rs_corebase::process::worker_record::WorkerType::Event,
    );
    swoole_rs_corebase::process::methods::swoole_set_worker_id(0);
    assert!(crate::process_factory::end(
        live.server(),
        event.fd,
        crate::factory::CLOSE_ACTIVELY
    ));
    // The owner retires the old session before accepting a successor into its slot.
    assert!(crate::conn_io::close_connection(
        live.server(),
        live.reactor(),
        conn.socket()
    ));
    end_pass();
    deliver(&live, &event);
    assert_eq!(CONNECTS.get(), 1);
    assert_eq!(CLOSES.get(), 1);
    let _next_client = live.connect();
    assert!(initialize(
        live.server(),
        live.reactor(),
        live.state().ports.get(0).unwrap(),
        socket(&live)
    ));
    let replacement = live.state().connection(2, Lookup::Verified).unwrap();
    assert_ne!(replacement.session_id(), event.fd);
    deliver(&live, &event);
    assert!(!replacement.connect_callback_claimed());
    event.fd = replacement.session_id();
    deliver(&live, &event);
    deliver(&live, &event);
    assert_eq!(CONNECTS.get(), 2);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn owner_rejects_pending_accepts_after_shutdown_begins() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let socket = socket(&live);
    let fd = socket.socket().fd();
    assert!(send(&live, socket));
    assert_eq!(receive(&live), fd);
    live.reactor().handle().set_wait_exit(true);
    adopt(live.server(), live.reactor(), fd);
    aborted(&live, fd);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn owner_tls_setup_failure_aborts_without_publishing() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let socket = socket(&live);
    let fd = socket.socket().fd();
    // No TLS context: setup must fail on adoption, after the notification was sent.
    let port = live.state().ports.get(0).unwrap();
    unsafe {
        (*port.raw().cast::<crate::port_config::PortConfig>()).ssl = true;
    }
    assert!(send(&live, socket));
    assert_eq!(receive(&live), fd);
    adopt(live.server(), live.reactor(), fd);
    aborted(&live, fd);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn owner_notification_failure_closes_a_published_accept() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let socket = socket(&live);
    let fd = socket.socket().fd();
    live.state()
        .callbacks
        .set(crate::callbacks::Callback::Connect(|_, _| {
            panic!("failed notification")
        }));
    assert!(send(&live, socket));
    assert_eq!(receive(&live), fd);
    crate::hybrid::tests::FAIL_NOTIFY.set(true);
    adopt(live.server(), live.reactor(), fd);
    end_pass();
    assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);
    assert_eq!(errno(), libc::EBADF);
    assert_eq!(live.counters().accept_count.load(Relaxed), 1);
    assert_eq!(live.counters().close_count.load(Relaxed), 1);
    assert_eq!(live.counters().abort_count.load(Relaxed), 0);
    assert_eq!(live.port_counters().close_count.load(Relaxed), 1);
    assert_eq!(live.port_counters().abort_count.load(Relaxed), 0);
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn close_command_retry_cannot_reenable_connect_delivery() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let conn = accepted(&live);
    // This fixture has no close callback, like the original test.
    live.state()
        .callbacks
        .slot(crate::callbacks::CallbackKind::Close)
        .clear();
    live.state()
        .callbacks
        .set(crate::callbacks::Callback::Connect(|_, _| {
            CONNECTS.set(CONNECTS.get() + 1);
        }));
    CONNECTS.set(0);
    swoole_rs_corebase::process::methods::set_worker_type(
        swoole_rs_corebase::process::worker_record::WorkerType::Event,
    );
    swoole_rs_corebase::process::methods::swoole_set_worker_id(0);
    crate::hybrid::tests::FAIL_PROCESS_SEND.set(true);
    assert!(!crate::process_factory::end(
        live.server(),
        conn.session_id(),
        crate::factory::CLOSE_ACTIVELY
    ));
    assert!(!conn.close_worker_claimed());
    assert!(conn.close_requested());
    assert!(
        conn.connect_callback_claimed(),
        "close permanently stopped connect delivery"
    );
    let event = DataHead {
        kind: ServerEvent::Connect.code(),
        fd: conn.session_id(),
        ..DataHead::default()
    };
    deliver(&live, &event);
    assert_eq!(CONNECTS.get(), 0);
    crate::hybrid::tests::FAIL_PROCESS_SEND.set(false);
    assert!(crate::process_factory::end(
        live.server(),
        conn.session_id(),
        crate::factory::CLOSE_ACTIVELY
    ));
}

#[test]
#[cfg_attr(
    miri,
    ignore = "requires Unix datagrams and isolated OS test processes"
)]
fn published_abort_counts_only_as_a_close() {
    if isolated() {
        return;
    }
    let live = fixture();
    let _client = live.connect();
    let conn = accepted(&live);
    let id = conn.session_id();
    abort(live.server(), live.reactor(), conn.socket().unwrap());
    assert!(live.state().connection(id, Lookup::Verified).is_none());
    assert_eq!(live.counters().accept_count.load(Relaxed), 1);
    assert_eq!(live.port_counters().accept_count.load(Relaxed), 1);
    assert_eq!(live.counters().close_count.load(Relaxed), 1);
    assert_eq!(live.port_counters().close_count.load(Relaxed), 1);
    assert_eq!(live.counters().abort_count.load(Relaxed), 0);
    assert_eq!(live.port_counters().abort_count.load(Relaxed), 0);
}
