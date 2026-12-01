// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/os/async_thread.cc (Swoole contributors).
//! `AsyncThreads`, a reactor thread's handle on crates/corebase/src/ossupport's shared pool, and
//! the dispatcher used by coroutine offload and DNS lookups. The pool runs an event
//! on a worker and writes its address to the completion pipe; the reactor reads it
//! back and runs its callback. Each pool copy of an event holds a reference to its
//! request record. The ossupport patch deletes `src/os/async_thread.cc`.
use crate::offload::{AsyncEvent, Dispatched};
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
use std::ffi::c_int;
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
    events: Vec<(usize, Dispatched)>,
    active: usize,
    closed: bool,
}

/// The origin owns pending events until completion or teardown. Workers own a
/// descriptor reference, never a pointer into the origin's socket records.
struct Endpoint {
    stream: UnixStream,
    writer: Mutex<()>,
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
            pending: Mutex::new(Pending::default()),
            idle: Condvar::new(),
        }))
    }

    fn finished(&self) {
        let mut pending = lock(&self.pending);
        pending.active -= 1;
        self.idle.notify_all();
    }

    /// Claims a completion before invoking a callback that may dispatch or yield.
    fn complete(token: usize) {
        let event = HeapEvent::of_token(token);
        let endpoint = &event.job().endpoint;
        let mut pending = lock(&endpoint.pending);
        if let Some(index) = pending.events.iter().position(|(held, _)| *held == token) {
            pending.events.swap_remove(index);
        }
        core::mem::drop(pending);
        let event_ref = event.job().event.snapshot();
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
                .map(|(token, event)| {
                    event.cancel();
                    *token
                })
                .collect::<Vec<_>>()
        };
        // Wake writers before waiting: a full completion pipe needs no reader.
        _ = self.stream.shutdown(Shutdown::Both);
        if let Some(pool) = pool {
            pool.discard_pending(&tokens);
        }
        let pending = lock(&self.pending);
        let mut pending = self
            .idle
            .wait_while(pending, |pending| pending.active != 0)
            .unwrap_or_else(PoisonError::into_inner);
        let events = std::mem::take(&mut pending.events);
        core::mem::drop(pending);
        for (token, _) in events {
            core::mem::drop(HeapEvent::of_token(token));
        }
    }
}

struct Job {
    event: Dispatched,
    endpoint: Arc<Endpoint>,
}

/// The token borrows an event registered on its endpoint until the reactor claims
/// completion. Failed sends leave that ownership on the endpoint for teardown.
struct HeapEvent(*mut Job);

impl HeapEvent {
    fn new(event: AsyncEvent, endpoint: &Arc<Endpoint>) -> Option<Self> {
        let mut pending = lock(&endpoint.pending);
        if pending.closed {
            return None;
        }
        let event = Dispatched::new(event);
        let token = Box::into_raw(Box::new(Job {
            event: event.clone(),
            endpoint: endpoint.clone(),
        }));
        pending.events.push((token.expose_provenance(), event));
        pending.active += 1;
        Some(Self(token))
    }

    fn of_token(token: usize) -> Self {
        Self(ptr::with_exposed_provenance_mut(token))
    }

    fn into_raw(self) -> *mut Job {
        core::mem::ManuallyDrop::new(self).0
    }

    fn job(&self) -> &Job {
        // SAFETY: registered tokens remain live until completion or after all
        // workers using this endpoint have stopped during origin teardown.
        unsafe { &*self.0 }
    }

    fn send(self) -> bool {
        let endpoint = self.job().endpoint.clone();
        let token = self.0.expose_provenance().to_ne_bytes();
        // Serialize fragments per endpoint; no other reactor shares this lock.
        let _guard = lock(&endpoint.writer);
        let sent = write_token(&token, |bytes| (&endpoint.stream).write(bytes).ok());
        if !sent {
            let error = crate::sys::errno();
            _ = endpoint.stream.shutdown(Shutdown::Write);
            crate::sys::set_errno(error);
            log::sys_warning(
                c"ThreadPool::main_func",
                format_args!("sendto swoole_aio_pipe_write failed"),
            );
        }
        // The reactor or its endpoint owns this even when the transport failed.
        _ = self.into_raw();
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

impl Drop for HeapEvent {
    fn drop(&mut self) {
        // SAFETY: the copy this owns, which nothing reaches any more; its reference to
        // the request goes with it.
        core::mem::drop(unsafe { Box::from_raw(self.0) });
    }
}

/// The pool's worker: runs the event's handler over a copy unless it has none or
/// was canceled, then sends the event back with the copy's result.
extern "C" fn execute(token: usize) {
    let event = HeapEvent::of_token(token);
    let state = event.job().event.clone();
    let mut job = state.snapshot();
    match job.handler {
        None => job.set_result(-1, AIO_BAD_REQUEST),
        Some(_) if job.canceled.load(Relaxed) != 0 => job.set_result(-1, AIO_CANCELED),
        Some(handler) => handler(&mut job),
    }
    state.with(|event| event.publish(job.result()));
    core::mem::drop(job);
    core::mem::drop(state);
    event.send();
}

extern "C" fn discard(token: usize) {
    let event = HeapEvent::of_token(token);
    let endpoint = event.job().endpoint.clone();
    event.job().event.cancel();
    _ = event.into_raw();
    endpoint.finished();
}

/// A retirement notice, back on the reactor thread: joins the idle worker.
extern "C" fn release_callback(event: &AsyncEvent) {
    // The notice's object is the worker's key.
    let key = event.object.addr();
    // The reactor thread's handle owns the pipe the notice came on.
    with_current(|threads| {
        if !threads.pool.is_some_and(|pool| pool.join(key)) {
            log::warning(
                c"ThreadPool::release_thread",
                format_args!("AIO thread#{key} is missing"),
            );
        }
        // Balances `complete`'s decrement: the notice was never dispatched.
        threads.task_num += 1;
    });
}

/// Asks the main thread to join idle worker `key`.
extern "C" fn retire(key: usize) -> bool {
    let Some(endpoint) = lock(&DEFAULT_ENDPOINT).upgrade() else {
        return false;
    };
    let notice = AsyncEvent::new(
        ptr::without_provenance_mut(key),
        None,
        Some(release_callback),
    );
    HeapEvent::new(notice, &endpoint).is_some_and(HeapEvent::send)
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
    if ensure().is_null() {
        return None;
    }
    let mut fields = request.clone();
    with_current(|threads| {
        let pool = threads.pool?;
        fields.task_id = pool.task_id();
        fields.timestamp = microtime();
        let event = HeapEvent::new(fields, threads.endpoint.as_ref()?)?;
        let state = event.job().event.clone();
        pool.dispatch(event.into_raw().expose_provenance());
        threads.task_num += 1;
        Some(state)
    })
    .flatten()
}

/// Upstream's `AsyncThreads::callback`, the pipe's reactor handler: completes every event
/// waiting on the pipe.
pub fn callback(reactor: Running<'_>, event: &mut Event) -> bool {
    let mut events = [0; 128 * size_of::<usize>()];
    let tokens = with_current(|threads| {
        pool_complete(event.fd(), &mut threads.completed_bytes, &mut events)
    });
    let Some(Some(tokens)) = tokens else {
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
        Endpoint::complete(usize::from_ne_bytes(*token));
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
                        assert!(HeapEvent::new(request, &endpoint).unwrap().send());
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
                Endpoint::complete(usize::from_ne_bytes(*token));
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
