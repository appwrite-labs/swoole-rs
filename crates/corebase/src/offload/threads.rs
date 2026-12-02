// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/os/async_thread.cc (Swoole contributors).
//! `AsyncThreads`, a reactor thread's handle on crates/corebase/src/ossupport's shared pool, and
//! the dispatcher used by coroutine offload and DNS lookups. The pool runs an event
//! on a worker and writes its address to the completion pipe; the reactor reads it
//! back and runs its callback. Each pool copy of an event holds a reference to its
//! request record. The ossupport patch deletes `src/os/async_thread.cc`.
use crate::offload::AsyncEvent;
use crate::ossupport::{Pool, PoolHooks, pool_complete};
use crate::reactor::event_api::{on_destroy, swr_v1_event_current};
use crate::reactor::{Event, Running};
use crate::tls::socket_pair::{SocketPair, drop, unix_socket_for};
use crate::{
    log, microtime, set_thread_async_threads, swoole_thread_clean, swoole_thread_init,
    swr_v1_core_aio_core_worker_num, swr_v1_core_aio_max_idle_time, swr_v1_core_aio_max_wait_time,
    swr_v1_core_aio_worker_num, swr_v1_core_cpu_num, thread_async_threads,
};
use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::io::Write;
use std::net::Shutdown;
use std::os::fd::FromRawFd;
use std::os::unix::net::UnixStream;
use std::ptr;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};

/// `SW_FD_AIO`.
const FD_AIO: c_int = crate::constants::FdType::SW_FD_AIO as c_int;
/// `SW_ERROR_SYSTEM_CALL_FAIL`, `SW_ERROR_WRONG_OPERATION`, `SW_ERROR_AIO_BAD_REQUEST`
/// and `SW_ERROR_AIO_CANCELED`.
const SYSTEM_CALL_FAIL: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SYSTEM_CALL_FAIL as c_int;
const WRONG_OPERATION: c_int = swoole_rs_error::ErrorCode::SW_ERROR_WRONG_OPERATION as c_int;
const AIO_BAD_REQUEST: c_int = swoole_rs_error::ErrorCode::SW_ERROR_AIO_BAD_REQUEST as c_int;
const AIO_CANCELED: c_int = swoole_rs_error::ErrorCode::SW_ERROR_AIO_CANCELED as c_int;

/// `swoole::AsyncThreads`, opaque to native code: the events in flight, the
/// completion pipe (the master end writes, the worker end reads) and the pool.
pub struct AsyncThreads {
    task_num: usize,
    completed_bytes: Vec<u8>,
    pipe: SocketPair,
    endpoint: Option<Arc<Endpoint>>,
    pool: Option<&'static Pool>,
}

thread_local! {
    /// The thread's handle; `SwooleTG.async_threads` holds its address while it is here.
    static THREADS: Cell<Option<Box<AsyncThreads>>> = const { Cell::new(None) };
}

