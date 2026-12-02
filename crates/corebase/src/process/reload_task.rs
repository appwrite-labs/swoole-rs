//! A pool reload in progress (upstream `swoole::ReloadTask`), owned in Rust behind
//! an opaque handle: the snapshot of the workers to restart (pid -> worker record)
//! and the queue that restarts them one at a time. The manager loops
//! (`ProcessPool::wait`, `Manager::wait`) drive it; native code arms the timeout
//! timer, which the task owns and deletes when it goes.

use std::collections::{HashMap, VecDeque};
use std::ffi::c_int;

use crate::process::armed_timer::ArmedTimer;
use crate::process::worker_record::Worker;

/// `warn(kind, pid, worker_id)`, called with `errno` still set by a failed `kill`.
pub type Warn = fn(kind: KillWarning, pid: c_int, worker_id: u32);

/// What a reload's kill reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillWarning {
    /// `kill_all` could not signal a worker with this signal (a system warning).
    KillAllFailed(c_int),
    /// `kill_all` sent SIGKILL to a worker.
    ForceKill,
    /// The timeout could not signal the current worker.
    TimeoutFailed,
    /// `kill_one` could not signal a worker with this signal (a system warning).
    KillOneFailed(c_int),
}

pub struct ReloadTask {
    workers: HashMap<c_int, u32>,
    kill_queue: VecDeque<c_int>,
    current: Option<c_int>,
    arm: Option<Box<dyn Fn() -> Option<ArmedTimer>>>,
    timer: Option<ArmedTimer>,
    kill: fn(c_int, c_int) -> Result<(), c_int>,
}

impl Default for ReloadTask {
    fn default() -> Self {
        Self {
            workers: HashMap::new(),
            kill_queue: VecDeque::new(),
            current: None,
            arm: None,
            timer: None,
            kill,
        }
    }
}

/// What a failed `kill` means for the reload: the process is already gone
/// (`ESRCH`/`ECHILD`), so forget it, or anything else, which is reported.
fn already_gone(error: c_int) -> bool {
    error == libc::ESRCH || error == libc::ECHILD
}

/// `kill(pid, signo)`: `Ok` or the `errno` it failed with.
fn kill(pid: c_int, signo: c_int) -> Result<(), c_int> {
    crate::process::os::kill(pid, signo).map_err(|error| error.raw_os_error().unwrap_or(0))
}

impl ReloadTask {
    pub(crate) fn add(&mut self, pid: c_int, worker_id: u32) {
        if pid <= 0 {
            crate::log::warning(
                c"ReloadTask::add_workers",
                format_args!("skip invalid worker(pid={pid}, id={worker_id}) for reload"),
            );
            return;
        }
        self.workers.insert(pid, worker_id);
        self.kill_queue.push_back(pid);
    }

    /// Drop `pid` from the snapshot once it has exited. Returns whether it was there.
    pub fn remove(&mut self, pid: c_int) -> bool {
        if self.current == Some(pid) {
            self.current = None;
            self.timer = None;
        }
        self.workers.remove(&pid).is_some()
    }

    /// Whether every snapshot worker has exited.
    pub(crate) fn completed(&self) -> bool {
        self.workers.is_empty()
    }

