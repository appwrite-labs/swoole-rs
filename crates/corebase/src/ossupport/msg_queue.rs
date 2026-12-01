//! `swoole::MsgQueue` (upstream `src/os/msg_queue.cc` and `include/swoole_msg_queue.h`):
//! open, blocking flag, push, pop, stat, capacity and removal over a `SysV` message
//! queue, with upstream's warnings. Rust allocates and frees the queue; native code
//! holds only its pointer.
use crate::constants::SW_MSGMAX;
use crate::lent::{Count, HeadedIn, HeadedOut, lend_headed_in, lend_headed_out};
use crate::{log, sys::Pod};
use libc::{IPC_CREAT, IPC_NOWAIT, c_int, c_long};

// the XSI message queue calls, declared here because libc omits them on
// Darwin (0.2.191, the latest 0.2, and 1.0.0-alpha.5), with their C signatures; `msgget` takes no pointer. `msgctl` takes none or
// a live, writable `msqid_ds`, the largest record a command reads or fills
// (`IPC_STAT` fills it, `IPC_SET` reads it, `IPC_RMID` takes none); the kernel
// rejects a command that needs the one it wasn't given.
unsafe extern "C" {
    /// The calling process's effective uid; no caller memory is accessed.
    safe fn geteuid() -> libc::uid_t;
    safe fn msgget(key: libc::key_t, flags: c_int) -> c_int;
    /// Reads the node's `long` type and `size` payload bytes after it, at most the
    /// count its lending gives.
    safe fn msgsnd<'id>(
        id: c_int,
        msg: HeadedIn<'id, c_long>,
        size: Count<'id>,
        flags: c_int,
    ) -> c_int;
    /// Writes the node's `long` type and at most `size` payload bytes after it, at
    /// most the count its lending gives.
    safe fn msgrcv<'id>(
        id: c_int,
        msg: HeadedOut<'id, c_long>,
        size: Count<'id>,
        kind: c_long,
        flags: c_int,
    ) -> isize;
    safe fn msgctl(id: c_int, cmd: c_int, stat: Option<&mut MsqidDs>) -> c_int;
}

use crate::sys::errno;

/// `swoole_sys_warning`, which sets the last error to errno first.
fn sys_warning(origin: &std::ffi::CStr, message: std::fmt::Arguments<'_>) {
    let error = errno();
    log::set_last_error(error);
    log::sys_warning_errno(error, origin, message);
}

/// Permissions outside (0, 01000) default to 0666.
const fn permissions(perms: c_int) -> c_int {
    if perms <= 0 || perms >= 0o1000 {
        0o666
    } else {
        perms
    }
}

/// Only `IPC_NOWAIT` follows `blocking`.
const fn blocking_flags(flags: c_int, blocking: bool) -> c_int {
    if blocking {
        flags & !IPC_NOWAIT
    } else {
        flags | IPC_NOWAIT
    }
}

/// `swoole::MsgQueue`.
pub struct QueueRecord {
    id: c_int,
    key: libc::key_t,
    flags: c_int,
}

