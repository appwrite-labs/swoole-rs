//! `Server::task` and the blocking `Server::task_sync` pair (one task, or a
//! `MultiTask` gathered through a temporary file): the task counters, dispatch
//! and rollback, waiting on the worker's notify pipe for the matching result or
//! for every result, and walking the result file. The server lends its task pool,
//! notify pipe and lock through [`TaskHost`], and `taskWaitMulti` its tasks through
//! [`MultiTask`]. The dispatch and the pipe's waits can reach PHP (a blocking
//! write or wait dispatches signals), so they run inside the bailout trap
//! ([`crate::process::pool`]); a bailout returns [`Bailed`] for the caller to re-raise.
use std::ffi::{CStr, c_int};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use crate::buffer::string::StringBuffer;
use crate::log::{self, set_last_error};
use crate::ossupport::file_get_contents;
use crate::{DataHead, ServerEvent, task_tmpfile};

use crate::constants::SW_IPC_MAX_SIZE;
pub use crate::process::pool::Bailed;
use crate::process::pool::trapped;
use crate::process::task_file::{Packed, TASK_TMP_PATH_SIZE, TaskBuffer, errno, make_tmpfile};

/// `swoole::DataHead`: `fd` (the task id) at 0, `len` at 16.
const HEAD: usize = 40;
const HEAD_LEN: usize = 16;
/// `sizeof(EventData)`.
const EVENT_SIZE: usize = SW_IPC_MAX_SIZE as usize;
/// `SW_TASK_WAITALL`.
const TASK_WAITALL: u16 = crate::constants::TaskFlag::SW_TASK_WAITALL.bits();
/// `SW_ERROR_TASK_DISPATCH_FAIL`.
const ERROR_TASK_DISPATCH_FAIL: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_TASK_DISPATCH_FAIL as c_int;

/// What a task call borrows of the server.
pub trait TaskHost {
    /// `get_task_worker_pool()->dispatch_sync` (`blocking`) or `dispatch` of the
    /// packed `task` to `worker`, else one the pool schedules: true when sent.
    fn dispatch(&mut self, task: Packed<'_>, worker: Option<u32>, blocking: bool) -> bool;
    /// This worker's notify pipe: `clean()`.
    fn pipe_clean(&mut self);
    /// This worker's notify pipe: `set_timeout(timeout)`.
    fn set_timeout(&mut self, timeout: f64);
    /// This worker's notify pipe: `read` of one notification, the bytes read or None.
    fn read_notify(&mut self) -> Option<usize>;
    /// This worker's lock: `lock()` (`on`) or `unlock()`.
    fn lock(&mut self, on: bool);
}

/// `Server::MultiTask`: tasks packed, and their results unpacked, by index.
pub trait MultiTask {
    fn count(&self) -> u16;
    /// Packs task `index` into `event`: its id, or `None` when it failed.
    ///
    /// # Errors
    /// PHP bailed out (a user `__serialize`).
    fn pack(&mut self, index: u16, event: &mut TaskBuffer) -> Result<Option<i64>, Bailed>;
    /// Task `index`'s result, a packed `EventData`.
    ///
    /// # Errors
    /// PHP bailed out (a user `__unserialize`).
    fn unpack(&mut self, index: u16, result: Packed<'_>) -> Result<(), Bailed>;
    /// Task `index` was not dispatched.
    fn fail(&mut self, index: u16);
}

/// The server's task state.
pub struct Tasks<'a, H> {
    pub host: H,
    /// `gs->tasking_num` and `gs->task_count`, shared with every process.
    pub tasking: &'a AtomicU32,
    pub count: &'a AtomicU64,
}

/// A worker's `task_results` slot: an `EventData` in the server's shared memory,
/// which task workers write a result or a finish count into. Read and written a
/// word at a time, as shared memory is; the words are the finish count's size.
#[derive(Clone, Copy)]
pub struct ResultSlot<'a>(&'a [AtomicU32; EVENT_SIZE / 4]);

impl<'a> ResultSlot<'a> {
    /// The slot made of `words`, the slot's whole `EventData`.
    #[must_use]
    pub const fn of(words: &'a [AtomicU32; EVENT_SIZE / 4]) -> Self {
        Self(words)
    }

