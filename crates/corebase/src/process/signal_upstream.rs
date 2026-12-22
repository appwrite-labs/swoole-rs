// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/os/signal.cc (Swoole contributors).
//! `swoole_signal_set`, `_callback`, `_get_handler`, `_get_listener_num` and `_clear`
//! as Rust operations over the signal loop, and the event-loop effects that loop asks
//! for: the signalfd socket, its reactor handler, exit condition and destroy callback,
//! and the warnings. The process patch deletes `src/os/signal.cc`.
use crate::log;
pub use crate::process::signal::Handler;
use crate::process::signal::{Slot, origin, save_origin, sigaction, signal_name, signal_set, slot};
use crate::process::signal_loop::{self, Ops, Report};
use crate::reactor::ReactorPrepared;
use crate::sys::set_errno;
use std::ffi::c_int;
use std::sync::atomic::Ordering::Relaxed;

/// `SW_FD_SIGNAL` and `SW_ERROR_UNREGISTERED_SIGNAL`.
#[cfg(target_os = "linux")]
const FD_SIGNAL: c_int = crate::constants::FdType::SW_FD_SIGNAL as c_int;
const UNREGISTERED_SIGNAL: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_UNREGISTERED_SIGNAL as c_int;

use crate::log::LogLevel::SW_LOG_WARNING as LOG_WARNING;

/// The fields of the thread's event loop, available or not (`sw_reactor()`).
fn current() -> Option<ReactorPrepared> {
    crate::reactor::event_api::current_prepared()
}

fn capabilities() -> u8 {
    u8::from(cfg!(target_os = "linux"))
        | (u8::from(cfg!(any(
            target_os = "macos",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd",
            target_os = "dragonfly"
        ))) << 1)
}

fn available() -> bool {
    !crate::reactor::event_api::swr_v1_event_reactor().is_null()
}

fn has_reactor() -> bool {
    current().is_some()
}

fn native_handle() -> i32 {
    crate::reactor::event_api::field(|fields| fields.native_handle).unwrap_or(-1)
}

fn report(report: Report) {
    let unregistered = |origin, signo| {
        log::error_log(
            LOG_WARNING,
            UNREGISTERED_SIGNAL,
            origin,
            format_args!(
                "Unable to find callback function for signal {}",
                signal_name(signo).as_cstr().to_string_lossy()
            ),
        );
    };
    let failed = |error, origin, message: std::fmt::Arguments<'_>| {
        log::sys_warning_errno(error, origin, message);
        set_errno(error);
    };
    match report {
        Report::CallbackOutOfRange(signo) => log::warning(
            c"swoole_signal_callback",
            format_args!("signal[{signo}] numberis invalid"),
        ),
        Report::HandlerOutOfRange(signo) => log::warning(
            c"swoole_signal_get_handler",
            format_args!("signal[{signo}] numberis invalid"),
        ),
        Report::CallbackUnregistered(signo) => unregistered(c"swoole_signal_callback", signo),
        Report::SignalfdFailed(error) => failed(
            error,
            c"swoole_signalfd_create",
            format_args!("signalfd() failed"),
        ),
        Report::MaskFailed(error) => failed(
            error,
            c"swoole_signalfd_create",
            format_args!("sigprocmask() failed"),
        ),
        Report::UnblockFailed(error) => failed(
            error,
            c"swoole_signalfd_clear",
            format_args!("sigprocmask(SIG_UNBLOCK) failed"),
        ),
        Report::ReadFailed(error) => failed(
            error,
            c"swoole_signalfd_event_callback",
            format_args!("read from signalfd failed"),
        ),
        Report::UnknownSignal(signo) => log::warning(
            c"swoole_signalfd_event_callback",
            format_args!("unknown signal[{signo}]"),
        ),
        Report::ReadUnregistered(signo) => unregistered(c"swoole_signalfd_event_callback", signo),
        Report::KeventFailed { signo, error } => failed(
            error,
            c"swoole_signal_kqueue_set",
            format_args!("kevent set signal[{signo}] error"),
        ),
    }
}

#[cfg(target_os = "linux")]
mod descriptor {
    use super::{FD_SIGNAL, OPS, c_int};
    use crate::CellExt;
    use crate::process::signal_loop::DescriptorOps;
    use crate::reactor::event_api::{
        FdHandler, event_add, fd_handler, isset_handler, set_handlers,
    };
    use crate::reactor::{OwnedSocket, SocketRecord};
    use core::cell::Cell;

    std::thread_local! {
        /// The signalfd's socket wrapper, on the signal thread: none, or the one
        /// `make` created and `free` has not yet released.
        static SOCKET: Cell<Option<OwnedSocket>> = const { Cell::new(None) };
    }

