//! Admin scans may borrow only sockets owned by their reactor.
use super::*;

#[test]
fn get_connections_filters_the_owner_before_borrowing_sockets() {
    let (mut live, _clients) = crate::conn_io::tests::accepted();
    live.config_mut().reactor_num.set(2);
    let previous = (
        swoole_rs_corebase::thread_kind(),
        swoole_rs_corebase::thread_id(),
    );
    for mode in [Mode::Process, Mode::Thread] {
        live.config_mut().mode_ = mode;
        let foreign = crate::conn_io::tests::session(&live, 1);
        let owner = u16::from(foreign.fd() % 2 == 0);
        swoole_rs_corebase::set_thread(previous.0, owner);
        let reply = foreign
            .socket()
            .unwrap()
            .edit(|_| answer(live.server(), 8, b"{}"));
        assert!(!reply.contains("\"session_id\":1,"), "{mode:?}: {reply}");
    }
    swoole_rs_corebase::set_thread(previous.0, previous.1);
}

#[test]
fn session_queries_require_the_current_owner_and_generation() {
    let (mut live, _clients) = crate::conn_io::tests::accepted();
    live.config_mut().reactor_num.set(2);
    let previous = (
        swoole_rs_corebase::thread_kind(),
        swoole_rs_corebase::thread_id(),
    );
    for mode in [Mode::Process, Mode::Thread] {
        live.config_mut().mode_ = mode;
        let conn = crate::conn_io::tests::session(&live, 1);
        let owner = u16::try_from(conn.fd() % 2).unwrap();
        swoole_rs_corebase::set_thread(previous.0, 1 - owner);
        let reply = conn
            .socket()
            .unwrap()
            .edit(|_| answer(live.server(), 9, br#"{"session_id":"1"}"#));
        assert!(reply.contains("\"code\":4004"), "{mode:?}: {reply}");

        swoole_rs_corebase::set_thread(previous.0, owner);
        let reply = answer(live.server(), 9, br#"{"session_id":"1"}"#);
        assert!(reply.contains("\"session_id\":1,"), "{mode:?}: {reply}");

        let old = conn.session_id();
        conn.set_session_id(old + 1_048_576);
        let reply = answer(live.server(), 9, br#"{"session_id":"1"}"#);
        assert!(reply.contains("\"code\":4004"), "{mode:?}: {reply}");
        conn.set_session_id(old);
    }
    live.config_mut().mode_ = Mode::Base;
    swoole_rs_corebase::set_thread(previous.0, 7);
    let reply = answer(live.server(), 9, br#"{"session_id":"1"}"#);
    assert!(reply.contains("\"session_id\":1,"), "{reply}");
    swoole_rs_corebase::set_thread(previous.0, previous.1);
}
