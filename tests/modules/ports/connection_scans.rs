//! Descriptor snapshots and owner-reactor traversal of live connection tables.
use super::*;
use crate::conn_io::tests::{accepted, session};
use core::sync::atomic::Ordering::Relaxed;

#[test]
fn callbacks_can_change_bounds_without_changing_the_scan() {
    let (live, _clients) = accepted();
    let mut seen = Vec::new();
    connections(live.state()).for_each(|conn| {
        seen.push(conn.session_id());
        // A close or accept can take this same lock from inside a callback.
        live.state().locked.lock();
        live.server().fd_bounds().max_fd.store(conn.fd(), Relaxed);
        live.state().locked.unlock();
    });
    seen.sort_unstable();
    assert_eq!(seen, [1, 2]);
}

#[test]
fn owner_callbacks_skip_a_slot_closed_by_an_earlier_callback() {
    let (live, _clients) = accepted();
    let (mut first, mut later) = (session(&live, 1), session(&live, 2));
    if first.fd() > later.fd() {
        core::mem::swap(&mut first, &mut later);
    }
    let mut seen = Vec::new();
    each_connection_on_reactor(live.state(), 0, |conn| {
        seen.push(conn.session_id());
        assert!(crate::conn_io::close_connection(
            live.server(),
            live.reactor(),
            later.socket(),
        ));
    });
    assert_eq!(seen, [first.session_id()]);
}

#[test]
fn owner_selection_uses_the_fd_before_reading_slot_fields() {
    let (mut live, _clients) = accepted();
    live.config_mut().reactor_num.set(2);
    let owner = u16::from(session(&live, 1).fd() % 2 == 0);
    for mode in [Mode::Process, Mode::Thread] {
        live.config_mut().mode_ = mode;
        let foreign = session(&live, 1);
        let mut seen = Vec::new();
        foreign.socket().unwrap().edit(|_| {
            each_connection_on_reactor(live.state(), owner, |conn| {
                // This would alias the held socket if traversal chose its slot.
                assert!(conn.socket().is_some_and(|socket| socket.read(|_| true)));
                seen.push(conn.fd());
            });
        });
        assert!(!seen.contains(&foreign.fd()));
        assert!(seen.iter().all(|fd| fd % 2 == i32::from(owner)));
    }
    let bounds = live.state().connection_fds().unwrap();
    live.config_mut().mode_ = Mode::Base;
    live.server()
        .fd_bounds()
        .min_fd
        .store(*bounds.start(), Relaxed);
    live.server()
        .fd_bounds()
        .max_fd
        .store(*bounds.end(), Relaxed);
    let mut seen = Vec::new();
    each_connection_on_reactor(live.state(), 7, |conn| seen.push(conn.session_id()));
    seen.sort_unstable();
    assert_eq!(seen, [1, 2], "a BASE worker owns its private table");
}

#[test]
fn bounds_snapshot_keeps_concurrent_updates_together() {
    let live = crate::fixture::LiveServer::new();
    let bounds = live.server().fd_bounds();
    let lock = &live.state().locked;
    bounds.min_fd.store(10, Relaxed);
    bounds.max_fd.store(20, Relaxed);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for i in 0..2000 {
                let (first, last) = if i % 2 == 0 { (30, 40) } else { (10, 20) };
                lock.lock();
                bounds.min_fd.store(first, Relaxed);
                std::thread::yield_now();
                bounds.max_fd.store(last, Relaxed);
                lock.unlock();
            }
        });
        for _ in 0..2000 {
            let range = live.state().connection_fds().unwrap().into_inner();
            assert!(matches!(range, (10, 20) | (30, 40)), "{range:?}");
        }
    });
}