    /// Copies `bytes`, a packed result, over the start of the slot; the bytes after
    /// it stay.
    pub fn store(self, bytes: &[u8]) {
        copy_words(self.0, bytes);
    }

    /// The temporary file a waitall slot names after its finish count, up to its
    /// terminator; empty without one.
    #[must_use]
    pub fn result_path(self) -> std::ffi::CString {
        let bytes = self
            .data()
            .iter()
            .skip(1)
            .flat_map(|word| word.load(Ordering::Relaxed).to_ne_bytes())
            .take_while(|&byte| byte != 0)
            .collect::<Vec<u8>>();
        std::ffi::CString::new(bytes).unwrap_or_default()
    }

    /// One more task finished, of those a waitall slot counts.
    pub fn add_finished(self) {
        if let Some(count) = self.data().first() {
            count.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// `f` over a copy of the slot's `EventData`, for a result a task worker has
    /// finished writing: its head and the `len` bytes that head counts, read a word
    /// at a time, for [`Packed::from_bytes`]. A small result is copied on the stack.
    pub fn read<R>(self, f: impl FnOnce(&[u8]) -> R) -> R {
        let len = self.0[HEAD_LEN / 4].load(Ordering::Relaxed) as usize;
        // Copy at most the slot capacity. Packed::from_bytes checks the declared length.
        let size = HEAD.saturating_add(len).min(EVENT_SIZE);
        let words = size.next_multiple_of(4);
        let mut small = [0u8; 512];
        let mut large = Vec::new();
        let bytes = if let Some(prefix) = small.get_mut(..words) {
            prefix
        } else {
            large.resize(words, 0);
            large.as_mut_slice()
        };
        load_words(self.0, bytes.as_chunks_mut::<4>().0);
        f(bytes.split_at(size).0)
    }

    /// Zeroes the slot's head. Upstream zeroes the whole slot; its head is what is
    /// read before a result lands (the task id), and the data is read only up to
    /// the head's length.
    fn clear(self) {
        for word in self.0.iter().take(HEAD / 4) {
            word.store(0, Ordering::Relaxed);
        }
    }

    fn head(self) -> DataHead {
        let mut bytes = [0; HEAD];
        load_words(self.0, bytes.as_chunks_mut::<4>().0);
        DataHead::from_bytes(&bytes)
    }

    /// Clear this single wait's slot under its lock and return any finished result, whose
    /// file is unlinked after unlocking.
    fn abandon(self, task_id: std::ffi::c_long) -> Option<Vec<u8>> {
        let head = self.head();
        if head.fd != task_id || head.ext_flags & TASK_WAITALL != 0 {
            return None;
        }
        let result = match head.event()? {
            ServerEvent::Finish => Some(self.read(<[u8]>::to_vec)),
            ServerEvent::Task => None,
            _ => return None,
        };
        self.clear();
        result
    }

    /// Whether this slot still belongs to the task completing under the worker lock.
    #[must_use]
    pub fn awaits(self, task: &DataHead) -> bool {
        let head = self.head();
        head.event() == Some(ServerEvent::Task)
            && if task.ext_flags & TASK_WAITALL != 0 {
                head.ext_flags & TASK_WAITALL != 0 && head.msg_id == task.msg_id
            } else {
                head.ext_flags & TASK_WAITALL == 0 && head.fd == task.fd
            }
    }

    /// The slot's data, which follows its head.
    fn data(self) -> &'a [AtomicU32] {
        self.0.get(HEAD / 4..).unwrap_or_default()
    }

    /// The `int` that heads the data of a slot naming a result file: how many
    /// tasks have finished, which task workers add to.
    fn finish_count(self) -> u32 {
        self.data()
            .first()
            .map_or(0, |count| count.load(Ordering::SeqCst))
    }

    /// Copies `data` over the start of the slot's data; the bytes after it stay.
    fn write_data(self, data: &[u8]) {
        copy_words(self.data(), data);
    }
}

/// The words of `from` into `to`, as many as both hold. Four a step: atomics are never
/// merged, so only the loop's own count can shrink.
fn load_words(from: &[AtomicU32], to: &mut [[u8; 4]]) {
    let count = from.len().min(to.len());
    let (from, to) = (from.split_at(count).0, to.split_at_mut(count).0);
    let (from_fours, from_rest) = from.as_chunks::<4>();
    let (to_fours, to_rest) = to.as_chunks_mut::<4>();
    for (from, to) in from_fours.iter().zip(to_fours) {
        for (from, to) in from.iter().zip(to) {
            *to = from.load(Ordering::Relaxed).to_ne_bytes();
        }
    }
    for (from, to) in from_rest.iter().zip(to_rest) {
        *to = from.load(Ordering::Relaxed).to_ne_bytes();
    }
}

/// `from` stored into the words of `to`, as many as both hold, four a step as
/// [`load_words`] loads them.
fn store_words(from: &[[u8; 4]], to: &[AtomicU32]) {
    let count = from.len().min(to.len());
    let (from, to) = (from.split_at(count).0, to.split_at(count).0);
    let (from_fours, from_rest) = from.as_chunks::<4>();
    let (to_fours, to_rest) = to.as_chunks::<4>();
    for (from, to) in from_fours.iter().zip(to_fours) {
        for (from, to) in from.iter().zip(to) {
            to.store(u32::from_ne_bytes(*from), Ordering::Relaxed);
        }
    }
    for (from, to) in from_rest.iter().zip(to_rest) {
        to.store(u32::from_ne_bytes(*from), Ordering::Relaxed);
    }
}

/// Copies `data` over the start of `words`, a word at a time; the bytes after it stay.
fn copy_words(words: &[AtomicU32], data: &[u8]) {
    let (whole, tail) = data.as_chunks::<4>();
    store_words(whole, words);
    if let Some(word) = words.get(whole.len()).filter(|_| !tail.is_empty()) {
        let mut bytes = word.load(Ordering::Relaxed).to_ne_bytes();
        for (to, from) in bytes.iter_mut().zip(tail) {
            *to = *from;
        }
        word.store(u32::from_ne_bytes(bytes), Ordering::Relaxed);
    }
}

/// [`Tasks`] with this worker's `task_results` slot, which the `task_sync`s wait on.
pub struct Waiting<'a, H> {
    pub tasks: Tasks<'a, H>,
    result: ResultSlot<'a>,
}