    /// Snapshot `workers` and queue them to restart.
    pub fn add_workers(&mut self, workers: &[Worker<'_>]) {
        for worker in workers {
            self.add(worker.pid(), worker.id());
        }
    }

    /// Configure the timeout that starts when a worker is signalled.
    pub(crate) fn configure_timeout(&mut self, arm: impl Fn() -> Option<ArmedTimer> + 'static) {
        self.arm = Some(Box::new(arm));
    }

    /// The sequential reload expires only its current worker. An asynchronous
    /// bulk reload signalled every worker still in the snapshot.
    pub fn timeout(&mut self, warn: Warn) {
        if let Some(pid) = self.current {
            if let Some(&id) = self.workers.get(&pid) {
                match (self.kill)(pid, libc::SIGKILL) {
                    Ok(()) => warn(KillWarning::ForceKill, pid, id),
                    Err(error) if already_gone(error) => {}
                    Err(_) => warn(KillWarning::TimeoutFailed, pid, id),
                }
            }
        } else {
            self.kill_all(libc::SIGKILL, warn);
        }
    }

    /// Signal every worker still in the snapshot, forgetting those already gone, then drop
    /// the queue.
    pub fn kill_all(&mut self, signo: c_int, warn: Warn) {
        let kill = self.kill;
        self.workers.retain(|&pid, &mut id| {
            match kill(pid, signo) {
                Err(error) if already_gone(error) => return false,
                Err(_) => warn(KillWarning::KillAllFailed(signo), pid, id),
                Ok(()) if signo == libc::SIGKILL => warn(KillWarning::ForceKill, pid, id),
                Ok(()) => {}
            }
            true
        });
        self.kill_queue.clear();
        if signo == libc::SIGTERM {
            self.timer = self.arm.as_ref().and_then(|arm| arm());
        }
    }

    /// Signal the next queued worker still in the snapshot; workers that are already
    /// gone leave the snapshot and the next one is tried.
    pub(crate) fn kill_one(&mut self, signo: c_int, warn: Warn) {
        if self.current.is_some() {
            return;
        }
        while let Some(pid) = self.kill_queue.pop_front() {
            let Some(&id) = self.workers.get(&pid) else {
                continue;
            };
            match (self.kill)(pid, signo) {
                Err(error) if already_gone(error) => {
                    self.workers.remove(&pid);
                    continue;
                }
                Err(_) => warn(KillWarning::KillOneFailed(signo), pid, id),
                Ok(()) => {}
            }
            self.current = Some(pid);
            self.timer = self.arm.as_ref().and_then(|arm| arm());
            break;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Pids below [`GONE`] are not ours to signal (EPERM); pids from [`GONE`] up to
    /// [`LIVE`] have exited (ESRCH); pids from [`LIVE`] up are running.
    pub(crate) const GONE: c_int = 500;
    pub(crate) const LIVE: c_int = 1000;

    thread_local! {
        static WARNED: RefCell<Vec<(KillWarning, c_int, u32)>> = const { RefCell::new(Vec::new()) };
        static SIGNALLED: RefCell<Vec<(c_int, c_int)>> = const { RefCell::new(Vec::new()) };
    }

    fn fake_kill(pid: c_int, signo: c_int) -> Result<(), c_int> {
        if pid >= LIVE {
            SIGNALLED.with(|s| s.borrow_mut().push((pid, signo)));
            Ok(())
        } else if pid >= GONE {
            Err(libc::ESRCH)
        } else {
            Err(libc::EPERM)
        }
    }

    /// A reload task whose kills are simulated (see [`GONE`] and [`LIVE`]).
    pub(crate) fn task() -> ReloadTask {
        ReloadTask {
            kill: fake_kill,
            ..ReloadTask::default()
        }
    }

    fn record(kind: KillWarning, pid: c_int, id: u32) {
        WARNED.with(|w| w.borrow_mut().push((kind, pid, id)));
    }

    fn warned() -> Vec<(KillWarning, c_int, u32)> {
        WARNED.with(RefCell::take)
    }

    fn signalled() -> Vec<(c_int, c_int)> {
        SIGNALLED.with(RefCell::take)
    }

    #[test]
    fn kill_one_signals_the_next_live_worker_and_drops_gone_ones() {
        let mut task = task();
        task.add(GONE, 1);
        task.add(LIVE, 2);
        task.kill_one(libc::SIGTERM, record);
        assert_eq!(warned(), vec![]);
        assert_eq!(signalled(), vec![(LIVE, libc::SIGTERM)]);
        assert!(!task.workers.contains_key(&GONE));
        assert!(task.workers.contains_key(&LIVE));
        assert!(task.kill_queue.is_empty());
    }

    #[test]
    fn kill_one_stops_after_one_signal() {
        let mut task = task();
        task.add(LIVE, 1);
        task.add(LIVE + 1, 2);
        task.kill_one(libc::SIGTERM, record);
        assert_eq!(signalled(), vec![(LIVE, libc::SIGTERM)]);
        assert_eq!(task.kill_queue, VecDeque::from([LIVE + 1]));
    }

    #[test]
    fn timeout_only_kills_the_current_worker_until_it_is_reaped() {
        let mut task = task();
        task.add(LIVE, 0);
        task.add(LIVE + 1, 1);
        task.kill_one(libc::SIGTERM, record);
        task.kill_one(libc::SIGTERM, record);
        task.timeout(record);
        assert_eq!(signalled(), [(LIVE, libc::SIGTERM), (LIVE, libc::SIGKILL)]);
        assert_eq!(warned(), [(KillWarning::ForceKill, LIVE, 0)]);
        assert!(task.remove(LIVE));
        task.kill_one(libc::SIGTERM, record);
        assert_eq!(signalled(), [(LIVE + 1, libc::SIGTERM)]);
    }

    #[test]
    fn kill_one_skips_removed_workers() {
        let mut task = task();
        task.add(LIVE, 1);
        task.add(LIVE + 1, 2);
        task.workers.remove(&LIVE);
        task.kill_one(libc::SIGTERM, record);
        assert_eq!(warned(), vec![]);
        assert_eq!(signalled(), vec![(LIVE + 1, libc::SIGTERM)]);
    }

    #[test]
    fn kill_all_reports_force_kills_and_clears_the_queue() {
        let mut task = task();
        task.add(LIVE, 7);
        task.add(GONE, 8);
        task.add(1, 9);
        task.kill_all(libc::SIGKILL, record);
        let mut reported = warned();
        reported.sort_by_key(|&(_, pid, _)| pid);
        assert_eq!(
            reported,
            vec![
                (KillWarning::KillAllFailed(libc::SIGKILL), 1, 9),
                (KillWarning::ForceKill, LIVE, 7)
            ]
        );
        assert!(task.kill_queue.is_empty());
        // A worker already gone (ESRCH) leaves the snapshot, as upstream's erase (#6056);
        // one the kill failed on otherwise stays until it is reaped.
        assert_eq!(
            task.workers
                .keys()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
            [1, LIVE].into()
        );
        assert!(task.remove(LIVE) && task.remove(1) && task.completed());
    }

    #[test]
    fn a_worker_without_a_pid_is_skipped_with_upstreams_warning() {
        crate::process::methods::tests::install();
        let mut task = task();
        task.add(0, 4);
        assert!(task.completed() && task.kill_queue.is_empty());
        let skipped = crate::process::methods::tests::logged("ReloadTask::add_workers");
        assert_eq!(
            skipped
                .iter()
                .map(|entry| (entry.0, entry.3.as_str()))
                .collect::<Vec<_>>(),
            [(1, "skip invalid worker(pid=0, id=4) for reload")],
            "a plain warning (#6058)"
        );
    }

    #[test]
    fn kill_failures_other_than_gone_are_reported() {
        let mut task = task();
        task.add(1, 3);
        task.kill_all(libc::SIGTERM, record);
        assert_eq!(
            warned(),
            vec![(KillWarning::KillAllFailed(libc::SIGTERM), 1, 3)]
        );
        task.add(1, 3);
        task.kill_one(libc::SIGTERM, record);
        assert_eq!(
            warned(),
            vec![(KillWarning::KillOneFailed(libc::SIGTERM), 1, 3)]
        );
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no kill")]
    fn the_real_kill_reports_errno() {
        let me = crate::process::os::getpid();
        assert_eq!(kill(me, 0), Ok(()));
        assert_eq!(kill(c_int::MAX, 0), Err(libc::ESRCH));
    }

    #[test]
    fn snapshot_remove_complete_and_timer() {
        let mut records = [
            crate::process::worker_record::WorkerRecord::empty(),
            crate::process::worker_record::WorkerRecord::empty(),
        ];
        for (index, record) in records.iter_mut().enumerate() {
            record.set_pid(100 + c_int::try_from(index).unwrap());
            record.set_id(u32::try_from(index).unwrap());
        }
        let mut task = ReloadTask::default();
        task.add_workers(&records.each_ref().map(Worker::from));
        assert!(!task.completed());
        assert!(task.remove(100));
        assert!(!task.remove(100));
        assert!(task.remove(101));
        assert!(task.completed());
        task.timer = Some(ArmedTimer::new(
            1,
            9,
            crate::process::armed_timer::tests::record,
        ));
        drop(task);
        assert_eq!(crate::process::armed_timer::tests::cancelled(), [9]);
    }
}