impl QueueRecord {
    /// PHP accepts both signed keys and unsigned 32-bit key bit patterns.
    #[must_use]
    pub fn key_is_valid(key: i64) -> bool {
        (i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(&key)
    }

    /// Payload capacity of `Process::pop`. An out-of-range request uses the maximum.
    #[must_use]
    pub fn receive_size(requested: i64) -> usize {
        usize::try_from(requested)
            .ok()
            .filter(|size| (1..=SW_MSGMAX as usize).contains(size))
            .unwrap_or(SW_MSGMAX as usize)
    }

    /// `MsgQueue(key, blocking, perms)`: `msgget(key, IPC_CREAT | perms)`, warning
    /// when it fails.
    #[must_use]
    pub fn new(key: libc::key_t, blocking: bool, perms: c_int) -> Self {
        let perms = permissions(perms);
        let id = msgget(key, IPC_CREAT | perms);
        if id < 0 {
            sys_warning(
                c"MsgQueue::MsgQueue",
                format_args!("msgget(key={key}, uid={}) failed", geteuid()),
            );
        }
        let flags = if id < 0 {
            0
        } else {
            blocking_flags(0, blocking)
        };
        Self { id, key, flags }
    }

    #[must_use]
    pub const fn ready(&self) -> bool {
        self.id >= 0
    }

    #[must_use]
    pub const fn id(&self) -> c_int {
        self.id
    }

    /// Change only `IPC_NOWAIT`; the constructor's `blocking` stays as it was.
    pub const fn set_blocking(&mut self, blocking: bool) {
        self.flags = blocking_flags(self.flags, blocking);
    }

    /// Set `msg_qbytes`; warns when `IPC_SET` fails, and is quiet when `IPC_STAT` does.
    #[expect(
        clippy::must_use_candidate,
        reason = "Process::useQueue ignores it, as upstream does"
    )]
    pub fn set_capacity(&self, bytes: usize) -> bool {
        let Some(mut stat) = queue_stat(self.id) else {
            return false;
        };
        stat.msg_qbytes = libc::c_ulong::try_from(bytes).unwrap_or(libc::c_ulong::MAX);
        if msgctl(self.id, libc::IPC_SET, Some(&mut stat)) == 0 {
            return true;
        }
        sys_warning(
            c"MsgQueue::set_capacity",
            format_args!(
                "msgctl(msqid={}, IPC_SET, msg_qbytes={bytes}) failed",
                self.id
            ),
        );
        false
    }

    /// Send a `QueueNode`, a `long` type and then its payload, retrying `EINTR`. A
    /// failure leaves errno as the last error, and warns unless it is `EAGAIN`.
    #[must_use]
    pub fn push(&self, node: &[u8]) -> bool {
        let Some((kind, length)) = node_parts(node) else {
            invalid();
            return false;
        };
        self.send(node, kind, length)
    }

    /// `msgsnd` of `node`, whose type is `kind`, with `length` payload bytes; a
    /// node too short for them is `EINVAL`.
    fn send(&self, node: &[impl Pod], kind: c_long, length: usize) -> bool {
        if size_of_val(node) < size_of::<c_long>().saturating_add(length) {
            invalid();
            return false;
        }
        loop {
            let sent = lend_headed_in(node, |msg, room| {
                msgsnd(self.id, msg, room.at_most(length), self.flags)
            });
            if sent == Some(0) {
                return true;
            }
            match errno() {
                libc::EINTR => {}
                libc::EAGAIN => break,
                _ => {
                    sys_warning(
                        c"MsgQueue::push",
                        format_args!("msgsnd({}, {length}, {kind}) failed", self.id),
                    );
                    break;
                }
            }
        }
        log::set_last_error(errno());
        false
    }

    /// Receive into a `QueueNode` (a `long` type, then room for its payload) a
    /// message of the type it holds: its payload length. A failure (`None`) leaves
    /// errno as the last error, and warns unless it is `ENOMSG` or `EINTR`.
    pub fn pop(&self, node: &mut [u8]) -> Option<usize> {
        let Some((kind, size)) = node_parts(node) else {
            invalid();
            return None;
        };
        self.receive(node, kind, size)
    }

    /// `msgrcv` into `node` of a message of type `kind` with at most `size` payload
    /// bytes; a node too short for them is `EINVAL`.
    fn receive(&self, node: &mut [impl Pod], kind: c_long, size: usize) -> Option<usize> {
        if size_of_val(node) < size_of::<c_long>().saturating_add(size) {
            invalid();
            return None;
        }
        let result = lend_headed_out(node, |msg, room| {
            msgrcv(self.id, msg, room.at_most(size), kind, self.flags)
        });
        if let Some(Ok(length)) = result.map(usize::try_from) {
            return Some(length);
        }
        let error = errno();
        log::set_last_error(error);
        if !matches!(error, libc::ENOMSG | libc::EINTR) {
            sys_warning(
                c"MsgQueue::pop",
                format_args!("msgrcv({}, {size}, {kind}) failed", self.id),
            );
        }
        None
    }

    /// The queue's message count and bytes; `None` leaves errno.
    #[must_use]
    pub fn stat(&self) -> Option<(usize, usize)> {
        let stat = queue_stat(self.id)?;
        let (num, bytes) = (stat.msg_qnum, stat.__msg_cbytes);
        Some((
            usize::try_from(num).unwrap_or(usize::MAX),
            usize::try_from(bytes).unwrap_or(usize::MAX),
        ))
    }

    /// Remove the kernel queue; a failure warns and keeps the id.
    pub fn destroy(&mut self) -> bool {
        if msgctl(self.id, libc::IPC_RMID, None) != 0 {
            sys_warning(
                c"MsgQueue::destroy",
                format_args!("msgctl({}, IPC_RMID) failed", self.id),
            );
            return false;
        }
        self.id = -1;
        true
    }
}