/// `Server::task`'s counting around `dispatch`: one more in flight, counted when
/// sent and taken back when not.
///
/// # Errors
/// The dispatch bailed out; the task stays in flight, as upstream.
pub fn count_task(
    tasking: &AtomicU32,
    count: &AtomicU64,
    dispatch: impl FnOnce() -> Result<bool, Bailed>,
) -> Result<bool, Bailed> {
    tasking.fetch_add(1, Ordering::SeqCst);
    if dispatch()? {
        count.fetch_add(1, Ordering::SeqCst);
        return Ok(true);
    }
    tasking.fetch_sub(1, Ordering::SeqCst);
    Ok(false)
}

impl<'a, H: TaskHost> Tasks<'a, H> {
    /// `Server::task(task, dst_worker_id, blocking)`.
    ///
    /// # Errors
    /// The dispatch bailed out.
    pub fn task(
        &mut self,
        task: Packed<'_>,
        worker: Option<u32>,
        blocking: bool,
    ) -> Result<bool, Bailed> {
        let host = &mut self.host;
        count_task(self.tasking, self.count, || {
            trapped(|| host.dispatch(task, worker, blocking))
        })
    }

    fn pipe_clean(&mut self) -> Result<(), Bailed> {
        trapped(|| self.host.pipe_clean())
    }

    fn set_timeout(&mut self, timeout: f64) -> Result<(), Bailed> {
        trapped(|| self.host.set_timeout(timeout))
    }

    fn read_notify(&mut self) -> Result<Option<usize>, Bailed> {
        trapped(|| self.host.read_notify())
    }

    /// The state of a call that waits for results in `result`, this worker's slot.
    pub fn waiting(self, result: ResultSlot<'a>) -> Waiting<'a, H> {
        Waiting {
            tasks: self,
            result,
        }
    }
}

impl<'a, H: TaskHost> Waiting<'a, H> {
    /// `serv->get_task_result()`: this worker's slot.
    pub const fn result(&self) -> ResultSlot<'a> {
        self.result
    }