/// `f` over the current reactor's handle, including a thread-context coroutine
/// that adopted its pointer. Those threads run serially; no `f` switches coroutine
/// or runs a callback that can free the handle.
fn with_current<R>(f: impl FnOnce(&mut AsyncThreads) -> R) -> Option<R> {
    let current = thread_async_threads().cast::<AsyncThreads>();
    // SAFETY: the reactor owner keeps the box live, including while a serialized
    // thread-context coroutine adopts it. No other borrow reaches it during `f`.
    unsafe { current.as_mut() }.map(f)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct Pending {
    events: Vec<Dispatched>,
    spare: Option<Dispatched>,
    active: usize,
    closed: bool,
}

/// The origin owns pending events until completion or teardown. Workers own a
/// descriptor reference, never a pointer into the origin's socket records.
struct Endpoint {
    stream: UnixStream,
    writer: Mutex<()>,
    retirement: Mutex<Option<usize>>,
    pending: Mutex<Pending>,
    idle: Condvar,
}

static DEFAULT_ENDPOINT: Mutex<Weak<Endpoint>> = Mutex::new(Weak::new());

impl Endpoint {
    fn new(fd: c_int) -> Option<Arc<Self>> {
        let fd = crate::sys::dup(fd).ok()?;
        // SAFETY: dup returned a fresh descriptor transferred to this stream.
        let stream = unsafe { UnixStream::from_raw_fd(fd) };
        stream.set_nonblocking(false).ok()?;
        Some(Arc::new(Self {
            stream,
            writer: Mutex::new(()),
            retirement: Mutex::new(None),
            pending: Mutex::new(Pending::default()),
            idle: Condvar::new(),
        }))
    }

    fn finished(&self) {
        let mut pending = lock(&self.pending);
        pending.active -= 1;
        if pending.closed && pending.active == 0 {
            self.idle.notify_one();
        }
    }

    fn write(&self, token: usize) -> bool {
        // A token can span writes. Serialize only writers to this endpoint.
        let _guard = lock(&self.writer);
        let sent = write_token(&token.to_ne_bytes(), |bytes| {
            (&self.stream).write(bytes).ok()
        });
        if !sent {
            let error = crate::sys::errno();
            _ = self.stream.shutdown(Shutdown::Write);
            crate::sys::set_errno(error);
            log::sys_warning(
                c"ThreadPool::main_func",
                format_args!("sendto swoole_aio_pipe_write failed"),
            );
        }
        sent
    }

    fn retire(&self, key: usize) -> bool {
        // The pool allows one retirement at a time. Zero is never a job pointer.
        let mut retirement = lock(&self.retirement);
        if !self.write(0) {
            return false;
        }
        *retirement = Some(key);
        true
    }

    fn join_retired(&self, pool: &Pool) {
        let key = lock(&self.retirement).take();
        if let Some(key) = key
            && !pool.join(key)
        {
            log::warning(
                c"ThreadPool::release_thread",
                format_args!("AIO thread#{key} is missing"),
            );
        }
    }

    /// Claims a completion before invoking a callback that may dispatch or yield.
    fn complete(&self, token: usize) {
        let event_ref = {
            let mut pending = lock(&self.pending);
            let Some(index) = pending.events.iter().position(|held| held.token() == token) else {
                return;
            };
            let mut event = pending.events.swap_remove(index);
            if pending.spare.is_none()
                && let Some(job) = Arc::get_mut(&mut event.0)
            {
                // Reentrant dispatch can reuse this allocation as soon as the
                // callback runs. Keep no request data in the idle slot.
                let slot = job.event.get_mut().unwrap_or_else(PoisonError::into_inner);
                let completed = std::mem::replace(&mut slot.0, AsyncEvent::empty());
                pending.spare = Some(event);
                completed
            } else {
                event.snapshot()
            }
        };
        if event_ref.canceled.load(Relaxed) == 0
            && let Some(callback) = event_ref.callback
        {
            callback(&event_ref);
        }
        with_current(|threads| threads.task_num = threads.task_num.wrapping_sub(1));
    }

    fn stop(&self, pool: Option<&Pool>) {
        let tokens = {
            let mut pending = lock(&self.pending);
            pending.closed = true;
            pending
                .events
                .iter()
                .map(|event| {
                    event.cancel();
                    event.token()
                })
                .collect::<Vec<_>>()
        };
        // Wake writers before waiting: a full completion pipe needs no reader.
        _ = self.stream.shutdown(Shutdown::Both);
        if let Some(pool) = pool {
            self.join_retired(pool);
            pool.discard_pending(&tokens);
        }
        let pending = lock(&self.pending);
        let mut pending = self
            .idle
            .wait_while(pending, |pending| pending.active != 0)
            .unwrap_or_else(PoisonError::into_inner);
        pending.events.clear();
    }
}

/// A queued event's shared cancellation and result state. Only its originating
/// reactor calls the completion; a worker runs a private clone of its handler.
struct SharedEvent(AsyncEvent);

#[expect(
    clippy::non_send_fields_in_send_ty,
    reason = "the opaque object is paired with a private worker handler and origin-only callback; the origin joins outstanding handlers before releasing it"
)]
// SAFETY: handlers run on one worker over a private event copy; its origin keeps
// the handler's object alive until completion or joins the worker at teardown.
// Shared result/cancellation access is serialized, and callbacks stay on the origin.
unsafe impl Send for SharedEvent {}

/// A caller's owned reference survives a failed completion transport or teardown.
#[derive(Clone)]
pub struct Dispatched(Arc<Job>);

struct Job {
    event: Mutex<SharedEvent>,
    endpoint: Weak<Endpoint>,
}