impl Drop for QueueRecord {
    /// A private queue must be destroyed.
    fn drop(&mut self) {
        if self.key == libc::IPC_PRIVATE && self.id >= 0 {
            self.destroy();
        }
    }
}

impl QueueRecord {
    /// Open a general process pool queue with the default access mode.
    #[must_use]
    pub fn open(key: libc::key_t) -> Option<Box<Self>> {
        Self::open_pool(key, None)
    }

    /// Open the pool queue. A task queue is private to the configured worker.
    #[must_use]
    pub(crate) fn open_pool(
        key: libc::key_t,
        owner: Option<(libc::uid_t, libc::gid_t)>,
    ) -> Option<Box<Self>> {
        let mut queue = Self::new(key, true, if owner.is_some() { 0o600 } else { 0 });
        if !queue.ready() || owner.is_some_and(|(uid, gid)| !queue.set_task_access(uid, gid)) {
            return None;
        }
        Some(Box::new(queue))
    }

    fn set_task_access(&mut self, uid: libc::uid_t, gid: libc::gid_t) -> bool {
        let Some(mut stat) = queue_stat(self.id) else {
            sys_warning(
                c"MsgQueue::set_access",
                format_args!("msgctl({}, IPC_STAT) failed", self.id),
            );
            return false;
        };
        let root = super::swr_v1_os_is_root_user();
        let trusted = |id| id == uid || (root && id == 0);
        let replace = !trusted(stat.msg_perm.uid)
            || !trusted(stat.msg_perm.cuid)
            || stat.msg_perm.mode & 0o022 != 0;
        let pending = stat.msg_qnum;
        if replace {
            if self.key == libc::IPC_PRIVATE || !self.destroy() {
                return false;
            }
            self.id = msgget(self.key, IPC_CREAT | libc::IPC_EXCL | 0o600);
            if !self.ready() {
                sys_warning(
                    c"MsgQueue::set_access",
                    format_args!("msgget(key={}) failed", self.key),
                );
                return false;
            }
            let Some(fresh) = queue_stat(self.id) else {
                sys_warning(
                    c"MsgQueue::set_access",
                    format_args!("msgctl({}, IPC_STAT) failed", self.id),
                );
                self.destroy();
                return false;
            };
            stat = fresh;
        }
        stat.msg_perm.uid = uid;
        stat.msg_perm.gid = gid;
        stat.msg_perm.mode = (stat.msg_perm.mode & !0o777) | 0o600;
        if msgctl(self.id, libc::IPC_SET, Some(&mut stat)) < 0 {
            sys_warning(
                c"MsgQueue::set_access",
                format_args!("msgctl({}, IPC_SET) failed", self.id),
            );
            if replace {
                self.destroy();
            }
            return false;
        }
        if replace {
            let plural = if pending == 1 { "" } else { "s" };
            log::warning(
                c"MsgQueue::set_access",
                format_args!(
                    "message queue[key={}] was replaced; discarded {pending} pending message{plural}",
                    self.key
                ),
            );
        }
        true
    }
}

/// A node shorter than a `long`: `EINVAL` in errno and the last error, as a failed
/// call leaves them.
fn invalid() {
    crate::sys::set_errno(libc::EINVAL);
    log::set_last_error(libc::EINVAL);
}

/// A `QueueNode`'s type and payload length, or `None` when it is shorter than a `long`.
fn node_parts(node: &[u8]) -> Option<(c_long, usize)> {
    let (kind, payload) = node.split_first_chunk::<{ size_of::<c_long>() }>()?;
    Some((c_long::from_ne_bytes(*kind), payload.len()))
}