    /// `Server::task_sync(task, dst_worker_id, timeout)`: dispatch one task and
    /// wait for its own result in this worker's slot.
    ///
    /// # Errors
    /// The dispatch or a wait bailed out.
    pub fn task_sync(
        &mut self,
        task: Packed<'_>,
        worker: Option<u32>,
        timeout: f64,
    ) -> Result<bool, Bailed> {
        let (tasks, result) = (&mut self.tasks, self.result);
        let task_id = task.head().fd;
        tasks.host.lock(true);
        result.store(
            &DataHead {
                fd: task_id,
                kind: ServerEvent::Task.code(),
                ..DataHead::default()
            }
            .to_bytes(),
        );
        tasks.host.lock(false);
        // One trap for the whole wait: the body owns nothing a bailout skips, and
        // a bailout at any step ends the call, as a trap per step did.
        let waited = trapped(|| {
            tasks.host.pipe_clean();
            tasks.host.set_timeout(timeout);
            let host = &mut tasks.host;
            let sent = count_task(tasks.tasking, tasks.count, || {
                Ok(host.dispatch(task, worker, true))
            });
            if !matches!(sent, Ok(true)) {
                return false;
            }
            let started = Instant::now();
            loop {
                if timeout > 0.0 {
                    let remaining = timeout - started.elapsed().as_secs_f64();
                    if remaining <= 0.0 {
                        set_last_error(crate::reactor::POLL_TIMEOUT);
                        crate::set_errno(libc::EAGAIN);
                        break;
                    }
                    tasks.host.set_timeout(remaining);
                }
                if tasks.host.read_notify().is_none_or(|n| n == 0) {
                    break;
                }
                tasks.host.lock(true);
                let head = result.head();
                tasks.host.lock(false);
                if head.event() == Some(ServerEvent::Finish) && head.fd == task_id {
                    return true;
                }
            }
            false
        });
        if !matches!(waited, Ok(true)) {
            tasks.host.lock(true);
            let abandoned = result.abandon(task_id);
            tasks.host.lock(false);
            if let Some(result) = abandoned.as_deref().and_then(Packed::from_bytes) {
                result.discard();
            }
        }
        waited
    }

    /// `Server::task_sync(mtask, timeout)`: the result slot cleared and pointed at
    /// a new temporary file, then every task dispatched and its results unpacked.
    ///
    /// # Errors
    /// A dispatch, a wait, or the `MultiTask` bailed out.
    pub fn task_sync_many(
        &mut self,
        multi: &mut impl MultiTask,
        timeout: f64,
    ) -> Result<bool, Bailed> {
        let mut path = [0; TASK_TMP_PATH_SIZE];
        // Upstream keeps only the path, so the file closes at once.
        let Some(file) = make_tmpfile(&task_tmpfile(), &mut path) else {
            set_last_error(errno());
            return Ok(false);
        };
        let file = file.map_file(drop);
        self.name_result_file(file.path());
        let Some(done) = self.sync_many(multi, timeout, file.path())? else {
            set_last_error(ERROR_TASK_DISPATCH_FAIL);
            return Ok(false);
        };
        Ok(done)
    }

    /// Names the result file in this worker's slot under its lock: no results yet,
    /// then `path` (`swoole_strlcpy`'d).
    fn name_result_file(&mut self, path: &CStr) {
        let path = path.to_bytes_with_nul();
        let path = path.get(..TASK_TMP_PATH_SIZE).unwrap_or(path);
        // A zero count, then the path, cut to fit and still NUL-terminated.
        let mut data = vec![0; size_of::<c_int>()];
        data.extend_from_slice(path.split_last().map_or(path, |(_, name)| name));
        data.push(0);
        self.tasks.host.lock(true);
        // An `EventData`'s data holds the count and a path of `SW_TASK_TMP_PATH_SIZE` bytes.
        self.result.clear();
        self.result.write_data(&data);
        self.tasks.host.lock(false);
    }

