use super::*;
use std::sync::{Arc, Barrier, mpsc};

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
