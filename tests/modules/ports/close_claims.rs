//! Focused `ConnectionState` close claims and worker-event regressions.
use super::*;
use crate::callbacks::{
    CLOSE_CALLBACK_ACTIVELY, CLOSE_CALLBACK_HTTP2, CLOSE_CALLBACK_WEBSOCKET, Callback,
};
use crate::conn_io::tests::{accepted, session};
use crate::factory::{CLOSE_ACTIVELY, CLOSE_RESET};
use crate::hybrid::tests::{FAIL_PROCESS_SEND, calls};
use std::cell::Cell;
use swoole_rs_corebase::process::worker_record::WorkerRecord;

thread_local! {
    static CONNECTS: Cell<usize> = const { Cell::new(0) };
    static CLOSES: Cell<usize> = const { Cell::new(0) };
    static CLEANUPS: Cell<usize> = const { Cell::new(0) };
}

fn on_connect(_: view::Server<'_>, _: &DataHead) {
    CONNECTS.set(CONNECTS.get() + 1);
}
fn on_close(_: view::Server<'_>, _: &DataHead) {
    CLOSES.set(CLOSES.get() + 1);
}
fn cleanup(_: view::Server<'_>, info: &DataHead) {
    assert_eq!(info.fd, 1);
    CLEANUPS.set(CLEANUPS.get() + 1);
}
fn deliver(serv: view::Server<'_>, kind: ServerEvent, payload: &[u8]) {
    let worker = WorkerRecord::empty();
    let info = DataHead {
        fd: 1,
        kind: kind.code(),
        len: u32::try_from(payload.len()).unwrap(),
        ..DataHead::default()
    };
    accept(serv, Worker::from(&worker), &info, Payload::Passed(payload));
}

#[test]
fn failed_close_command_can_retry_without_another_callback() {
    CLOSES.set(0);
    let (live, _clients) = accepted();
    let serv = live.server();
    session(&live, 1).set_close_errno(104);
    serv.state().callbacks.set(Callback::Close(|serv, info| {
        CLOSES.set(CLOSES.get() + 1);
        assert_eq!(serv.client_info(info.fd).unwrap().close_errno, 104);
    }));
    FAIL_PROCESS_SEND.set(true);
    assert!(!crate::base_factory::end(serv, 1, CLOSE_ACTIVELY));
    assert_eq!(
        serv.client_info(1).unwrap().close_errno,
        104,
        "v6.3 retains the close errno until transport retirement"
    );
    let conn = session(&live, 1);
    assert!(conn.close_requested());
    assert!(!conn.close_worker_claimed());
    assert_eq!(CLOSES.get(), 1);
    assert!(crate::base_factory::end(serv, 1, CLOSE_ACTIVELY));
    assert_eq!(CLOSES.get(), 1);
    assert!(conn.close_worker_claimed());
    // This fixture records IPC; the owning reactor consumes the successful command.
    let close = crate::base_factory::SendData::empty(DataHead {
        fd: 1,
        kind: ServerEvent::Close.code(),
        ..DataHead::default()
    });
    assert!(crate::send::send_to_connection(serv, &close));
    assert!(serv.verified(1).is_none());
    drop(calls());
}

#[test]
fn duplicate_connect_and_connect_after_close_never_replay() {
    CONNECTS.set(0);
    let (live, _clients) = accepted();
    let serv = live.server();
    serv.state().callbacks.set(Callback::Connect(on_connect));
    deliver(serv, ServerEvent::Connect, b"first certificate");
    deliver(serv, ServerEvent::Connect, b"replacement certificate");
    assert_eq!(CONNECTS.get(), 1);
    let conn = session(&live, 1);
    assert_eq!(
        conn.with_client_cert(<[u8]>::to_vec),
        Some(b"first certificate".to_vec())
    );
    FAIL_PROCESS_SEND.set(true);
    assert!(!crate::base_factory::end(serv, 1, CLOSE_ACTIVELY));
    deliver(serv, ServerEvent::Connect, b"late certificate");
    assert_eq!(CONNECTS.get(), 1);
    assert_eq!(conn.with_client_cert(<[u8]>::to_vec), None);
    assert!(crate::base_factory::end(serv, 1, CLOSE_ACTIVELY));
    deliver(serv, ServerEvent::Connect, b"later certificate");
    assert_eq!(CONNECTS.get(), 1);
    drop(calls());
}

#[test]
fn late_close_cleans_worker_resources_without_replaying_the_callback() {
    CLOSES.set(0);
    CLEANUPS.set(0);
    let (live, _clients) = accepted();
    let serv = live.server();
    serv.state().callbacks.set(Callback::Close(on_close));
    serv.state()
        .callbacks
        .set(Callback::CleanupConnection(cleanup));
    let conn = session(&live, 1);
    conn.store_client_cert(b"old certificate");
    assert!(crate::conn_io::close_connection(
        serv,
        live.reactor(),
        conn.socket()
    ));
    deliver(serv, ServerEvent::Close, &[]);
    deliver(serv, ServerEvent::Close, &[]);
    assert_eq!(CLEANUPS.get(), 2);
    assert_eq!(CLOSES.get(), 0);
    assert_eq!(conn.with_client_cert(<[u8]>::to_vec), None);
}