    /// Dispatch each task (WAITALL) and wait until every result is in the file at
    /// `path`, already named in this worker's result slot, then unpack each by its
    /// task id: whether the results were read, or `None` when no task was dispatched.
    fn sync_many(
        &mut self,
        multi: &mut impl MultiTask,
        timeout: f64,
        path: &CStr,
    ) -> Result<Option<bool>, Bailed> {
        let (tasks, result) = (&mut self.tasks, self.result);
        tasks.pipe_clean()?;

        let count = multi.count();
        let mut pending = i64::from(count);
        let mut indexes = Vec::with_capacity(usize::from(count));
        let mut event = TaskBuffer::default();
        let mut batch_id = None;
        for index in 0..count {
            // The task's id once it is dispatched.
            let task_id = if let Some(id) = multi.pack(index, &mut event)? {
                let batch = *batch_id.get_or_insert_with(|| {
                    let batch = id.cast_unsigned();
                    tasks.host.lock(true);
                    result.store(
                        &DataHead {
                            kind: ServerEvent::Task.code(),
                            ext_flags: TASK_WAITALL,
                            msg_id: batch,
                            ..DataHead::default()
                        }
                        .to_bytes(),
                    );
                    tasks.host.lock(false);
                    batch
                });
                event.set_batch_id(batch);
                event.add_flags(TASK_WAITALL);
                let dispatched = tasks.task(event.packed(), None, true)?;
                if !dispatched {
                    log::warning(c"task_sync", format_args!("failed to dispatch task"));
                }
                dispatched.then_some(id)
            } else {
                log::warning(c"task_sync", format_args!("task pack failed"));
                None
            };
            if task_id.is_none() {
                multi.fail(index);
                pending -= 1;
            }
            indexes.push((task_id, index));
        }
        if pending == 0 {
            return Ok(None);
        }
        if timeout > 0.0 {
            tasks.set_timeout(timeout)?;
        }
        let started = Instant::now();
        while i64::from(result.finish_count()) < pending {
            if tasks.read_notify()?.is_none_or(|n| n == 0)
                || (timeout > 0.0 && started.elapsed().as_secs_f64() > timeout)
            {
                break;
            }
        }
        // As the map upstream fills: a later id replaces an earlier one's index.
        indexes.reverse();
        indexes.sort_by_key(|&(task_id, _)| task_id);
        indexes.dedup_by_key(|&mut (task_id, _)| task_id);

        tasks.host.lock(true);
        result.clear();
        let mut content = StringBuffer::EMPTY;
        set_last_error(0);
        let read = file_get_contents(path, &mut content);
        tasks.host.lock(false);
        let unpacked = if read {
            unpack_all(multi, &indexes, &content)
        } else {
            Ok(())
        };
        content.dispose();
        unpacked?;
        Ok(Some(read))
    }
}

