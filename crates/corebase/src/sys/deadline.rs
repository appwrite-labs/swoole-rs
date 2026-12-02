// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/wrapper/timer.cc (Swoole contributors).
//! Monotonic deadlines shared by blocking and reactor-driven waits.
use crate::CCast;
use std::ffi::c_int;
use std::num::NonZeroU64;
use std::time::Duration;

/// When a wait ends: an instant on the timer's monotonic clock, in nanoseconds, or
/// never. Every wait takes one, so a wait with no end is written
/// [`Deadline::never`] where it is made. One word, so it passes in a register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline(Option<NonZeroU64>);

#[expect(
    clippy::disallowed_methods,
    reason = "the PHP-boundary readers of a timeout, whose -1 waits forever as upstream's"
)]
impl Deadline {
    /// A wait that only its waker, a cancel or a close ends. Only the PHP-API
    /// boundary, where upstream's API waits forever, reaches it; elsewhere clippy.toml
    /// bans it, so each caller states what ends its wait.
    #[must_use]
    pub const fn never() -> Self {
        Self(None)
    }

    /// Whether this is [`Deadline::never`].
    #[must_use]
    pub const fn is_never(self) -> bool {
        self.0.is_none()
    }

    /// Upstream's `int timeout_msec`, as `Lock::lock` reads it: a positive one ends
    /// that many milliseconds from now; zero or a negative one is [`Deadline::never`].
    #[must_use]
    pub fn from_msec(ms: c_int) -> Self {
        match u64::try_from(ms) {
            Ok(ms) if ms > 0 => Self::after(ms * 1_000_000),
            _ => Self::never(),
        }
    }

    /// Upstream's `timeout` seconds, as `sw_atomic_futex_wait` reads them: a positive
    /// one ends its whole seconds and truncated nanoseconds from now; zero, a negative
    /// one or NaN is [`Deadline::never`], as is one past what the clock holds. None for
    /// one whose `timespec` is invalid (infinity, or past 2^63 seconds), which Linux's
    /// futex refuses with `EINVAL`.
    #[must_use]
    pub fn from_futex_timeout(seconds: f64) -> Option<Self> {
        if seconds > 0.0 {
            let sec = seconds.c_cast::<i64>();
            let nsec = ((seconds - sec.c_cast::<f64>()) * 1000.0 * 1000.0 * 1000.0).c_cast::<i64>();
            if nsec >= 1_000_000_000 {
                return None;
            }
            let nanos = u64::try_from(sec)
                .ok()
                .and_then(|sec| sec.checked_mul(1_000_000_000));
            if let Some(nanos) = nanos.and_then(|nanos| nanos.checked_add(nsec.cast_unsigned())) {
                return Some(Self::after(nanos));
            }
        }
        Some(Self::never())
    }

    /// `nanos` from now; never when the clock can't hold it. Kept out of line, so a
    /// caller whose usual wait never ends doesn't make room for the clock read.
    #[inline(never)]
    pub(crate) fn after(nanos: u64) -> Self {
        Self(now_nanos().checked_add(nanos).and_then(NonZeroU64::new))
    }

    /// The time left until the deadline, zero once it passed; none when it never comes.
    #[must_use]
    pub fn remaining(self) -> Option<Duration> {
        Some(Duration::from_nanos(
            self.0?.get().saturating_sub(now_nanos()),
        ))
    }
}

/// The timer's clock (`Timer::get_absolute_msec`'s) in nanoseconds.
fn now_nanos() -> u64 {
    #[cfg(target_vendor = "apple")]
    let clock = libc::CLOCK_UPTIME_RAW;
    #[cfg(not(target_vendor = "apple"))]
    let clock = libc::CLOCK_MONOTONIC;
    let now = super::clock_time(clock);
    let (sec, nsec) = (u64::try_from(now.tv_sec), u64::try_from(now.tv_nsec));
    let (sec, nsec) = (sec.unwrap_or(0), nsec.unwrap_or(0));
    sec.saturating_mul(1_000_000_000).saturating_add(nsec)
}