#[test]
fn close_callback_receives_protocol_context_captured_with_the_claim() {
    CLOSES.set(0);
    let (live, _clients) = accepted();
    let serv = live.server();
    let conn = session(&live, 1);
    conn.websocket_requested()
        .handshake()
        .unwrap()
        .open()
        .unwrap();
    conn.set_http2_stream(true);
    serv.state().callbacks.set(Callback::Close(|serv, info| {
        CLOSES.set(CLOSES.get() + 1);
        let conn = serv.verified(info.fd).unwrap();
        assert!(crate::conn_io::close_connection(
            serv,
            crate::reactor_handle::Reactor::thread(),
            conn.socket()
        ));
        assert!(serv.verified(info.fd).is_none());
        assert_ne!(info.ext_flags & CLOSE_CALLBACK_WEBSOCKET, 0);
        assert_ne!(info.ext_flags & CLOSE_CALLBACK_HTTP2, 0);
        assert_ne!(info.ext_flags & CLOSE_CALLBACK_ACTIVELY, 0);
    }));
    assert!(crate::base_factory::end(serv, 1, CLOSE_ACTIVELY));
    assert_eq!(CLOSES.get(), 1);
}

#[test]
fn original_and_resent_close_messages_have_one_claim() {
    CLOSES.set(0);
    let (live, _clients) = accepted();
    live.state().callbacks.set(Callback::Close(on_close));
    deliver(live.server(), ServerEvent::Close, &[]);
    deliver(live.server(), ServerEvent::Close, &[]);
    assert_eq!(CLOSES.get(), 1);
    let conn = session(&live, 1);
    assert!(conn.close_worker_claimed());
    assert!(crate::base_factory::end(live.server(), 1, CLOSE_RESET));
    assert_eq!(CLOSES.get(), 1);
    drop(calls());
}

#[test]
fn receive_shutdown_survives_resume_commands() {
    let (live, _clients) = accepted();
    let serv = live.server();
    let conn = session(&live, 1);
    let command = |kind: ServerEvent| {
        crate::base_factory::SendData::empty(DataHead {
            fd: 1,
            kind: kind.code(),
            ..DataHead::default()
        })
    };
    assert!(crate::send::send_to_connection(
        serv,
        &command(ServerEvent::PauseRecv)
    ));
    conn.set_recv_shutdown(true);
    assert!(crate::send::send_to_connection(
        serv,
        &command(ServerEvent::ResumeRecv)
    ));
    assert!(!conn.recv_paused());
    assert!(conn.recv_shutdown());
    assert!(conn.socket().unwrap().read(SocketFields::has_left_reactor));
}

#[test]
fn queued_data_after_close_does_not_overwrite_the_last_error() {
    let (live, _clients) = accepted();
    let conn = session(&live, 1);
    conn.closed().store(1, Relaxed);
    log::set_last_error(1234);
    deliver(live.server(), ServerEvent::RecvData, &[]);
    assert_eq!(log::last_error(), 1234);
}

#[test]
#[cfg_attr(miri, ignore = "descriptor reuse requires an isolated subprocess")]
fn late_forwarded_close_and_connect_cannot_touch_a_reused_descriptor() {
    if std::env::var_os("SWOOLE_CLOSE_REUSE_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "event_worker::native::close_claims::late_forwarded_close_and_connect_cannot_touch_a_reused_descriptor", "--nocapture"])
            .env("SWOOLE_CLOSE_REUSE_CHILD", "1")
            .output().unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    CLOSES.set(0);
    CONNECTS.set(0);
    CLEANUPS.set(0);
    let (live, _clients) = accepted();
    let serv = live.server();
    serv.state().callbacks.set(Callback::Close(on_close));
    serv.state().callbacks.set(Callback::Connect(on_connect));
    serv.state()
        .callbacks
        .set(Callback::CleanupConnection(cleanup));
    let old = session(&live, 1);
    let fd = old.fd();
    let _replacement = live.connect();
    assert!(crate::conn_io::close_connection(
        serv,
        live.reactor(),
        old.socket()
    ));
    swoole_rs_corebase::reactor::event_api::swoole_event_set_once(true);
    swoole_rs_corebase::reactor::reactor_wait(live.reactor().handle()).unwrap();
    swoole_rs_corebase::reactor::event_api::swoole_event_set_once(false);
    crate::connection::accept(serv, live.reactor(), &live.accept_event());
    let current = session(&live, 3);
    assert_eq!(current.fd(), fd);
    current.store_client_cert(b"new certificate");
    let info = DataHead {
        fd: 1,
        kind: ServerEvent::Close.code(),
        ext_flags: u16::try_from(CLOSE_ACTIVELY | CLOSE_RESET).unwrap(),
        ..DataHead::default()
    };
    let worker = WorkerRecord::empty();
    accept(serv, Worker::from(&worker), &info, Payload::Passed(&[]));
    deliver(serv, ServerEvent::Connect, b"old certificate");
    assert!(serv.verified(3).is_some());
    assert!(!current.close_requested());
    assert_eq!(
        current.with_client_cert(<[u8]>::to_vec),
        Some(b"new certificate".to_vec())
    );
    assert_eq!(CLOSES.get(), 0);
    assert_eq!(CONNECTS.get(), 0);
    assert_eq!(CLEANUPS.get(), 1);
    drop(calls());
}
