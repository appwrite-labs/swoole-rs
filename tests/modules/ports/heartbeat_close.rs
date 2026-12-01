use super::*;

#[test]
fn delayed_heartbeat_close_rechecks_activity_and_protection() {
    let (live, _client) = accepted();
    let (serv, reactor) = (live.server(), live.reactor());
    let conn = session(&live);
    serv.port_at(0).unwrap().config().heartbeat_idle_time.set(1);
    let now = swoole_rs_corebase::microtime();
    conn.set_last_recv_time(now - 2.0);
    let candidate = conn.session_id();
    assert_eq!(candidate, 1);
    conn.set_last_recv_time(swoole_rs_corebase::microtime());
    close(serv, reactor, candidate);
    assert!(!conn.close_force());
    assert_eq!(handled(), []);
    conn.set_last_recv_time(now - 2.0);
    conn.set_protect(true);
    close(serv, reactor, candidate);
    assert!(!conn.close_force());
    assert_eq!(handled(), []);
    conn.set_protect(false);
    close(serv, reactor, candidate);
    assert!(conn.close_force());
    assert!(!serv.protect_session(candidate, true));
    assert_eq!(handled(), [("told", conn.fd())]);
}

#[test]
fn queued_heartbeat_does_not_close_another_owner_or_a_stopping_reactor() {
    let (live, _client) = accepted();
    let (serv, reactor) = (live.server(), live.reactor());
    let conn = session(&live);
    serv.port_at(0).unwrap().config().heartbeat_idle_time.set(1);
    conn.set_last_recv_time(1.0);
    conn.set_reactor_id(1);
    close(serv, reactor, 1);
    assert!(!conn.close_force());
    assert_eq!(handled(), []);
    conn.set_reactor_id(0);
    reactor.handle().set_wait_exit(true);
    close(serv, reactor, 1);
    assert!(!conn.close_force());
    assert_eq!(handled(), []);
    reactor.handle().set_wait_exit(false);
    assert!(crate::conn_io::close_connection(
        serv,
        reactor,
        conn.socket()
    ));
    close(serv, reactor, 1);
    assert_eq!(
        handled(),
        [],
        "a late request cannot notify a retired session"
    );
}