    pub(super) fn make(fd: i32) {
        let socket = OwnedSocket::new(Box::new(SocketRecord::with_fd(fd, FD_SIGNAL)));
        SOCKET.set(Some(socket));
    }

    /// `f` over the wrapper, while there is one, taken out and put back: a call `f`
    /// makes back into this module finds none.
    fn with<R>(f: impl FnOnce(&OwnedSocket) -> R) -> Option<R> {
        SOCKET.with(|cell| cell.with_taken(|socket| socket.as_ref().map(f)))
    }

    /// Frees the wrapper but not the descriptor, which the signalfd backend closes.
    pub(super) fn free() {
        // Socket release can be deferred. Retire the registration while the
        // wrapper still has its fd, observing the same fork rule as teardown.
        if let Some(reactor) = crate::reactor::event_api::running() {
            destroyed(reactor);
        }
        let Some(socket) = SOCKET.take() else {
            return;
        };
        socket
            .socket()
            .edit(crate::reactor::SocketFields::forget_descriptor);
        crate::tls::upstream::socket_free(Some(socket));
    }

    pub(super) fn reading() -> bool {
        let read = crate::reactor::Events::READ;
        with(|socket| socket.socket().read(|record| record.registered_for(read))).unwrap_or(false)
    }

    pub(super) fn add(events: i32) -> bool {
        with(|socket| event_add(socket.heap(), crate::reactor::Events::from_bits(events)))
            .unwrap_or(false)
    }

    pub(super) fn del(reactor: crate::reactor::Running<'_>) {
        with(|socket| {
            let socket = socket.socket();
            if socket.read(|record| record.has_interest() && !record.has_left_reactor())
                && reactor
                    .registry(|registry| registry.get(socket.fd()))
                    .is_some_and(|entry| entry.as_ptr() == socket.as_ptr())
            {
                _ = crate::reactor::reactor_upstream::reactor_del(reactor, socket);
            }
        });
    }

    pub(super) fn installed() -> bool {
        isset_handler(FD_SIGNAL, crate::reactor::Events::READ)
    }

    /// The signalfd's read handler.
    struct Read;

    impl FdHandler for Read {
        fn handle(fd: c_int) -> bool {
            crate::process::signal_loop::read(fd, &OPS);
            true
        }
    }

    pub(super) fn destroyed(reactor: crate::reactor::Running<'_>) {
        crate::process::signal_loop::destroyed(&OPS, reactor);
    }

    /// Only a registered signalfd contributes to the reactor's count.
    fn exit_condition(event_num: &mut usize) -> bool {
        !reading() || crate::process::signal_loop::exit_condition(event_num)
    }

    /// The read handler, the exit condition and the destroy callback.
    pub(super) fn install() {
        set_handlers(
            FD_SIGNAL,
            Some(fd_handler::<Read>),
            None,
            crate::reactor::ErrorHandler::ConnectionDefault,
        );
        crate::reactor::swr_v1_event_set_exit_condition(
            crate::reactor::ExitCondition::Signalfd,
            exit_condition,
        );
        crate::reactor::event_api::on_destroy(destroyed);
    }

    pub(super) static OPS_DESCRIPTOR: DescriptorOps = DescriptorOps {
        make,
        free,
        reading,
        add,
        del,
        installed,
        install,
    };
}

struct SavedSignal {
    number: c_int,
    handler: usize,
    registered: u16,
    slot: &'static Slot,
    active: bool,
    action: libc::sigaction,
    origin: Option<libc::sigaction>,
    blocked: bool,
    #[cfg(target_os = "linux")]
    descriptor: bool,
}

/// Temporarily install native pool handlers, preserving how the calling thread
/// received each signal, including those previously routed through signalfd.
#[must_use]
pub struct SignalGuard<const N: usize> {
    saved: [Option<SavedSignal>; N],
    mask: libc::sigset_t,
    pid: c_int,
}

impl<const N: usize> SignalGuard<N> {
    /// Install the handlers until the guard drops in the installing process.
    pub fn install(numbers: [c_int; N], handler: Handler) -> Self {
        use crate::sys;
        let mut mask = sys::zeroed();
        sys::sigemptyset(&mut mask);
        for signo in numbers.into_iter().filter(|&signo| signo > 0) {
            sys::sigaddset(&mut mask, signo);
        }
        let mut previous = sys::zeroed();
        sys::pthread_sigmask(libc::SIG_BLOCK, Some(&mask), Some(&mut previous));
        let mut unblock = mask;
        let saved = numbers.map(|number| {
            if number == 0 {
                return None;
            }
            let slot = slot(number)?;
            let action = sigaction(number, None)?;
            let mut saved_origin = None;
            origin(number, |old| saved_origin = *old);
            let saved = SavedSignal {
                number,
                handler: slot.handler.load(Relaxed),
                registered: slot.signo.load(Relaxed),
                slot,
                active: slot.activated.load(Relaxed),
                action,
                origin: saved_origin,
                blocked: sys::sigismember(&previous, number) == 1,
                #[cfg(target_os = "linux")]
                descriptor: super::signalfd::route(number, false),
            };
            let keep_blocked = saved.blocked;
            #[cfg(target_os = "linux")]
            let keep_blocked = keep_blocked && !saved.descriptor;
            if keep_blocked {
                sys::sigdelset(&mut unblock, number);
            }
            signal_set(number, handler, false, swoole_signal_callback, has_reactor);
            Some(saved)
        });
        #[cfg(target_os = "linux")]
        super::signalfd::update_mask();
        sys::pthread_sigmask(libc::SIG_UNBLOCK, Some(&unblock), None);
        Self {
            saved,
            mask,
            pid: super::os::getpid(),
        }
    }
}