impl Dispatched {
    #[cfg(test)]
    pub(super) fn new(event: AsyncEvent) -> Self {
        Self::for_endpoint(event, Weak::new())
    }

    fn for_endpoint(event: AsyncEvent, endpoint: Weak<Endpoint>) -> Self {
        Self(Arc::new(Job {
            event: Mutex::new(SharedEvent(event)),
            endpoint,
        }))
    }

    pub(super) fn with<R>(&self, action: impl FnOnce(&AsyncEvent) -> R) -> R {
        let shared = lock(&self.0.event);
        action(&shared.0)
    }

    pub(super) fn snapshot(&self) -> AsyncEvent {
        self.with(Clone::clone)
    }

    pub(super) fn cancel(&self) {
        self.with(|event| event.canceled.store(1, Relaxed));
    }

    /// The caller's object, retained unchanged in the queued event.
    #[must_use]
    pub fn object(&self) -> *mut c_void {
        self.with(AsyncEvent::object)
    }

    fn register(event: AsyncEvent, endpoint: &Arc<Endpoint>) -> Option<Self> {
        let mut pending = lock(&endpoint.pending);
        if pending.closed {
            return None;
        }
        let event = if let Some(spare) = pending.spare.take() {
            lock(&spare.0.event).0 = event;
            spare
        } else {
            Self::for_endpoint(event, Arc::downgrade(endpoint))
        };
        pending.events.push(event.clone());
        pending.active += 1;
        Some(event)
    }

    fn token(&self) -> usize {
        Arc::as_ptr(&self.0).addr()
    }

    fn into_worker(self) -> usize {
        Arc::into_raw(self.0).expose_provenance()
    }

    fn from_worker(token: usize) -> Self {
        // SAFETY: dispatch transfers one strong reference to the queue. Exactly one
        // of its execute and discard hooks takes that reference when it pops the token.
        Self(unsafe { Arc::from_raw(ptr::with_exposed_provenance(token)) })
    }

    fn send(self) -> bool {
        // The origin keeps the endpoint alive until all its workers finish.
        let Some(endpoint) = self.0.endpoint.upgrade() else {
            return false;
        };
        let token = self.token();
        core::mem::drop(self);
        let sent = endpoint.write(token);
        endpoint.finished();
        sent
    }
}

/// Transfer ownership only after the complete token was written.
fn write_token(mut token: &[u8], mut write: impl FnMut(&[u8]) -> Option<usize>) -> bool {
    while !token.is_empty() {
        match write(token) {
            Some(written) if written == token.len() => return true,
            Some(0) => {
                crate::sys::set_errno(libc::EPIPE);
                return false;
            }
            Some(written) => {
                let Some(left) = token.get(written..) else {
                    return false;
                };
                token = left;
            }
            None if crate::sys::errno() == libc::EINTR => {}
            None => return false,
        }
    }
    true
}

/// The pool's worker: runs the event's handler over a copy unless it has none or
/// was canceled, then sends the event back with the copy's result.
extern "C" fn execute(token: usize) {
    let state = Dispatched::from_worker(token);
    let mut job = state.snapshot();
    match job.handler {
        None => job.set_result(-1, AIO_BAD_REQUEST),
        Some(_) if job.canceled.load(Relaxed) != 0 => job.set_result(-1, AIO_CANCELED),
        Some(handler) => handler(&mut job),
    }
    state.with(|event| event.publish(job.result()));
    core::mem::drop(job);
    state.send();
}

extern "C" fn discard(token: usize) {
    let event = Dispatched::from_worker(token);
    event.cancel();
    if let Some(endpoint) = event.0.endpoint.upgrade() {
        core::mem::drop(event);
        endpoint.finished();
    }
}

/// Ask the default reactor to join an idle worker. Its teardown also consumes
/// an accepted notice if the reactor exits before reading it.
extern "C" fn retire(key: usize) -> bool {
    let endpoint = lock(&DEFAULT_ENDPOINT).upgrade();
    endpoint.is_some_and(|endpoint| endpoint.retire(key))
}

extern "C" fn thread_init() {
    swoole_thread_init(false);
}

extern "C" fn thread_clean() {
    swoole_thread_clean(false);
}

