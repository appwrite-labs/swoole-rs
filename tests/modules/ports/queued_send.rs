use super::*;

#[test]
#[cfg_attr(miri, ignore = "Miri cannot call sendfile")]
fn failed_queued_sendfile_closes_and_drops_the_file_and_following_data() {
    let path = std::env::temp_dir().join(format!("swoole-failed-sendfile-{}", std::process::id()));
    std::fs::write(&path, b"abc").unwrap();
    let mut a = Accepted::new();
    a.serv().config().disable_notify.set(true);
    a.live.reactor().hold_server(a.serv());
    a.live.reactor().set_error_handler(|running, event| {
        let reactor = Reactor::running(running);
        crate::conn_io::peer_close(reactor.server().unwrap(), reactor, event, false)
    });
    let fd = a.conn().fd();
    let mut task = 0i64.to_ne_bytes().to_vec();
    task.extend(3usize.to_ne_bytes());
    task.extend(path.as_os_str().as_encoded_bytes());
    task.push(0);
    let info = DataHead {
        fd: 1,
        kind: ServerEvent::SendFile.code(),
        ext_flags: SENDFILE_DELETE,
        ..DataHead::default()
    };
    assert!(send_event_to_connection(a.serv(), &info, &task));
    assert_eq!(a.send(ServerEvent::SendData, 1, b"must not follow"), SW_OK);
    assert!(a.queued() > 0);
    std::fs::write(&path, b"").unwrap();
    assert!(crate::conn_io::write(
        a.serv(),
        a.live.reactor(),
        &mut a.conn().event(0, 0)
    ));
    assert!(a.closed(fd), "transport and its output queue were released");
    assert!(!path.exists(), "the failed owned file was removed");
    swoole_rs_corebase::reactor::event_api::swoole_event_set_once(true);
    swoole_rs_corebase::reactor::event_api::swoole_event_set_timeout_msec(0);
    assert!(swoole_rs_corebase::reactor::event_api::swoole_event_run());
    assert_eq!(
        a.client.read(&mut [0; 32]).unwrap(),
        0,
        "queued tail was discarded"
    );
}

#[test]
#[cfg_attr(miri, ignore = "16 MiB output exceeds Miri test time budget")]
fn blocked_send_rearms_its_idle_timer_in_milliseconds_and_drain_disarms_it() {
    use swoole_rs_corebase::timer::{delay_held, php::info};
    let a = Accepted::new();
    a.live.port().max_idle_time.set(1.25);
    a.sock().edit(|socket| socket.direct_send = false);
    let data = vec![7; 16 * 1024 * 1024];
    assert_eq!(a.send(ServerEvent::SendData, 1, &data), SW_OK);
    let timer = a.sock().read(SocketFields::send_timer).unwrap();
    assert_eq!(info(timer.id()).unwrap().0.interval, 1250);
    delay_held(Some(timer), 1);
    let before = info(timer.id()).unwrap().0.exec_msec;
    assert!(crate::conn_io::write(
        a.serv(),
        a.live.reactor(),
        &mut a.conn().event(0, 0)
    ));
    assert!(a.queued() > 0, "the unread client leaves output pending");
    let after = info(timer.id()).unwrap().0.exec_msec;
    assert!(
        after >= before + 1249,
        "1.25 seconds must rearm for 1250 ms"
    );
    // Let the peer drain concurrently so the real write path reaches empty.
    let reader = a.client.try_clone().unwrap();
    let received = std::thread::spawn(move || {
        let mut bytes = vec![0; 16 * 1024 * 1024];
        (&reader).read_exact(&mut bytes).unwrap();
        bytes
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while a.queued() > 0 {
        assert!(std::time::Instant::now() < deadline, "output must drain");
        assert!(crate::conn_io::write(
            a.serv(),
            a.live.reactor(),
            &mut a.conn().event(0, 0)
        ));
        std::thread::yield_now();
    }
    assert!(a.sock().read(SocketFields::send_timer).is_none());
    assert!(info(timer.id()).is_none());
    assert_eq!(received.join().unwrap(), data);
}