impl<const N: usize> Drop for SignalGuard<N> {
    fn drop(&mut self) {
        use crate::sys;
        if super::os::getpid() != self.pid {
            return;
        }
        sys::pthread_sigmask(libc::SIG_BLOCK, Some(&self.mask), None);
        let mut unblock = self.mask;
        for saved in self.saved.iter().flatten().rev() {
            let number = saved.number;
            saved.slot.handler.store(saved.handler, Relaxed);
            saved.slot.signo.store(saved.registered, Relaxed);
            saved.slot.activated.store(saved.active, Relaxed);
            save_origin(number, saved.origin);
            sigaction(number, Some(&saved.action));
            if saved.blocked {
                sys::sigdelset(&mut unblock, number);
            }
            #[cfg(target_os = "linux")]
            super::signalfd::route(number, saved.descriptor);
        }
        #[cfg(target_os = "linux")]
        {
            super::signalfd::update_mask();
            if self.saved.iter().flatten().any(|saved| saved.descriptor) {
                signal_loop::setup(&OPS);
            }
        }
        sys::pthread_sigmask(libc::SIG_UNBLOCK, Some(&unblock), None);
    }
}

/// Reattach listeners to the newly published main-thread reactor.
pub(crate) fn init_reactor() {
    crate::reactor::swr_v1_event_set_exit_condition(
        crate::reactor::ExitCondition::SignalListener,
        |_| crate::swr_v1_core_signal_listener_num() == 0 || !crate::swr_v1_core_wait_signal(),
    );
    #[cfg(target_os = "linux")]
    if crate::swr_v1_core_enable_signalfd() && crate::process::signalfd::signalfd_fd() != -1 {
        signal_loop::setup(&OPS);
    }
}

static OPS: Ops = Ops {
    capabilities,
    available,
    has_reactor,
    native_handle,
    callback: swoole_signal_callback,
    #[cfg(target_os = "linux")]
    descriptor: Some(&descriptor::OPS_DESCRIPTOR),
    #[cfg(not(target_os = "linux"))]
    descriptor: None,
    report,
};

/// `swoole_signal_set(signo, handler, safety)`: the handler it replaced.
#[must_use]
pub fn set(signo: c_int, handler: Handler, safety: bool) -> Handler {
    signal_loop::set(signo, handler, safety, &OPS)
}

/// `swoole_signal_get_handler(signo)`.
#[must_use]
pub fn get(signo: c_int) -> Handler {
    signal_loop::get(signo, &OPS)
}

/// `swoole_signal_clear()` as `reactor` is destroyed: the signalfd wrapper leaves
/// `reactor` first, so freeing it doesn't reach for the thread's reactor.
pub(crate) fn clear_destroyed(reactor: crate::reactor::Running<'_>) {
    #[cfg(target_os = "linux")]
    descriptor::destroyed(reactor);
    #[cfg(not(target_os = "linux"))]
    let _ = reactor;
    clear();
}

/// `swoole_signal_clear()`.
pub fn clear() {
    signal_loop::clear(&OPS);
}

/// `void swoole_signal_callback(int signo)`: runs the handler registered for `signo`,
/// which [`Handler::new`] or C++'s `SignalHandler` made sound to call with any
/// signal number.
pub extern "C" fn swoole_signal_callback(signo: c_int) {
    signal_loop::callback(signo, &OPS);
}

/// `SignalHandler swoole_signal_get_handler(int signo)`.
#[must_use]
pub extern "C" fn swoole_signal_get_handler(signo: c_int) -> usize {
    get(signo).raw()
}

/// `uint32_t swoole_signal_get_listener_num()`.
#[must_use]
pub extern "C" fn swoole_signal_get_listener_num() -> u32 {
    signal_loop::listener_num()
}

/// `void swoole_signal_clear()`.
pub extern "C" fn swoole_signal_clear() {
    clear();
}
