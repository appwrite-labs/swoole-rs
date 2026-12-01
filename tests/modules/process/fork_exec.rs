use crate::utilities::isolated_process::run_in_child;

#[test]
#[cfg_attr(miri, ignore = "Miri cannot spawn a process")]
fn a_refused_fork_is_negative_and_never_runs_the_child() {
    if run_in_child(
        "lifecycle::fork_exec_tests::a_refused_fork_is_negative_and_never_runs_the_child",
    ) {
        return;
    }
    assert!(!crate::swr_v1_core_initialized());
    assert_eq!(
        super::fork_exec::<()>(|| panic!("fork was refused")),
        Ok(-1)
    );
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot fork or create a reactor")]
fn child_resets_the_inherited_reactor_and_signal_handlers() {
    use crate::process::signal_upstream::{self as signal, Handler};
    use crate::reactor::event_api::swoole_event_is_available;

    if run_in_child(
        "lifecycle::fork_exec_tests::child_resets_the_inherited_reactor_and_signal_handlers",
    ) {
        return;
    }
    assert!(crate::swr_v1_core_init());
    super::register_upper_layer();
    assert_eq!(crate::reactor::swoole_event_init(0), Ok(()));
    _ = signal::set(libc::SIGUSR1, Handler::IGNORE, true);
    let pid = super::fork_exec::<()>(|| {
        let wrong = swoole_event_is_available() || signal::get(libc::SIGUSR1) != Handler::NONE;
        unsafe { libc::_exit(i32::from(wrong)) };
    })
    .unwrap();
    assert!(pid > 0);
    let mut status = 0;
    assert_eq!(
        crate::sys::waitpid(pid, Some(&mut status), 0).unwrap(),
        Some(pid)
    );
    assert!(libc::WIFEXITED(status));
    assert_eq!(libc::WEXITSTATUS(status), 0);
    assert!(
        swoole_event_is_available(),
        "the parent's reactor is untouched"
    );
    assert_eq!(signal::get(libc::SIGUSR1), Handler::IGNORE);
    signal::clear();
    crate::reactor::swoole_event_free();
}