extern "C" fn spawn_failed() {
    let error = std::io::Error::last_os_error();
    let code = error.raw_os_error().unwrap_or(0);
    let text = crate::sys::strerror(code);
    log::set_last_error(code);
    log::notice(format_args!(
        "ThreadPool::create_thread(): create aio thread failed, please check your system configuration or adjust aio_worker_num, Error: {text}[{code}]"
    ));
}

static HOOKS: PoolHooks = PoolHooks {
    thread_init,
    thread_clean,
    execute,
    discard,
    retire,
    spawn_failed,
};

/// The reactor's destroy callback: unregisters the pipe from `reactor` and frees
/// the handle.
fn destroyed(reactor: Running<'_>) {
    let Some(threads) = THREADS.take() else {
        return;
    };
    set_thread_async_threads(ptr::null_mut());
    // Its read end, registered on the closing reactor.
    if let Some(read) = threads.pipe.worker_end() {
        _ = crate::reactor::reactor_upstream::reactor_del(reactor, *read);
    }
}

/// The reactor's exit condition: in-flight events keep it running.
fn pending(event_num: &mut usize) -> bool {
    if with_current(|threads| {
        threads.task_num == 0
            && threads
                .pool
                .is_some_and(|pool| pool.pending_release_worker_num() == 0)
    }) == Some(true)
    {
        *event_num -= 1;
    }
    true
}

/// `new AsyncThreads()`: the pipe on the thread's reactor and a pool reference.
/// Null, with the last error set, without a reactor or a pipe.
fn create() -> *mut AsyncThreads {
    let reactor = swr_v1_event_current();
    if reactor.is_null() {
        log::warning(
            c"AsyncThreads::AsyncThreads",
            format_args!("no event loop, cannot initialized"),
        );
        log::set_last_error(WRONG_OPERATION);
        return ptr::null_mut();
    }
    create_with(unix_socket_for(FD_AIO, false, libc::SOCK_STREAM), || {
        Pool::acquire(
            HOOKS,
            usize::from(swr_v1_core_cpu_num()),
            swr_v1_core_aio_core_worker_num() as usize,
            swr_v1_core_aio_worker_num() as usize,
            swr_v1_core_aio_max_wait_time(),
            swr_v1_core_aio_max_idle_time(),
        )
    })
}

impl Drop for AsyncThreads {
    fn drop(&mut self) {
        if let Some(endpoint) = self.endpoint.take() {
            endpoint.stop(self.pool);
        }
        if let Some(pool) = self.pool {
            pool.release();
        }
        drop(&mut self.pipe);
    }
}

fn create_with(
    pipe: SocketPair,
    acquire: impl FnOnce() -> Option<&'static Pool>,
) -> *mut AsyncThreads {
    let mut threads = Box::new(AsyncThreads {
        task_num: 0,
        completed_bytes: Vec::new(),
        pipe,
        endpoint: None,
        pool: None,
    });
    // On any failure the handle drops its pipe, including a registered read end.
    if threads.pipe.master_end().is_none()
        || !threads
            .pipe
            .worker_event()
            .is_some_and(|read| read.add(crate::reactor::Events::READ))
    {
        log::set_last_error(SYSTEM_CALL_FAIL);
        return ptr::null_mut();
    }
    threads.endpoint = threads
        .pipe
        .master_end()
        .and_then(|write| Endpoint::new(write.fd()));
    let Some(endpoint) = threads.endpoint.as_ref() else {
        log::set_last_error(SYSTEM_CALL_FAIL);
        return ptr::null_mut();
    };
    let Some(pool) = acquire() else {
        log::set_last_error(SYSTEM_CALL_FAIL);
        return ptr::null_mut();
    };
    threads.pool = Some(pool);
    *lock(&DEFAULT_ENDPOINT) = Arc::downgrade(endpoint);
    on_destroy(destroyed);
    crate::reactor::swr_v1_event_set_exit_condition(
        crate::reactor::ExitCondition::AioTask,
        pending,
    );
    let address = ptr::from_mut(&mut *threads);
    set_thread_async_threads(address.cast());
    THREADS.set(Some(threads));
    address
}

/// The thread's pool, created first when it has none: null, with the last error
/// set, when that fails.
#[must_use]
pub fn ensure() -> *mut AsyncThreads {
    let threads = thread_async_threads().cast::<AsyncThreads>();
    if threads.is_null() { create() } else { threads }
}

