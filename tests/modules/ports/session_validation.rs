//! Regressions for the 6.3 session-query and listener contracts (#5950).
use crate::conn_io::tests::{accepted, session};
use crate::records::Lookup;
use core::sync::atomic::Ordering::Relaxed;
use swoole_rs_corebase::ServerEvent;

#[test]
fn query_and_feedback_require_ready_current_sessions() {
    let (live, _clients) = accepted();
    let serv = live.server();
    let conn = session(&live, 1);
    assert!(serv.session_exists(1));
    assert!(serv.client_info(1).is_some());
    conn.set_ssl(true);
    assert!(!serv.session_exists(1));
    assert!(serv.client_info(1).is_none());
    assert!(!serv.protect_session(1, true));
    assert!(!serv.bind_session(1, 123));
    assert!(!crate::dispatch::feedback(serv, 1, ServerEvent::PauseRecv));
    conn.set_ssl_ready(true);
    assert!(serv.session_exists(1));
    assert!(serv.protect_session(1, true));
    assert!(conn.protect());
    assert!(serv.bind_session(1, 123));
    assert!(!serv.bind_session(1, 456));
    assert_eq!(serv.client_info(1).unwrap().uid, 123);
    conn.set_peer_closed(true);
    assert!(!serv.session_exists(1));
    assert!(!serv.protect_session(1, false));
    assert!(!crate::dispatch::feedback(serv, 1, ServerEvent::PauseRecv));
    assert!(!crate::dispatch::feedback(serv, 1, ServerEvent::ResumeRecv));
    conn.set_peer_closed(false);
    assert!(serv.session_exists(1));
    conn.set_closing(true);
    assert!(!serv.session_exists(1));
    assert!(!serv.protect_session(1, false));
    assert!(
        conn.protect(),
        "a rejected update leaves the generation alone"
    );
    assert!(!crate::dispatch::feedback(serv, 1, ServerEvent::ResumeRecv));
    assert!(
        serv.client_info(1).is_some(),
        "closing metadata remains queryable"
    );
    assert!(
        serv.by_session(1).is_some(),
        "closing session identity is retained"
    );
    conn.set_ssl(false);
}

#[test]
#[cfg_attr(miri, ignore = "descriptor reuse requires an isolated subprocess")]
fn copied_info_and_stale_queries_survive_descriptor_reuse() {
    // Isolate the fd table from other test threads so an unrelated accept cannot
    // take the descriptor between its deferred close and this test's accept.
    if std::env::var_os("SWOOLE_SESSION_REUSE_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "session_validation::copied_info_and_stale_queries_survive_descriptor_reuse",
                "--nocapture",
            ])
            .env("SWOOLE_SESSION_REUSE_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let (live, _clients) = accepted();
    let serv = live.server();
    let old = session(&live, 1);
    let fd = old.fd();
    assert!(serv.bind_session(1, 123));
    old.recv_queued_bytes().store(100, Relaxed);
    old.set_last_dispatch_time(123.0);
    let copied = serv.client_info(1).unwrap();
    // Queue the peer first so the accepted replacement can take the released fd.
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
    assert!(!serv.session_exists(1));
    assert!(serv.client_info(1).is_none());
    assert!(!serv.protect_session(1, true));
    assert!(!serv.bind_session(1, 456));
    assert!(!crate::dispatch::feedback(serv, 1, ServerEvent::ResumeRecv));
    // An old session entry naming this descriptor still cannot name its replacement.
    live.state().session(1).unwrap().set_fd(fd);
    assert!(live.state().connection(1, Lookup::BySession).is_none());
    live.state().session(1).unwrap().set_fd(0);
    assert!(serv.session_exists(3));
    assert_eq!(current.uid(), 0);
    assert!(!current.protect());
    assert_eq!(copied.uid, 123);
    assert_eq!(copied.socket_fd, fd);
    assert_eq!(copied.recv_queued_bytes, 100);
    assert_eq!(copied.last_dispatch_time, 123.0);
}

