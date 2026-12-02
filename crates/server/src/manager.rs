//! The server's manager (upstream's `src/server/manager.cc`): it forks the workers,
//! reaps and restarts them, runs reloads and stops them all on shutdown. The
//! manager's state and the reload it starts are here; forking, reaping and the
//! signals are in `native`.
use core::cell::Cell;
use core::ffi::c_int;
use core::ops::Range;
use swoole_rs_corebase::CellExt;

pub mod native;

/// What upstream's `struct Manager` held: the requested reloads, and the pids
/// SIGALRM kills once `max_wait_time` runs out on shutdown. The server's
/// configuration holds it; signal handlers reach it there while the manager runs,
/// so every field is a cell.
#[derive(Default)]
pub(crate) struct Manager {
    /// Whether `wait` runs the manager in this process.
    running: Cell<bool>,
    reload_all_workers: Cell<bool>,
    reload_task_workers: Cell<bool>,
    timed_out: Cell<bool>,
    kill_workers: Cell<Vec<c_int>>,
}

/// The reload the manager starts next.
#[derive(Debug, PartialEq, Eq)]
enum Reload {
    None,
    /// Every worker.
    All,
    /// The task workers.
    Tasks,
    /// The task workers, of which there are none.
    NoTaskWorkers,
}

impl Manager {
    /// `wait` runs the manager in this process from here.
    fn enter(&self) {
        self.running.set(true);
    }

    /// `wait` has returned: signals and reloads no longer reach the manager.
    fn leave(&self) {
        self.running.set(false);
    }

    /// The manager, while `wait` runs it in this process.
    fn live(&self) -> Option<&Self> {
        self.running.get().then_some(self)
    }

    /// `Server::reload`'s request, which the manager's next round starts.
    fn request(&self, all: bool) {
        if all {
            self.reload_all_workers.set(true);
        } else {
            self.reload_task_workers.set(true);
        }
    }

    /// Arms SIGALRM's force kill of `pids`, the children shutdown waits for.
    fn arm_kill(&self, mut pids: Vec<c_int>) {
        pids.retain(|&pid| pid > 0);
        self.kill_workers.set(pids);
    }

    /// SIGALRM interrupts blocking shutdown waits. Signal the snapshot without
    /// allocating or logging inside the handler; wait reports the timeout.
    fn force_shutdown(&self, mut kill: impl FnMut(c_int)) {
        self.kill_workers.with_taken(|pids| {
            if !pids.is_empty() {
                self.timed_out.set(true);
                pids.iter().copied().for_each(&mut kill);
            }
        });
    }

    /// Disarm the worker snapshot and report whether the alarm fired.
    fn finish_shutdown(&self) -> bool {
        self.kill_workers.take();
        self.timed_out.replace(false)
    }

    /// Takes the pending request: every worker's first, then the task workers'.
    fn take_reload(&self, task_workers: u32) -> Reload {
        if self.reload_all_workers.replace(false) {
            Reload::All
        } else if !self.reload_task_workers.replace(false) {
            Reload::None
        } else if task_workers == 0 {
            Reload::NoTaskWorkers
        } else {
            Reload::Tasks
        }
    }
}

/// `serv->get_worker(id)`'s ids of the event workers, or of the task workers, which
/// it numbers after them.
fn worker_ids(events: bool, worker_num: u32, task_worker_num: u32) -> Range<u32> {
    if events {
        0..worker_num
    } else {
        worker_num..worker_num.saturating_add(task_worker_num)
    }
}

/// A `WorkerStopMessage`'s pid and worker id, from a stop message's payload.
fn stop_message(data: &[u8]) -> Option<(libc::pid_t, u16)> {
    // The native message includes two bytes of trailing alignment.
    let data = data.first_chunk::<8>()?;
    let pid = i32::from_ne_bytes(*data.first_chunk()?);
    let id = u16::from_ne_bytes(*data.get(4..)?.first_chunk()?);
    (pid > 0).then_some((pid, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reloads_start_from_the_managers_requests() {
        let manager = Manager::default();
        manager.request(true);
        assert_eq!(manager.take_reload(1), Reload::All);
        assert_eq!(manager.take_reload(1), Reload::None);
        manager.request(false);
        assert_eq!(manager.take_reload(1), Reload::Tasks);
        manager.request(false);
        assert_eq!(manager.take_reload(0), Reload::NoTaskWorkers);
        // Every worker's request first; the task workers' waits for the next round.
        manager.request(false);
        manager.request(true);
        assert_eq!(manager.take_reload(1), Reload::All);
        assert_eq!(manager.take_reload(1), Reload::Tasks);
    }

    #[test]
    fn the_manager_is_reached_only_while_it_runs() {
        let config = crate::config::ServerConfig::default();
        assert!(config.manager.live().is_none());
        config.manager.enter();
        assert!(config.manager.live().is_some());
        config.manager.leave();
        assert!(config.manager.live().is_none());
    }

    #[test]
    fn sigalrm_kills_only_once_shutdown_arms_it() {
        let manager = Manager::default();
        manager.force_shutdown(|_| panic!("unarmed alarm"));
        assert!(!manager.timed_out.get());
        let mut killed = Vec::new();
        manager.arm_kill(vec![10, 0, -1, 11]);
        manager.force_shutdown(|pid| killed.push(pid));
        assert_eq!(killed, [10, 11]);
        assert!(manager.timed_out.get());
    }

    #[test]
    fn task_workers_are_numbered_after_the_event_workers() {
        assert_eq!(worker_ids(true, 2, 3), 0..2);
        assert_eq!(worker_ids(false, 2, 3), 2..5);
    }

    #[test]
    fn a_stop_message_names_the_worker_to_replace() {
        let mut data = [0u8; 16];
        data[..4].copy_from_slice(&4242i32.to_ne_bytes());
        data[4..6].copy_from_slice(&3u16.to_ne_bytes());
        assert_eq!(stop_message(&data), Some((4242, 3)));
        assert_eq!(stop_message(&data[..7]), None);
        assert_eq!(stop_message(&[0; 8]), None);
    }
}