/// Queue a copy of `request`, retaining its cancellation/result state for the
/// caller independently of completion transport ownership.
#[must_use]
pub fn dispatch(request: &AsyncEvent) -> Option<Dispatched> {
    // SAFETY: ensure returns this origin's live, serially accessed handle or null.
    // Queueing work does not yield or invoke a reactor callback.
    let threads = unsafe { ensure().as_mut() }?;
    let pool = threads.pool?;
    let mut fields = request.clone();
    fields.task_id = pool.task_id();
    fields.timestamp = microtime();
    let state = Dispatched::register(fields, threads.endpoint.as_ref()?)?;
    pool.dispatch(state.clone().into_worker());
    threads.task_num += 1;
    Some(state)
}

/// Upstream's `AsyncThreads::callback`, the pipe's reactor handler: completes every event
/// waiting on the pipe.
pub fn callback(reactor: Running<'_>, event: &mut Event) -> bool {
    let mut events = [0; 128 * size_of::<usize>()];
    let tokens = with_current(|threads| {
        let tokens = pool_complete(event.fd(), &mut threads.completed_bytes, &mut events)?;
        Some((tokens, threads.endpoint.clone()?, threads.pool?))
    });
    let Some(Some((tokens, endpoint, pool))) = tokens else {
        if crate::sys::errno() == libc::EPIPE {
            log::set_last_error(swoole_rs_error::ErrorCode::SW_ERROR_SOCKET_CLOSED as c_int);
        }
        log::sys_warning(
            c"AsyncThreads::callback",
            format_args!("read() aio events failed"),
        );
        reactor.with(|state| state.fields.running = false);
        return false;
    };
    // Completion callbacks may dispatch again or yield; release the handle's
    // mutable borrow before running any of them.
    for token in tokens {
        let token = usize::from_ne_bytes(*token);
        if token == 0 {
            endpoint.join_retired(pool);
        } else {
            endpoint.complete(token);
        }
    }
    true
}

/// `Co::stats()`'s AIO counts for this thread: events in flight, the pool's
/// workers and its queue; none when the thread has no async threads.
#[must_use]
pub fn stats() -> Option<(usize, usize, usize)> {
    with_current(|threads| {
        let (workers, queued) = threads
            .pool
            .map_or((0, 0), |pool| (pool.worker_num(), pool.queue_size()));
        (threads.task_num, workers, queued)
    })
}

/// Pool lifecycle counters, including previous runs in the same process.
#[must_use]
pub fn pool_activity() -> crate::ossupport::PoolActivity {
    with_current(|threads| threads.pool.map(Pool::activity))
        .flatten()
        .unwrap_or_default()
}

/// Workers available to take a queued task, or zero before the AIO pool starts.
#[must_use]
pub fn idle_worker_num() -> usize {
    with_current(|threads| threads.pool.map_or(0, Pool::idle_worker_num)).unwrap_or_default()
}

