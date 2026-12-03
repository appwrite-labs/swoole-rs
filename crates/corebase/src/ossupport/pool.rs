//! The async thread pool (upstream `swoole::async::ThreadPool`): one process-wide
//! pool shared by every reactor thread, its task queue, worker threads, growth
//! scheduling and idle retirement. Events are opaque native tokens; native code
//! runs them, writes them to the completion pipe and frees them.
use crate::CCast;
use libc::c_int;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Native callbacks, fixed when the shared pool is first created.
#[derive(Clone, Copy)]
pub struct PoolHooks {
    /// `swoole_thread_init(false)`, first thing on a worker thread.
    pub thread_init: extern "C" fn(),
    /// `swoole_thread_clean(false)`, last thing on a worker thread.
    pub thread_clean: extern "C" fn(),
    /// Runs a popped event's handler and sends it to its completion pipe.
    pub execute: extern "C" fn(event: usize),
    /// Releases a queued task without running its handler during shutdown.
    pub discard: extern "C" fn(event: usize),
    /// Whether the main thread was sent a notice to join idle worker `key`.
    pub retire: extern "C" fn(key: usize) -> bool,
    /// Thread creation failed (upstream's `std::system_error` notice).
    pub spawn_failed: extern "C" fn(),
}

/// Worker threads get the 8 MiB stack a default `std::thread` gets from glibc.
const STACK_SIZE: usize = 8 << 20;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Config {
    core: usize,
    workers: usize,
    wait: f64,
    idle: f64,
}

/// Upstream's `ThreadPool` constructor defaults: `SW_AIO_THREAD_NUM_MULTIPLE`,
/// `SW_AIO_TASK_MAX_WAIT_TIME` and `SW_AIO_THREAD_MAX_IDLE_TIME`.
fn config(cpu: usize, core: usize, workers: usize, wait: f64, idle: f64) -> Config {
    let core = if core == 0 { cpu } else { core.max(1) };
    Config {
        core,
        workers: if workers == 0 {
            cpu.wrapping_mul(8)
        } else {
            workers.max(core)
        },
        wait: if wait == 0.0 { 0.001 } else { wait },
        idle: if idle == 0.0 { 1.0 } else { idle },
    }
}

/// Workers needed beyond the idle threads, or one if the oldest task waited
/// past the threshold (upstream d513884e0).
fn demand(idle: usize, queued: usize, threshold: f64, age: f64) -> usize {
    if queued > idle {
        queued - idle
    } else {
        usize::from(queued != 0 && threshold > 0.0 && age > threshold)
    }
}

/// Non-core workers wait at least one microsecond before retiring.
fn idle_timeout(idle: f64) -> Duration {
    Duration::from_micros((idle * 1_000_000.0).c_cast::<u64>().max(1))
}

struct State {
    running: bool,
    queue: VecDeque<(usize, Instant)>,
}

/// Lifetime counters for the process-wide asynchronous worker pool.
#[derive(Clone, Copy, Default)]
pub struct PoolActivity {
    pub peak: usize,
    pub created: usize,
    pub released: usize,
    pub scale_ups: usize,
}

#[derive(Default)]
struct Workers {
    handles: HashMap<usize, JoinHandle<()>>,
    activity: PoolActivity,
}

pub struct Pool {
    config: Config,
    hooks: PoolHooks,
    state: Mutex<State>,
    ready: Condvar,
    waiting: AtomicUsize,
    closing: AtomicUsize,
    task_id: AtomicUsize,
    next_key: AtomicUsize,
    threads: Mutex<Workers>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pool {
    fn new(config: Config, hooks: PoolHooks) -> Self {
        Self {
            config,
            hooks,
            state: Mutex::new(State {
                running: false,
                queue: VecDeque::new(),
            }),
            ready: Condvar::new(),
            waiting: AtomicUsize::new(0),
            closing: AtomicUsize::new(0),
            task_id: AtomicUsize::new(0),
            next_key: AtomicUsize::new(0),
            threads: Mutex::default(),
        }
    }

    fn start(&'static self) -> bool {
        self.start_with(|pool| pool.spawn(true))
    }

    fn start_with(&'static self, mut spawn: impl FnMut(&'static Self) -> bool) -> bool {
        lock(&self.state).running = true;
        self.task_id.store(0, Ordering::Relaxed);
        for _ in 0..self.config.core {
            if !spawn(self) {
                self.shutdown();
                return false;
            }
        }
        true
    }

