use super::*;
use std::ptr;
use std::sync::{Arc, Barrier, atomic::AtomicPtr, mpsc};

struct Task {
    id: usize,
    started: mpsc::Sender<(usize, bool)>,
    gate: Option<Arc<Barrier>>,
}

extern "C" fn execute(token: usize) {
    let task = unsafe { Box::from_raw(token as *mut Task) };
    task.started.send((task.id, true)).unwrap();
    if let Some(gate) = &task.gate {
        gate.wait();
    }
}

extern "C" fn discard(token: usize) {
    let task = unsafe { Box::from_raw(token as *mut Task) };
    task.started.send((task.id, false)).unwrap();
}

struct Isolated(*mut Pool);

impl Isolated {
    fn new() -> Self {
        Self(Box::into_raw(Box::new(Pool::new(
            config(1, 1, 1, 0.0, 0.0),
            PoolHooks {
                execute,
                discard,
                ..tests::HOOKS
            },
        ))))
    }

    fn get(&self) -> &'static Pool {
        unsafe { &*self.0 }
    }
}

impl Drop for Isolated {
    fn drop(&mut self) {
        self.get().shutdown();
        unsafe { drop(Box::from_raw(self.0)) };
    }
}

fn task(id: usize, started: &mpsc::Sender<(usize, bool)>, gate: Option<Arc<Barrier>>) -> usize {
    Box::into_raw(Box::new(Task {
        id,
        started: started.clone(),
        gate,
    }))
    .expose_provenance()
}

#[test]
fn shutdown_discards_queued_tokens_before_restart() {
    let storage = Isolated::new();
    let pool = storage.get();
    let (started, outcomes) = mpsc::channel();
    let gate = Arc::new(Barrier::new(2));
    assert!(pool.start());
    pool.dispatch(task(0, &started, Some(gate.clone())));
    assert_eq!(
        outcomes.recv_timeout(Duration::from_secs(5)).unwrap(),
        (0, true)
    );
    pool.dispatch(task(1, &started, None));
    pool.dispatch(task(2, &started, None));
    let stopping = std::thread::spawn(move || pool.shutdown());
    assert_eq!(
        outcomes.recv_timeout(Duration::from_secs(5)).unwrap(),
        (1, false)
    );
    assert_eq!(
        outcomes.recv_timeout(Duration::from_secs(5)).unwrap(),
        (2, false)
    );
    gate.wait();
    stopping.join().unwrap();
    assert_eq!(pool.queue_size(), 0);
    assert!(pool.start());
    pool.dispatch(task(3, &started, None));
    assert_eq!(
        outcomes.recv_timeout(Duration::from_secs(5)).unwrap(),
        (3, true)
    );
    pool.shutdown();
    assert!(outcomes.try_recv().is_err(), "no stale work after restart");
}

#[test]
fn withdrawing_one_origins_queue_keeps_other_work() {
    let storage = Isolated::new();
    let pool = storage.get();
    let (started, outcomes) = mpsc::channel();
    let gate = Arc::new(Barrier::new(2));
    assert!(pool.start());
    pool.dispatch(task(0, &started, Some(gate.clone())));
    assert_eq!(
        outcomes.recv_timeout(Duration::from_secs(5)).unwrap(),
        (0, true)
    );
    let removed = task(1, &started, None);
    pool.dispatch(removed);
    pool.dispatch(task(2, &started, None));
    pool.discard_pending(&[removed]);
    assert_eq!(
        outcomes.recv_timeout(Duration::from_secs(5)).unwrap(),
        (1, false)
    );
    gate.wait();
    assert_eq!(
        outcomes.recv_timeout(Duration::from_secs(5)).unwrap(),
        (2, true)
    );
    pool.shutdown();
    assert!(outcomes.try_recv().is_err(), "every token consumed once");
}

/// The pool [`discard_probing`] checks the queue lock of.
static PROBED: AtomicPtr<Pool> = AtomicPtr::new(ptr::null_mut());

/// Reports, for the task, whether the probed pool's queue lock is free.
extern "C" fn discard_probing(token: usize) {
    let task = unsafe { Box::from_raw(token as *mut Task) };
    let pool = unsafe { &*PROBED.load(Ordering::Acquire) };
    let free = pool.state.try_lock().is_ok();
    task.started.send((task.id, free)).unwrap();
}

#[test]
fn selective_discard_runs_hooks_outside_the_queue_lock() {
    let raw = Box::into_raw(Box::new(Pool::new(
        config(1, 1, 1, 0.0, 0.0),
        PoolHooks {
            discard: discard_probing,
            ..tests::HOOKS
        },
    )));
    PROBED.store(raw, Ordering::Release);
    let pool = unsafe { &*raw };
    let (started, outcomes) = mpsc::channel();
    let tokens: Vec<usize> = (0..4).map(|id| task(id, &started, None)).collect();
    // Queued with no worker to take them.
    lock(&pool.state)
        .queue
        .extend(tokens.iter().map(|&token| (token, Instant::now())));
    pool.discard_pending(&[tokens[2], tokens[0]]);
    assert_eq!(outcomes.try_recv(), Ok((0, true)), "queue order, lock free");
    assert_eq!(outcomes.try_recv(), Ok((2, true)), "queue order, lock free");
    let left: Vec<usize> = lock(&pool.state)
        .queue
        .iter()
        .map(|&(token, _)| token)
        .collect();
    assert_eq!(left, [tokens[1], tokens[3]], "the rest stays, in order");
    pool.discard_pending(&left);
    assert_eq!(outcomes.try_recv(), Ok((1, true)), "each token once");
    assert_eq!(outcomes.try_recv(), Ok((3, true)), "each token once");
    assert!(outcomes.try_recv().is_err(), "every token consumed once");
    // Through the allocation's own pointer: `pool` only reads it.
    unsafe { drop(Box::from_raw(raw)) };
}