#[test]
fn heartbeat_excludes_protected_unready_and_closing_sessions() {
    let (live, _clients) = accepted();
    let serv = live.server();
    let conn = session(&live, 1);
    serv.ports()
        .get(0)
        .unwrap()
        .config()
        .heartbeat_idle_time
        .set(10);
    conn.set_last_recv_time(1.0);
    assert_eq!(serv.heartbeat(20.0, false), [1]);
    assert!(serv.protect_session(1, true));
    assert_eq!(serv.heartbeat(20.0, false), []);
    assert!(serv.protect_session(1, false));
    conn.set_ssl(true);
    assert_eq!(serv.heartbeat(20.0, false), []);
    conn.set_ssl_ready(true);
    assert_eq!(serv.heartbeat(20.0, false), [1]);
    conn.set_peer_closed(true);
    assert_eq!(serv.heartbeat(20.0, false), []);
    conn.set_peer_closed(false);
    conn.set_closing(true);
    assert_eq!(serv.heartbeat(20.0, false), []);
    conn.set_ssl(false);
    conn.set_closing(false);
    assert_eq!(serv.heartbeat(20.0, true), [1]);
    assert!(conn.close_force());
    assert!(!serv.session_exists(1), "close is visible before dispatch");
    assert!(
        serv.heartbeat(20.0, true).is_empty(),
        "do not request close twice"
    );
}

#[test]
fn explicit_socket_must_name_a_listener_of_the_requested_type() {
    let (live, _clients) = accepted();
    let serv = live.server();
    let listener = i64::from(live.listener_fd);
    assert_eq!(serv.server_socket(listener, 1), Some((live.listener_fd, 1)));
    assert_eq!(serv.server_socket(listener, 2), None, "TCP is not UDP");
    assert_eq!(
        serv.server_socket(i64::from(session(&live, 1).fd()), 1),
        None
    );
    assert_eq!(serv.server_socket(-1, 1), None);
    assert_eq!(serv.server_socket(i64::MAX, 1), None);
}

#[test]
#[cfg_attr(miri, ignore = "shared server mappings are unavailable under Miri")]
fn concurrent_close_and_reuse_never_mix_client_info_generations() {
    use core::sync::atomic::Ordering::Release;
    use std::sync::{Arc, Barrier};
    swoole_rs_corebase::swr_v1_core_set_pagesize(4096);
    let server = crate::SharedServer::new(3);
    // The server is not published to any other thread until these tables are ready.
    let tables = unsafe { &mut *server.view().state().tables() };
    *tables.connection_list_mut() = crate::table::Table::calloc(4);
    *tables.session_list_mut() = crate::table::Table::calloc(4);
    unsafe { tables.set_max_connection_unchecked(4) };
    for id in [1, 2] {
        let entry = server.view().state().session(id).unwrap();
        entry.set_id(id);
        entry.set_fd(2);
    }
    let start = Arc::new(Barrier::new(4));
    std::thread::scope(|scope| {
        for _ in 0..3 {
            let reader = server.clone();
            let start = start.clone();
            scope.spawn(move || {
                start.wait();
                for _ in 0..10_000 {
                    if let Some((id, listener)) = reader.view().iterated(2) {
                        assert_eq!(id, i64::from(listener));
                    }
                    for id in [1, 2] {
                        if let Some(info) = reader.view().client_info(id) {
                            assert_eq!(i64::from(info.uid), id);
                            assert_eq!(info.connect_time, f64::from(u32::try_from(id).unwrap()));
                            assert_eq!(info.socket_fd, 2);
                            assert_eq!(i64::from(info.server_fd), id);
                        }
                    }
                }
            });
        }
        start.wait();
        let serv = server.view();
        let conn = serv.state().tables_ref().connection_at(2).unwrap();
        for turn in 0..10_000 {
            let id: u32 = 1 + turn % 2;
            {
                let _guard_slot = conn.hold_slot();
                conn.active().store(false, Release);
            }
            let _guard_slot = conn.hold_slot();
            conn.clear();
            conn.set_session_id(i64::from(id));
            conn.set_uid(id);
            conn.set_server_fd(i32::try_from(id).unwrap());
            conn.set_fd(2);
            conn.set_connect_time(f64::from(id));
            conn.active().store(true, Release);
        }
    });
}

#[test]
fn length_callback_state_rejects_closing_and_replaced_transports() {
    let (live, _clients) = accepted();
    let conn = session(&live, 1);
    let socket = conn.socket().unwrap();
    assert!(conn.read_callback_live(1, *socket));
    conn.set_recv_paused(true);
    assert!(
        conn.read_callback_live(1, *socket),
        "pause retains the input"
    );
    conn.set_close_queued(true);
    assert!(
        !conn.read_callback_live(1, *socket),
        "queued output must drain"
    );
    conn.set_close_queued(false);
    assert!(!conn.read_callback_live(1, *session(&live, 2).socket().unwrap()));
    conn.set_session_id(3);
    assert!(
        !conn.read_callback_live(1, *socket),
        "the old callback cannot inspect its successor"
    );
    conn.set_session_id(1);
    conn.active().store(false, Relaxed);
    assert!(!conn.read_callback_live(1, *socket));
    conn.active().store(true, Relaxed);
}