/// `struct msqid_ds`, which libc omits on Darwin (0.2.191 and 1.0.0-alpha.5).
#[cfg(target_os = "linux")]
use libc::msqid_ds as MsqidDs;
#[cfg(target_os = "macos")]
// `repr(C)`: Darwin's `struct msqid_ds`, which `msgctl` fills.
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct MsqidDs {
    msg_perm: libc::ipc_perm,
    msg_first: i32,
    msg_last: i32,
    __msg_cbytes: libc::c_ulong,
    msg_qnum: libc::c_ulong,
    msg_qbytes: libc::c_ulong,
    msg_lspid: libc::pid_t,
    msg_lrpid: libc::pid_t,
    msg_stime: libc::time_t,
    msg_pad1: i32,
    msg_rtime: libc::time_t,
    msg_pad2: i32,
    msg_ctime: libc::time_t,
    msg_pad3: i32,
    msg_pad4: [i32; 4],
}

#[cfg(target_os = "macos")]
const _: () = assert!(size_of::<MsqidDs>() == 116, "Darwin's packed msqid_ds");

/// `msgctl(id, IPC_STAT)`.
fn queue_stat(id: c_int) -> Option<MsqidDs> {
    #[cfg(target_os = "linux")]
    let mut stat: MsqidDs = crate::sys::zeroed();
    #[cfg(target_os = "macos")]
    let mut stat = MsqidDs {
        msg_perm: crate::sys::zeroed(),
        msg_first: 0,
        msg_last: 0,
        __msg_cbytes: 0,
        msg_qnum: 0,
        msg_qbytes: 0,
        msg_lspid: 0,
        msg_lrpid: 0,
        msg_stime: 0,
        msg_pad1: 0,
        msg_rtime: 0,
        msg_pad2: 0,
        msg_ctime: 0,
        msg_pad3: 0,
        msg_pad4: [0; 4],
    };
    (msgctl(id, libc::IPC_STAT, Some(&mut stat)) == 0).then_some(stat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_keys_cover_signed_and_unsigned_key_t() {
        let min = i64::from(i32::MIN);
        let max = i64::from(u32::MAX);
        for (key, valid) in [(min - 1, false), (min, true), (max, true), (max + 1, false)] {
            assert_eq!(QueueRecord::key_is_valid(key), valid, "key {key}");
        }
    }

    #[test]
    fn process_receive_size_defaults_outside_the_payload_range() {
        let max = i64::from(SW_MSGMAX);
        for (size, expected) in [
            (-1, max),
            (0, max),
            (1, 1),
            (max - 1, max - 1),
            (max, max),
            (max + 1, max),
        ] {
            let actual = QueueRecord::receive_size(size);
            assert_eq!(i64::try_from(actual), Ok(expected), "request {size}");
        }
    }

    #[test]
    fn permissions_and_flags_match_the_native_expressions() {
        for perms in -1024..2048 {
            let expected = if perms <= 0 || perms >= 0o1000 {
                0o666
            } else {
                perms
            };
            assert_eq!(permissions(perms), expected, "perms {perms}");
        }
        for flags in -128..128 {
            assert_eq!(blocking_flags(flags, true), flags & !IPC_NOWAIT);
            assert_eq!(blocking_flags(flags, false), flags | IPC_NOWAIT);
        }
    }

    /// `swoole::QueueNode`.
    #[repr(C)]
    struct QueueNode {
        mtype: c_long,
        mdata: [u8; 8192],
    }

    impl QueueNode {
        /// The node's bytes up to `length` payload bytes, as `msgsnd` reads them.
        fn bytes(&self, length: usize) -> Vec<u8> {
            let mut bytes = self.mtype.to_ne_bytes().to_vec();
            bytes.extend_from_slice(&self.mdata[..length]);
            bytes
        }

        /// Receives into the node as upstream's `pop(node, size)`: its length or -1.
        fn pop(&mut self, queue: &QueueRecord, size: usize) -> isize {
            let mut bytes = self.bytes(size);
            let received = queue
                .pop(&mut bytes)
                .map_or(-1, |length| isize::try_from(length).unwrap());
            let (kind, payload) = bytes.split_at(size_of::<c_long>());
            self.mtype = c_long::from_ne_bytes(kind.try_into().unwrap());
            self.mdata[..size].copy_from_slice(payload);
            received
        }
    }

    fn mdata(node: &QueueNode) -> &[u8] {
        let end = node.mdata.iter().position(|&b| b == 0).unwrap_or(0);
        &node.mdata[..end]
    }

    // Upstream's core-tests/src/os/msg_queue.cpp, TEST(msg_queue, rbac): its
    // inputs and every assertion. Like upstream's core-tests it runs on Linux:
    // Darwin's default msgmnb (2048) is below its 8192, and raising it needs root.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no msgget")]
    fn msg_queue_rbac() {
        let mut q = QueueRecord::new(0x0095_0001, true, 0);
        assert!(q.ready());
        assert!(q.id() >= 0);
        let mut input = QueueNode {
            mtype: 999,
            mdata: [0; 8192],
        };
        input.mdata[..11].copy_from_slice(b"hello world");
        let len = mdata(&input).len();

        assert!(q.set_capacity(8192));

        // input data
        assert!(q.push(&input.bytes(len)));

        let (queue_num, queue_bytes) = q.stat().expect("stat");
        assert_eq!(queue_num, 1);
        assert!(queue_bytes > 10);

        // output data
        let mut out = QueueNode {
            mtype: 0,
            mdata: [0; 8192],
        };
        assert!(out.pop(&q, out.mdata.len()) > 1);

        let (queue_num, queue_bytes) = q.stat().expect("stat");
        assert_eq!(queue_num, 0);
        assert_eq!(queue_bytes, 0);

        assert_eq!(out.mtype, input.mtype);
        assert_eq!(mdata(&out), mdata(&input));

        assert!(q.destroy());
        assert!(!q.destroy());
        assert_eq!(log::last_error(), libc::EINVAL);

        q.set_blocking(false);

        assert_eq!(out.pop(&q, out.mdata.len()), -1);
        assert_eq!(log::last_error(), libc::EINVAL);

        assert!(!q.push(&input.bytes(len)));
        assert_eq!(log::last_error(), libc::EINVAL);

        assert!(q.stat().is_none());
        assert_eq!(log::last_error(), libc::EINVAL);

        assert!(!q.set_capacity(8192));
        assert_eq!(log::last_error(), libc::EINVAL);
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no msgget")]
    fn a_node_shorter_than_its_type_is_einval_in_errno_and_the_last_error() {
        use crate::sys;
        let queue = QueueRecord::new(libc::IPC_PRIVATE, false, 0);
        let mut short = [0u8; size_of::<c_long>() - 1];
        let einval = || {
            let errors = (sys::errno(), log::last_error());
            sys::set_errno(0);
            log::set_last_error(0);
            errors == (libc::EINVAL, libc::EINVAL)
        };
        assert!(!queue.push(&short), "push");
        assert!(einval(), "push's errno and last error");
        assert_eq!(queue.pop(&mut short), None, "pop");
        assert!(einval(), "pop's errno and last error");
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no msgget")]
    fn a_private_queue_round_trips_reports_empty_quietly_and_is_removed_on_drop() {
        let queue = QueueRecord::new(libc::IPC_PRIVATE, false, 0);
        assert_eq!(permissions(0), 0o666, "default permissions");
        assert!(queue.ready(), "msgget(IPC_PRIVATE)");
        let mut sent = QueueNode {
            mtype: 3,
            mdata: [0; 8192],
        };
        sent.mdata[..7].copy_from_slice(b"payload");
        assert!(queue.push(&sent.bytes(8)), "sent");
        let mut got = QueueNode {
            mtype: 3,
            mdata: [0; 8192],
        };
        assert_eq!(got.pop(&queue, 8), 8, "received");
        assert_eq!(mdata(&got), b"payload");
        assert_eq!(got.pop(&queue, 8), -1, "ENOMSG");
        assert_eq!(log::last_error(), libc::ENOMSG);
        assert!(queue.push(&sent.bytes(8)), "sent again");
        assert_eq!(queue.stat(), Some((1, 8)), "one 8-byte message queued");
        // Lowering the limit needs no privilege.
        assert!(queue.set_capacity(1024), "capacity");
        let limit = queue_stat(queue.id).map(|stat| stat.msg_qbytes);
        assert_eq!(limit, Some(1024), "msg_qbytes");
        let id = queue.id;
        drop(queue);
        assert!(
            queue_stat(id).is_none(),
            "a private queue is removed on drop"
        );
    }
}
