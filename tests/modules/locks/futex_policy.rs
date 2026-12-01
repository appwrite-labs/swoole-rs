//! Deterministic syscall outcomes for races too short to coordinate with signals.
#![expect(
    clippy::disallowed_methods,
    reason = "fixed positive deadlines for scripted wait outcomes"
)]
use super::wait_with;
use crate::timer::Deadline;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

#[test]
fn changed_word_and_interruption_retry_until_a_token_is_taken() {
    let word = AtomicU32::new(0);
    let mut calls = 0;
    assert!(wait_with(&word, Some(Deadline::from_msec(5000)), |_| {
        calls += 1;
        match calls {
            1 => crate::set_errno(libc::EAGAIN),
            2 => crate::set_errno(libc::EINTR),
            3 => {
                word.store(1, SeqCst);
                crate::set_errno(libc::EAGAIN);
            }
            _ => panic!("the wakeup token must end the retry"),
        }
        -1
    }));
    assert_eq!(calls, 3);
    assert_eq!(word.load(SeqCst), 0);
}

#[test]
fn a_failed_syscall_does_not_consume_a_later_wakeup() {
    for error in [libc::ETIMEDOUT, libc::EINVAL] {
        let word = AtomicU32::new(0);
        assert!(!wait_with(&word, Some(Deadline::from_msec(5000)), |_| {
            word.store(1, SeqCst);
            crate::set_errno(error);
            -1
        }));
        assert_eq!(crate::sys::errno(), error);
        assert_eq!(
            word.load(SeqCst),
            1,
            "the next waiter can consume the token"
        );
    }
}

#[test]
fn invalid_timeout_is_refused_unless_a_token_is_already_ready() {
    let word = AtomicU32::new(1);
    assert!(wait_with(&word, None, |_| panic!("ready token")));
    assert!(!wait_with(&word, None, |timeout| {
        let timeout = timeout.unwrap();
        assert_eq!((timeout.tv_sec, timeout.tv_nsec), (0, 1_000_000_000));
        crate::set_errno(libc::EINVAL);
        -1
    }));
    assert_eq!(crate::sys::errno(), libc::EINVAL);
}