    fn shutdown(&self) {
        let pending = {
            let mut state = lock(&self.state);
            if !state.running {
                return;
            }
            state.running = false;
            std::mem::take(&mut state.queue)
        };
        for (event, _) in pending {
            (self.hooks.discard)(event);
        }
        self.ready.notify_all();
        let threads = std::mem::take(&mut lock(&self.threads).handles);
        // Workers never unwind: a panicking native hook aborts at the FFI edge.
        for (_, thread) in threads {
            drop(thread.join());
        }
        self.closing.store(0, Ordering::Release);
    }

    /// A new worker counts as idle from here, not from its first wait: it takes the
    /// next task, so a dispatch before it starts waiting must not grow the pool for it
    /// (upstream counts it only at its wait, so one task right after `start` can add a worker).
    fn spawn(&'static self, core: bool) -> bool {
        let key = self.next_key.fetch_add(1, Ordering::Relaxed);
        self.waiting.fetch_add(1, Ordering::SeqCst);
        // Registered under the lock, so a worker can never retire before it is known.
        let mut threads = lock(&self.threads);
        // The worker inherits a fully blocked mask (upstream's `ThreadPool::create_thread`).
        let spawned = crate::with_signals_blocked(|| {
            std::thread::Builder::new()
                .stack_size(STACK_SIZE)
                .spawn(move || self.work(core, key))
        });
        if let Ok(thread) = spawned {
            threads.handles.insert(key, thread);
            threads.activity.created += 1;
            threads.activity.peak = threads.activity.peak.max(threads.handles.len());
            true
        } else {
            self.waiting.fetch_sub(1, Ordering::SeqCst);
            (self.hooks.spawn_failed)();
            false
        }
    }

    fn schedule(&'static self, state: &State) {
        let age = state
            .queue
            .front()
            .map_or(0.0, |(_, queued)| queued.elapsed().as_secs_f64());
        let wanted = demand(
            self.waiting.load(Ordering::SeqCst),
            state.queue.len(),
            self.config.wait,
            age,
        );
        if wanted == 0 {
            return;
        }
        let mut threads = lock(&self.threads);
        let n = wanted.min(self.config.workers.saturating_sub(threads.handles.len()));
        threads.activity.scale_ups += usize::from(n > 0);
        drop(threads);
        for _ in 0..n {
            self.spawn(false);
        }
    }

    /// Queues an event token, grows the pool if needed and wakes one worker.
    /// The token stays valid until a worker hands it to `execute`.
    pub fn dispatch(&'static self, event: usize) {
        {
            let mut state = lock(&self.state);
            state.queue.push_back((event, Instant::now()));
            // After the push, so the queued task is counted; a task that arrives
            // while every worker is blocked would otherwise never grow the pool.
            self.schedule(&state);
        }
        self.ready.notify_one();
    }

    /// Withdraw this reactor's queued tokens before waiting for its running jobs.
    /// As [`Pool::shutdown`], the tokens leave the queue under its lock and the discard
    /// hook runs after it is released: other reactors' workers and dispatchers need it.
    pub(crate) fn discard_pending(&self, tokens: &[usize]) {
        let withdrawn: Vec<usize> = {
            let mut state = lock(&self.state);
            let (withdrawn, kept) = std::mem::take(&mut state.queue)
                .into_iter()
                .partition(|(token, _)| tokens.contains(token));
            state.queue = kept;
            withdrawn.into_iter().map(|(token, _)| token).collect()
        };
        for token in withdrawn {
            (self.hooks.discard)(token);
        }
    }

    fn work(&self, core: bool, key: usize) {
        (self.hooks.thread_init)();
        loop {
            let mut state = lock(&self.state);
            if !state.running {
                self.waiting.fetch_sub(1, Ordering::SeqCst);
                break;
            }
            let pending = |state: &mut State| state.queue.is_empty() && state.running;
            let timeout = if core || self.config.idle <= 0.0 {
                state = self
                    .ready
                    .wait_while(state, pending)
                    .unwrap_or_else(PoisonError::into_inner);
                false
            } else {
                let (guard, result) = self
                    .ready
                    .wait_timeout_while(state, idle_timeout(self.config.idle), pending)
                    .unwrap_or_else(PoisonError::into_inner);
                state = guard;
                result.timed_out()
            };
            self.waiting.fetch_sub(1, Ordering::SeqCst);
            let event = state.queue.pop_front();
            drop(state);
            if let Some((event, _)) = event {
                (self.hooks.execute)(event);
            } else if timeout
                && self
                    .closing
                    .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            {
                if (self.hooks.retire)(key) {
                    break;
                }
                self.closing.store(0, Ordering::Release);
            }
            self.waiting.fetch_add(1, Ordering::SeqCst);
        }
        (self.hooks.thread_clean)();
    }

