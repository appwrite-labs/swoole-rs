use super::*;
use std::rc::Rc;

include!("../../support/run_in_child.rs");

struct Retired(Rc<Cell<bool>>);
impl Drop for Retired {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no AF_UNIX sockets")]
fn close_releases_descriptor_now_and_record_after_reactor_pass() {
    if run_in_child(
        "task_result::close_tests::close_releases_descriptor_now_and_record_after_reactor_pass",
    ) {
        return;
    }
    let live = crate::fixture::LiveServer::new();
    let path = std::env::temp_dir().join(format!("task-close-{}.sock", std::process::id()));
    let mut channel = Channel::new();
    assert!(channel.listen(path.clone(), |_| panic!(
        "closed channel delivered a result"
    )));
    let retired = Rc::new(Cell::new(false));
    let receiver = &channel.receiver.as_ref().unwrap().0;
    let fd = receiver.socket().fd();
    receiver
        .socket()
        .edit(|socket| socket.hold_owner(Box::new(Retired(retired.clone()))));
    channel.close();
    assert!(!path.exists());
    assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);
    assert_eq!(sys::errno(), libc::EBADF);
    assert!(
        !retired.get(),
        "the current reactor pass can still reference the record"
    );
    assert!(swoole_rs_corebase::reactor::event_api::swoole_event_sockets().is_empty());
    channel.close();
    swoole_rs_corebase::reactor::event_api::swoole_event_set_once(true);
    swoole_rs_corebase::reactor::reactor_wait(live.reactor().handle()).unwrap();
    assert!(retired.get(), "the reactor pass retires the record");
    drop(live);
}