/// Retiring workers whose notices still need to be consumed by the reactor.
#[must_use]
pub fn pending_release_worker_num() -> usize {
    with_current(|threads| threads.pool.map_or(0, Pool::pending_release_worker_num))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no socket options on a socketpair")]
    fn failed_startup_unregisters_and_closes_both_pipe_ends() {
        // Its closed-descriptor checks need a private FD table: a parallel test may reopen
        // a closed number before fcntl sees it (#6078).
        if crate::utilities::isolated_process::run_in_child(
            "offload::threads::tests::failed_startup_unregisters_and_closes_both_pipe_ends",
        ) {
            return;
        }
        crate::register_upper_layer();
        for registration_fails in [true, false] {
            assert_eq!(crate::reactor::swoole_event_init(0), Ok(()));
            let pipe = unix_socket_for(FD_AIO, false, libc::SOCK_STREAM);
            let fds = pipe.socks;
            if registration_fails {
                assert!(
                    pipe.worker_event()
                        .unwrap()
                        .add(crate::reactor::Events::READ)
                );
            }
            assert!(
                create_with(pipe, || {
                    assert!(
                        !registration_fails,
                        "registration failure must not acquire a pool"
                    );
                    None
                })
                .is_null()
            );
            assert!(thread_async_threads().is_null());
            assert_eq!(stats(), None);
            assert_eq!(crate::reactor::event_api::swoole_event_num(), Some(0));
            assert!(crate::reactor::swoole_event_free());
            for fd in fds {
                assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);
                assert_eq!(crate::sys::errno(), libc::EBADF);
            }
        }
    }

    thread_local! {
        static COMPLETED: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    extern "C" fn record_completion(event: &AsyncEvent) {
        COMPLETED.with_borrow_mut(|done| done.push(event.object().addr()));
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no socket options on a socketpair")]
    fn concurrent_workers_deliver_each_completion_once() {
        crate::register_upper_layer();
        let mut pipe = unix_socket_for(FD_AIO, false, libc::SOCK_STREAM);
        let endpoint = Endpoint::new(pipe.master_end().unwrap().fd()).unwrap();
        std::thread::scope(|scope| {
            for worker in 0..4 {
                let endpoint = endpoint.clone();
                scope.spawn(move || {
                    for event in 0..16 {
                        let request = AsyncEvent::new(
                            ptr::without_provenance_mut(worker * 16 + event),
                            None,
                            Some(record_completion),
                        );
                        assert!(Dispatched::register(request, &endpoint).unwrap().send());
                    }
                });
            }
        });
        let mut pending = Vec::new();
        let mut completed = 0;
        while completed < 64 {
            let mut events = [0; 128 * size_of::<usize>()];
            let tokens =
                pool_complete(pipe.worker_end().unwrap().fd(), &mut pending, &mut events).unwrap();
            assert!(
                !tokens.is_empty(),
                "joined workers already wrote every token"
            );
            completed += tokens.len();
            for token in tokens {
                endpoint.complete(usize::from_ne_bytes(*token));
            }
        }
        let mut tokens = COMPLETED.take();
        tokens.sort_unstable();
        assert_eq!(tokens, (0..64).collect::<Vec<_>>());
        assert_eq!(pending, Vec::<u8>::new());
        drop(&mut pipe);
    }

    #[test]
    fn completion_writes_retry_interruptions_and_short_progress() {
        let token = 0x1234_usize.to_ne_bytes();
        let mut written = Vec::new();
        let mut interrupted = false;
        assert!(write_token(&token, |left| {
            if !interrupted {
                interrupted = true;
                crate::sys::set_errno(libc::EINTR);
                return None;
            }
            let n = left.len().min(2);
            written.extend_from_slice(&left[..n]);
            interrupted = false;
            Some(n)
        }));
        assert_eq!(written, token);
        for result in [Some(0), None] {
            let mut calls = 0;
            assert!(!write_token(&token, |_| {
                calls += 1;
                if calls == 1 {
                    Some(1)
                } else {
                    crate::sys::set_errno(libc::EIO);
                    result
                }
            }));
            assert_eq!(calls, 2, "failed writes do not transfer ownership");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no socket options on a socketpair")]
    fn completion_eof_stops_the_reactor_with_tasks_outstanding() {
        crate::register_upper_layer();
        assert_eq!(crate::reactor::swoole_event_init(0), Ok(()));
        let mut threads = Box::new(AsyncThreads {
            task_num: 1,
            completed_bytes: vec![1],
            pipe: unix_socket_for(FD_AIO, false, libc::SOCK_STREAM),
            endpoint: None,
            pool: None,
        });
        assert!(
            threads
                .pipe
                .worker_event()
                .unwrap()
                .add(crate::reactor::Events::READ)
        );
        crate::sys::shutdown(threads.pipe.master_end().unwrap().fd(), libc::SHUT_WR).unwrap();
        let mut event = Event::of(threads.pipe.worker_end().unwrap().fd(), 0, FD_AIO, None);
        set_thread_async_threads(ptr::from_mut(&mut *threads).cast());
        THREADS.set(Some(threads));
        on_destroy(destroyed);
        crate::reactor::event_api::swoole_event_set_running(true);
        let reactor = crate::reactor::event_api::running().unwrap();
        assert!(!callback(reactor, &mut event));
        assert!(!crate::reactor::event_api::swoole_event_is_running());
        assert_eq!(
            with_current(|threads| threads.task_num),
            Some(1),
            "no forged completion from EOF"
        );
        assert!(crate::reactor::swoole_event_free());
        assert!(thread_async_threads().is_null());
    }
}

#[cfg(test)]
#[path = "../../../../tests/modules/ossupport/aio_transport.rs"]
mod transport_tests;