    /// Joins a retired worker; false if it is not (or no longer) registered.
    pub fn join(&self, key: usize) -> bool {
        let mut threads = lock(&self.threads);
        let thread = threads.handles.remove(&key);
        threads.activity.released += usize::from(thread.is_some());
        drop(threads);
        let Some(thread) = thread else { return false };
        let joined = thread.join().is_ok();
        self.closing.store(0, Ordering::Release);
        joined
    }
}

/// The process-wide pool, created once and restarted after a full shutdown.
static SHARED: OnceLock<Pool> = OnceLock::new();
/// References held by reactor threads (upstream's `shared_ptr` use count); its
/// lock is upstream's `async_thread_lock`.
static REFS: Mutex<usize> = Mutex::new(0);

impl Pool {
    /// Takes a reference to the shared pool, creating it with this configuration
    /// and these hooks on first use and starting it if it is not running.
    /// None when a core worker could not start, after joining those already started.
    pub fn acquire(
        hooks: PoolHooks,
        cpu: usize,
        core: usize,
        workers: usize,
        wait: f64,
        idle: f64,
    ) -> Option<&'static Self> {
        let mut refs = lock(&REFS);
        let pool = SHARED.get_or_init(|| Self::new(config(cpu, core, workers, wait, idle), hooks));
        let running = lock(&pool.state).running;
        if !running && !pool.start() {
            return None;
        }
        *refs += 1;
        Some(pool)
    }

    /// Drops a reference `acquire` took; the last one shuts the pool down and
    /// joins every worker.
    pub fn release(&self) {
        let mut refs = lock(&REFS);
        *refs = refs.saturating_sub(1);
        if *refs == 0 {
            self.shutdown();
        }
    }

    /// The next task id; ids restart at zero whenever the pool starts.
    pub fn task_id(&self) -> usize {
        self.task_id.fetch_add(1, Ordering::Relaxed)
    }

    #[must_use]
    pub fn worker_num(&self) -> usize {
        lock(&self.threads).handles.len()
    }

    #[must_use]
    pub(crate) fn activity(&self) -> PoolActivity {
        lock(&self.threads).activity
    }

    #[must_use]
    pub(crate) fn idle_worker_num(&self) -> usize {
        self.waiting.load(Ordering::Acquire)
    }

    #[must_use]
    pub(crate) fn pending_release_worker_num(&self) -> usize {
        self.closing.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn queue_size(&self) -> usize {
        lock(&self.state).queue.len()
    }

    pub fn notify_one(&self) {
        self.ready.notify_one();
    }
}

/// Read completed tokens, keeping a trailing fragment for the next readiness event.
/// EOF and permanent errors fail; interruption retries and a drained nonblocking
/// pipe succeeds without completing anything.
#[inline(always)]
pub fn complete<'a>(
    fd: c_int,
    pending: &mut Vec<u8>,
    events: &'a mut [u8],
) -> Option<&'a [[u8; size_of::<usize>()]]> {
    complete_with(pending, events, |bytes| crate::sys::read(fd, bytes))
}