/// Unpacks each record of the result file `content` whose task id is in
/// `indexes` (sorted by id).
fn unpack_all(
    multi: &mut impl MultiTask,
    indexes: &[(Option<i64>, u16)],
    content: &StringBuffer,
) -> Result<(), Bailed> {
    let mut bytes = content.view();
    while let Some((record, rest)) = Packed::split(bytes) {
        let task_id = record.head().fd;
        if let Ok(found) = indexes.binary_search_by_key(&Some(task_id), |&(id, _)| id)
            && let Some(&(_, index)) = indexes.get(found)
        {
            multi.unpack(index, record)?;
        }
        bytes = rest;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_words_keeps_the_tail_in_place() {
        let words: Vec<AtomicU32> = (0..20).map(|_| AtomicU32::new(u32::MAX)).collect();
        let data: Vec<u8> = (0..59).collect();
        copy_words(&words, &data);
        let read: Vec<u8> = words
            .iter()
            .flat_map(|word| word.load(Ordering::Relaxed).to_ne_bytes())
            .collect();
        assert_eq!(read[..59], data[..]);
        assert!(read[59..].iter().all(|&byte| byte == 0xff));
    }

    /// A scripted server: dispatch results, notifications.
    #[derive(Default)]
    struct Script {
        dispatched: Vec<bool>,
        notify: Vec<usize>,
        locks: Vec<bool>,
    }

    impl TaskHost for Script {
        fn dispatch(&mut self, _: Packed<'_>, _: Option<u32>, _: bool) -> bool {
            self.dispatched.remove(0)
        }
        fn pipe_clean(&mut self) {}
        fn set_timeout(&mut self, _: f64) {}
        fn read_notify(&mut self) -> Option<usize> {
            (!self.notify.is_empty()).then(|| self.notify.remove(0))
        }
        fn lock(&mut self, on: bool) {
            self.locks.push(on);
        }
    }

    /// Scripted tasks: their pack results, and what was unpacked and failed.
    #[derive(Default)]
    struct Multi {
        packs: Vec<i64>,
        unpacked: Vec<(u16, i64)>,
        failed: Vec<u16>,
    }

    impl MultiTask for Multi {
        fn count(&self) -> u16 {
            u16::try_from(self.packs.len()).unwrap()
        }
        fn pack(&mut self, index: u16, event: &mut TaskBuffer) -> Result<Option<i64>, Bailed> {
            let id = self.packs[usize::from(index)];
            event.set_event(ServerEvent::Task, id);
            // The script's -1 is a failed pack.
            Ok((id >= 0).then_some(id))
        }
        fn unpack(&mut self, index: u16, result: Packed<'_>) -> Result<(), Bailed> {
            let id = result.head().fd;
            self.unpacked.push((index, id));
            Ok(())
        }
        fn fail(&mut self, index: u16) {
            self.failed.push(index);
        }
    }

    fn record(task_id: i64, payload: &[u8]) -> Vec<u8> {
        let mut record = vec![0u8; HEAD];
        record[..8].copy_from_slice(&task_id.to_ne_bytes());
        record[HEAD_LEN..HEAD_LEN + 4]
            .copy_from_slice(&u32::try_from(payload.len()).unwrap().to_ne_bytes());
        record.extend_from_slice(payload);
        record
    }

    fn result_file(name: &str, contents: &[u8]) -> crate::ossupport::TempFile {
        let path = std::env::temp_dir().join(format!("swr-task-{name}-{}", std::process::id()));
        let file = std::fs::File::create_new(&path).unwrap();
        let path = std::ffi::CString::new(path.into_os_string().into_encoded_bytes()).unwrap();
        let guard = crate::ossupport::TempFile::from_parts(path, file);
        std::io::Write::write_all(&mut &*guard.file, contents).unwrap();
        guard
    }

    fn tasks(script: Script, counters: &(AtomicU32, AtomicU64)) -> Tasks<'_, Script> {
        Tasks {
            host: script,
            tasking: &counters.0,
            count: &counters.1,
        }
    }

    /// `tasks` waiting on `result`, a whole slot.
    fn waiting<'a>(
        script: Script,
        counters: &'a (AtomicU32, AtomicU64),
        result: &'a mut [u64],
    ) -> Waiting<'a, Script> {
        assert_eq!(result.len(), EVENT_SIZE / 8);
        let slot = std::ptr::NonNull::from(result).cast::<[AtomicU32; EVENT_SIZE / 4]>();
        tasks(script, counters).waiting(ResultSlot::of(unsafe { slot.as_ref() }))
    }

    #[test]
    fn a_task_counts_and_rolls_back() {
        let counters = (AtomicU32::new(0), AtomicU64::new(0));
        let script = Script {
            dispatched: vec![true, false],
            ..Script::default()
        };
        let mut tasks = tasks(script, &counters);
        let task = TaskBuffer::default();
        for expected in [true, false] {
            let sent = tasks.task(task.packed(), None, false);
            assert_eq!(sent.ok(), Some(expected));
        }
        assert_eq!((counters.0.into_inner(), counters.1.into_inner()), (1, 1));
    }

    #[test]
    fn a_sync_task_waits_for_its_own_result() {
        let counters = (AtomicU32::new(0), AtomicU64::new(0));
        let script = Script {
            dispatched: vec![true],
            notify: vec![8, 8],
            ..Script::default()
        };
        let mut result = vec![0u64; EVENT_SIZE / 8];
        let mut tasks = waiting(script, &counters, &mut result);
        let mut task = TaskBuffer::default();
        task.set_event(ServerEvent::Task, 7);
        // Another task's result arrives first; this one never does.
        let done = tasks.task_sync(task.packed(), None, 1.0);
        assert_eq!(done.ok(), Some(false));
        assert_eq!(tasks.tasks.host.notify, []);
    }

    #[test]
    fn abandoning_a_single_wait_detaches_only_its_own_spill() {
        let slot_words = [const { AtomicU32::new(0) }; EVENT_SIZE / 4];
        let slot = ResultSlot::of(&slot_words);
        let file = std::env::temp_dir().join(format!("swr-abandoned-{}", std::process::id()));
        std::fs::write(&file, b"spilled").unwrap();
        let path = std::ffi::CString::new(file.to_str().unwrap()).unwrap();
        let mut payload = vec![0; size_of::<usize>() + TASK_TMP_PATH_SIZE];
        payload[size_of::<usize>()..][..path.to_bytes_with_nul().len()]
            .copy_from_slice(path.to_bytes_with_nul());
        let mut head = DataHead {
            fd: 7,
            kind: ServerEvent::Finish.code(),
            len: u32::try_from(payload.len()).unwrap(),
            ext_flags: crate::constants::TaskFlag::SW_TASK_TMPFILE.bits(),
            ..DataHead::default()
        };
        let stored = [head.to_bytes().as_slice(), &payload].concat();
        slot.store(&stored);
        assert!(slot.abandon(8).is_none());
        let abandoned = slot.abandon(7);
        assert_eq!(abandoned.as_ref(), Some(&stored));
        assert!(file.exists(), "kept while the slot lock is held");
        Packed::from_bytes(&abandoned.unwrap()).unwrap().discard();
        assert!(!file.exists(), "unlinked once discarded");
        assert!(slot.abandon(7).is_none());
        head.ext_flags |= TASK_WAITALL;
        slot.store(&head.to_bytes());
        assert!(slot.abandon(7).is_none());
        assert_eq!(slot.head().ext_flags, head.ext_flags);
    }

    #[test]
    fn many_tasks_unpack_each_result_by_id() {
        crate::swr_v1_core_set_max_file_content(1 << 20);
        let mut file = record(11, b"ab");
        file.extend(record(99, b""));
        file.extend(record(12, b"c"));
        let guard = result_file("sync", &file);
        let path = guard.path().to_owned();
        // The finish count (the result's data) already says both finished.
        let mut result = vec![0u64; EVENT_SIZE / 8];
        result[HEAD / 8] = 2;
        let counters = (AtomicU32::new(0), AtomicU64::new(0));
        let script = Script {
            dispatched: vec![true, true, false],
            ..Script::default()
        };
        let mut tasks = waiting(script, &counters, &mut result);
        let mut multi = Multi {
            packs: vec![11, 12, 13, -1],
            ..Multi::default()
        };
        let done = tasks.sync_many(&mut multi, -1.0, guard.map_file(drop).path());
        assert_eq!(done.ok(), Some(Some(true)));
        assert_eq!(multi.unpacked, vec![(0, 11), (1, 12)]);
        assert_eq!(multi.failed, vec![2, 3]);
        assert_eq!(tasks.tasks.host.locks, vec![true, false, true, false]);
        assert!(
            std::fs::metadata(path.to_str().unwrap()).is_err(),
            "unlinked"
        );
        // Each successful dispatch leaves one task in flight.
        assert_eq!((counters.0.into_inner(), counters.1.into_inner()), (2, 2));
    }

    #[test]
    fn the_result_file_is_named_under_the_lock() {
        // A slot whose count and path bytes are dirty.
        let mut result = vec![u64::MAX; EVENT_SIZE / 8];
        let counters = (AtomicU32::new(0), AtomicU64::new(0));
        let mut tasks = waiting(Script::default(), &counters, &mut result);
        let path = c"/tmp/swoole.task.abc123";
        tasks.name_result_file(path);
        assert_eq!(tasks.tasks.host.locks, vec![true, false]);
        let data = result
            .iter()
            .flat_map(|word| word.to_ne_bytes())
            .skip(HEAD)
            .collect::<Vec<_>>();
        assert_eq!(data[..4], [0; 4], "no results yet");
        let named = &data[4..4 + path.to_bytes_with_nul().len()];
        assert_eq!(named, path.to_bytes_with_nul());
    }

    #[test]
    fn nothing_dispatched_is_reported() {
        let mut result = vec![0u64; EVENT_SIZE / 8];
        let counters = (AtomicU32::new(0), AtomicU64::new(0));
        let mut tasks = waiting(Script::default(), &counters, &mut result);
        let mut multi = Multi {
            packs: vec![-1],
            ..Multi::default()
        };
        let guard = result_file("empty", &[]);
        let path = guard.path().to_owned();
        let done = tasks.sync_many(&mut multi, -1.0, guard.map_file(drop).path());
        assert!(!std::fs::exists(path.to_str().unwrap()).unwrap());
        assert_eq!(done.ok(), Some(None));
        assert_eq!(multi.failed, vec![0]);
    }
}