#[inline(always)]
fn complete_with<'a>(
    pending: &mut Vec<u8>,
    events: &'a mut [u8],
    mut read: impl FnMut(&mut [u8]) -> Option<usize>,
) -> Option<&'a [[u8; size_of::<usize>()]]> {
    const TOKEN: usize = size_of::<usize>();
    let held = pending.len();
    let (prefix, room) = events.split_at_mut_checked(held)?;
    if held != 0 {
        prefix.copy_from_slice(pending);
    }
    let count = loop {
        match read(room) {
            Some(0) => {
                crate::sys::set_errno(libc::EPIPE);
                return None;
            }
            Some(count) => break held + count,
            None if crate::sys::errno() == libc::EINTR => {}
            None if crate::sys::errno() == libc::EAGAIN => return Some(&[]),
            None => return None,
        }
    };
    let (tokens, rest) = events.get(..count)?.as_chunks::<TOKEN>();
    pending.clear();
    if !rest.is_empty() {
        pending.extend_from_slice(rest);
    }
    // Borrow only the caller's read buffer, so the reactor-state borrow ends
    // before callbacks run, without allocating or copying a completion batch.
    Some(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn completed(fd: c_int, pending: &mut Vec<u8>) -> Option<Vec<usize>> {
        let mut events = [0; 128 * size_of::<usize>()];
        super::complete(fd, pending, &mut events).map(|tokens| {
            tokens
                .iter()
                .map(|token| usize::from_ne_bytes(*token))
                .collect()
        })
    }

    // Each policy against the native expression it replaces (upstream v6.2.4),
    // over every combination of boundary values.
    const SIZES: [usize; 8] = [0, 1, 2, 8, 64, 128, 1024, usize::MAX];
    const TIMES: [f64; 7] = [-1., -0., 0.0005, 0.5, 1., 100., f64::INFINITY];
    #[test]
    fn pool_policy_matches_the_native_expressions() {
        for cpu in SIZES {
            for core in SIZES {
                for workers in SIZES {
                    for wait in TIMES {
                        for idle in TIMES {
                            let pool = config(cpu, core, workers, wait, idle);
                            let expected_core = if core == 0 { cpu } else { core.max(1) };
                            let expected_workers = if workers == 0 {
                                cpu.wrapping_mul(8)
                            } else {
                                expected_core.max(workers)
                            };
                            assert_eq!(
                                (pool.core, pool.workers),
                                (expected_core, expected_workers)
                            );
                            assert_eq!(
                                pool.wait.to_bits(),
                                if wait == 0. { 0.001_f64 } else { wait }.to_bits()
                            );
                            assert_eq!(
                                pool.idle.to_bits(),
                                if idle == 0. { 1_f64 } else { idle }.to_bits()
                            );
                        }
                    }
                }
            }
        }
        // ThreadPool::schedule.
        for idle in SIZES {
            for queued in SIZES {
                for threads in SIZES {
                    for workers in SIZES {
                        for threshold in TIMES {
                            for age in TIMES {
                                let mut expected = 0;
                                if threads < workers && queued != 0 {
                                    let insufficient = queued > idle;
                                    if insufficient || (threshold > 0. && age > threshold) {
                                        expected = if insufficient { queued - idle } else { 1 }
                                            .min(workers - threads);
                                    }
                                }
                                assert_eq!(
                                    demand(idle, queued, threshold, age)
                                        .min(workers.saturating_sub(threads)),
                                    expected
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn idle_timeout_truncates_to_microseconds() {
        assert_eq!(idle_timeout(0.000_000_5), Duration::from_micros(1));
        assert_eq!(idle_timeout(0.5), Duration::from_millis(500));
        assert_eq!(idle_timeout(1.900_000_5), Duration::from_millis(1900));
    }

    static EXECUTED: AtomicUsize = AtomicUsize::new(0);
    static SLOW: AtomicBool = AtomicBool::new(true);
    static RETIRED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    static PEAK: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn nothing() {}
    extern "C" fn discard_test(_event: usize) {}
    extern "C" fn execute(_event: usize) {
        if SLOW.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
        EXECUTED.fetch_add(1, Ordering::SeqCst);
    }
    extern "C" fn retire(key: usize) -> bool {
        lock(&RETIRED).push(key);
        true
    }
    pub(super) const HOOKS: PoolHooks = PoolHooks {
        thread_init: nothing,
        thread_clean: nothing,
        execute,
        discard: discard_test,
        retire,
        spawn_failed: nothing,
    };

    fn until(condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !condition() {
            assert!(Instant::now() < deadline, "condition not reached in time");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn startup_failure_joins_partial_workers_and_can_retry() {
        let storage = Box::into_raw(Box::new(Pool::new(config(1, 2, 2, 0.0, 0.0), HOOKS)));
        let pool: &'static Pool = unsafe { &*storage };
        for before_failure in [0, 1] {
            let mut started = 0;
            assert!(!pool.start_with(|pool| {
                if started == before_failure {
                    return false;
                }
                started += 1;
                pool.spawn(true)
            }));
            assert!(!lock(&pool.state).running);
            assert_eq!(pool.worker_num(), 0);
            assert_eq!(pool.idle_worker_num(), 0);
            assert_eq!(pool.queue_size(), 0);
        }
        assert!(pool.start());
        assert_eq!(pool.worker_num(), 2);
        pool.shutdown();
        assert_eq!(pool.idle_worker_num(), 0);
        // Every started worker has been joined, including the failed startup's.
        unsafe { drop(Box::from_raw(storage)) };
    }

    #[test]
    fn grows_to_the_cap_retires_idle_workers_and_restarts() {
        // Exercise backlog growth independently of the first task's age.
        let pool = Pool::acquire(HOOKS, 2, 1, 4, -1.0, 0.5).unwrap();
        assert_eq!(pool.worker_num(), 1, "core workers start eagerly");
        assert_eq!(pool.task_id(), 0, "task ids start at zero");
        pool.dispatch(0);
        assert_eq!(
            pool.worker_num(),
            1,
            "a core worker that has not reached its wait yet takes the first task"
        );
        for event in 1..40 {
            pool.dispatch(event);
            PEAK.fetch_max(pool.worker_num(), Ordering::SeqCst);
        }
        assert_eq!(
            PEAK.load(Ordering::SeqCst),
            4,
            "a backlog grows the pool to its cap"
        );
        until(|| EXECUTED.load(Ordering::SeqCst) == 40);
        // The main thread joins each worker whose retirement notice arrives.
        until(|| {
            let retired = std::mem::take(&mut *lock(&RETIRED));
            for key in retired {
                assert_eq!(pool.pending_release_worker_num(), 1);
                assert!(pool.join(key), "a retired worker is registered");
            }
            pool.worker_num() == 1
        });
        assert_eq!(pool.pending_release_worker_num(), 0);
        assert!(!pool.join(usize::MAX), "unknown workers are reported");
        let activity = pool.activity();
        assert_eq!(activity.created, 4);
        assert_eq!(activity.peak, 4);
        assert_eq!(activity.released, 3);
        assert!((1..=3).contains(&activity.scale_ups));
        assert_eq!(pool.queue_size(), 0, "the queue drains");

        // A second reference keeps the pool alive; the last one shuts it down.
        let second = Pool::acquire(HOOKS, 0, 0, 0, 0.0, 0.0).unwrap();
        pool.release();
        assert_eq!(second.worker_num(), 1, "another reference keeps it running");
        second.release();
        assert!(
            SHARED.get().is_some_and(|pool| pool.worker_num() == 0),
            "shutdown joins every worker"
        );

        // Reacquiring restarts the same pool, with its original configuration.
        SLOW.store(false, Ordering::SeqCst);
        let pool = Pool::acquire(HOOKS, 0, 0, 0, 0.0, 0.0).unwrap();
        assert_eq!(pool.task_id(), 0, "task ids restart");
        assert_eq!(pool.worker_num(), 1, "the original core size is kept");
        assert_eq!(
            pool.activity().created,
            5,
            "restart creates a new core worker"
        );
        pool.dispatch(99);
        until(|| EXECUTED.load(Ordering::SeqCst) == 41);
        pool.release();
    }

    #[test]
    fn completions_retain_every_split_token_and_report_eof() {
        use std::io::Write;
        use std::os::fd::AsRawFd;
        for split in 1..size_of::<usize>() {
            let (reader, mut writer) = std::os::unix::net::UnixStream::pair().unwrap();
            reader.set_nonblocking(true).unwrap();
            let tokens = [7_usize, 9, usize::MAX, 0x1234];
            let bytes: Vec<_> = tokens
                .iter()
                .flat_map(|token| token.to_ne_bytes())
                .collect();
            let mut pending = Vec::new();
            let boundary = size_of::<usize>() + split;
            writer.write_all(&bytes[..boundary]).unwrap();
            let mut result = completed(reader.as_raw_fd(), &mut pending).unwrap();
            assert_eq!(result, [7]);
            assert_eq!(pending, bytes[size_of::<usize>()..boundary]);
            assert_eq!(
                completed(reader.as_raw_fd(), &mut pending).unwrap().len(),
                0
            );
            writer.write_all(&bytes[boundary..]).unwrap();
            result.extend(completed(reader.as_raw_fd(), &mut pending).unwrap());
            assert_eq!(result, tokens, "each token exactly once and in order");
            assert_eq!(pending, Vec::<u8>::new());
            drop(writer);
            assert!(completed(reader.as_raw_fd(), &mut pending).is_none());
            assert_eq!(crate::sys::errno(), libc::EPIPE);
        }
        let mut pending = vec![1];
        assert!(completed(-1, &mut pending).is_none());
        assert_eq!(pending, [1], "failed reads preserve the fragment");
    }

    #[test]
    fn interrupted_completion_reads_keep_the_fragment() {
        let bytes = 0x1234_usize.to_ne_bytes();
        let mut pending = vec![bytes[0]];
        let mut attempts = 0;
        assert_eq!(
            complete_with(&mut pending, &mut [0; 128 * size_of::<usize>()], |room| {
                attempts += 1;
                if attempts == 1 {
                    crate::sys::set_errno(libc::EINTR);
                    None
                } else {
                    room[..bytes.len() - 1].copy_from_slice(&bytes[1..]);
                    Some(bytes.len() - 1)
                }
            })
            .map(|tokens| tokens
                .iter()
                .map(|token| usize::from_ne_bytes(*token))
                .collect::<Vec<_>>()),
            Some(vec![0x1234])
        );
        assert_eq!(attempts, 2);
        assert_eq!(pending, Vec::<u8>::new());
    }

    const NSIG: c_int = if cfg!(target_os = "linux") { 65 } else { 32 };
    static UNBLOCKED: AtomicBool = AtomicBool::new(false);
    static OBSERVED: AtomicUsize = AtomicUsize::new(0);
    static RAN: AtomicUsize = AtomicUsize::new(0);

    fn mask() -> libc::sigset_t {
        let mut mask = unsafe { std::mem::zeroed() };
        assert_eq!(
            unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &raw mut mask) },
            0
        );
        mask
    }
    /// The worker's inherited mask, before `swoole_thread_init` (native's `thread_init`)
    /// blocks signals itself.
    extern "C" fn observe() {
        let mask = mask();
        for signo in [libc::SIGCHLD, libc::SIGUSR1, libc::SIGTERM] {
            if unsafe { libc::sigismember(&raw const mask, signo) } != 1 {
                UNBLOCKED.store(true, Ordering::SeqCst);
            }
        }
        OBSERVED.fetch_add(1, Ordering::SeqCst);
    }
    extern "C" fn ran(_event: usize) {
        RAN.fetch_add(1, Ordering::SeqCst);
    }
    extern "C" fn kept(_key: usize) -> bool {
        false
    }

    /// core-tests/src/os/async.cpp `TEST(async, thread_starts_with_signals_blocked)`, each
    /// case in a new thread rather than a forked child (the mask and the flag are per
    /// thread), over a pool of its own, as the child's process had. The `thread_init` hook
    /// observes the worker's mask where upstream's `std_allocator.malloc` hook did.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no sigemptyset")]
    fn thread_starts_with_signals_blocked() {
        for already_blocked in [false, true] {
            std::thread::spawn(move || unsafe {
                let mut expected = std::mem::zeroed();
                libc::sigemptyset(&raw mut expected);
                libc::sigaddset(&raw mut expected, libc::SIGUSR1);
                assert_eq!(
                    libc::pthread_sigmask(
                        libc::SIG_SETMASK,
                        &raw const expected,
                        std::ptr::null_mut()
                    ),
                    0
                );
                if already_blocked {
                    crate::signal_block_all();
                }
                let expected = mask();
                UNBLOCKED.store(false, Ordering::SeqCst);
                OBSERVED.store(0, Ordering::SeqCst);
                let hooks = PoolHooks {
                    thread_init: observe,
                    retire: kept,
                    execute: ran,
                    ..HOOKS
                };
                // aio_core_worker_num = 1, aio_worker_num = 2.
                let storage = Box::into_raw(Box::new(Pool::new(config(1, 1, 2, 0.0, 0.0), hooks)));
                let pool: &'static Pool = &*storage;
                let before = RAN.load(Ordering::SeqCst);
                assert!(pool.start());
                pool.dispatch(0);
                until(|| RAN.load(Ordering::SeqCst) > before);
                pool.shutdown();
                // Shutdown joined every worker; none can retain the pool now.
                drop(Box::from_raw(storage));

                let context = format!("already_blocked={already_blocked}");
                assert!(!UNBLOCKED.load(Ordering::SeqCst), "{context}");
                assert!(OBSERVED.load(Ordering::SeqCst) > 0, "{context}");
                assert_eq!(crate::signal_blocking_all(), already_blocked, "{context}");
                let actual = mask();
                for signo in 1..NSIG {
                    assert_eq!(
                        libc::sigismember(&raw const expected, signo),
                        libc::sigismember(&raw const actual, signo),
                        "{context}"
                    );
                }
            })
            .join()
            .unwrap();
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/modules/ossupport/pool_shutdown.rs"]
mod shutdown_tests;
