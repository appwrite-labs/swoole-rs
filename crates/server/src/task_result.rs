//! `Server::TaskResultChannel`: in process mode a task's result goes to the pipe of
//! the event worker that sent the task, which a replacement reads once that worker
//! is draining. Each draining worker binds a UNIX datagram socket named after its pid,
//! and the replacement forwards the results it reads for that pid there. Only FINISH
//! events cross it; the callbacks and coroutines that wait stay in their owner.
use core::cell::Cell;
use core::ffi::{c_int, c_long};
use core::mem::ManuallyDrop;
use std::os::fd::IntoRawFd;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

use swoole_rs_corebase::constants::{
    FdType, SW_IPC_MAX_SIZE, SW_WORKER_MAX_RECV_CHUNK_COUNT, TaskFlag,
};
use swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING;
use swoole_rs_corebase::process::methods::swoole_get_worker_pid;
use swoole_rs_corebase::process::task_file::Packed;
use swoole_rs_corebase::reactor::event_api::{event_add, event_interest, set_handlers};
use swoole_rs_corebase::reactor::{
    Drain, ErrorHandler, Event, Events, Interest, OwnedSocket, Running, SocketFields, SocketRecord,
};
use swoole_rs_corebase::timer::Held;
use swoole_rs_corebase::{CellExt, DataHead, ServerEvent, log, sys};

#[cfg(test)]
#[path = "../../../tests/modules/ports/task_result_close.rs"]
mod close_tests;

/// `SW_FD_TASK_RESULT`.
const FD_TASK_RESULT: c_int = FdType::SW_FD_TASK_RESULT as c_int;
/// `sizeof(EventData)`.
const EVENT_SIZE: usize = SW_IPC_MAX_SIZE as usize;
/// `SW_ERROR_SERVER_PIPE_BUFFER_FULL`.
const PIPE_BUFFER_FULL: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_SERVER_PIPE_BUFFER_FULL as c_int;

/// What takes a result this worker's socket received: its `onFinish`.
pub(crate) type Deliver = fn(Packed<'_>);

thread_local! {
    /// This worker's channel, taken for each operation, none of which runs a callback
    /// while it holds it. Never dropped: a process that exits without stopping its
    /// worker leaves the sockets to the kernel, not to a thread-local destructor that
    /// would reach a reactor already gone.
    static CHANNEL: ManuallyDrop<Cell<Channel>> =
        const { ManuallyDrop::new(Cell::new(Channel::new())) };
}

/// What a nonblocking send of one datagram came to.
enum Sent {
    Whole,
    /// The receiver's queue is full.
    Blocked,
    /// It failed, with this errno (0: sent short).
    Failed(c_int),
}

/// The connected sender of the results for one replaced worker, kept for its later
/// results until it has been idle too long.
struct Forwarder {
    /// The worker it forwards to.
    pid: u32,
    /// Taken only as the forwarder drops.
    socket: Option<OwnedSocket>,
    expiry: Option<Held>,
    /// The results the receiver had no room for, oldest first, each a whole event.
    queue: Vec<u8>,
    /// How many bytes of `queue` have left.
    sent: usize,
}

impl Forwarder {
    /// A forwarder connected to the socket at `path`, which expires `delay`
    /// milliseconds from now; none when the owner has already exited.
    fn connect(path: &Path, pid: u32, delay: c_long) -> Option<Self> {
        let datagram = UnixDatagram::unbound().ok()?;
        datagram.connect(path).ok()?;
        let mut forwarder = Self {
            pid,
            socket: Some(endpoint(datagram)?),
            expiry: None,
            queue: Vec::new(),
            sent: 0,
        };
        let expire = move || CHANNEL.with(|channel| channel.with_taken(|c| c.expire(pid)));
        forwarder.expiry = swoole_rs_corebase::timer::add_fn(delay, false, expire);
        if forwarder.expiry.is_none() {
            let m = format_args!("failed to schedule task result socket expiration");
            log::warning(c"Server::TaskResultChannel::forward", m);
            return None;
        }
        Some(forwarder)
    }

    fn send(&self, message: &[u8]) -> Sent {
        let Some(socket) = &self.socket else {
            return Sent::Failed(libc::EBADF);
        };
        let fd = socket.socket().fd();
        loop {
            return match Drain::new(message).send(fd, 0) {
                Some(sent) if sent == message.len() => Sent::Whole,
                Some(_) => Sent::Failed(0),
                None => match sys::errno() {
                    libc::EINTR => continue,
                    libc::EAGAIN | libc::ENOBUFS => Sent::Blocked,
                    error => Sent::Failed(error),
                },
            };
        }
    }

    /// The queued results that have not left.
    fn unsent(&self) -> &[u8] {
        self.queue.get(self.sent..).unwrap_or_default()
    }

    /// The oldest queued result, as its event's bytes.
    fn front(&self) -> Option<&[u8]> {
        Packed::from_bytes(self.unsent()).map(Packed::bytes)
    }

    /// The oldest `len` queued bytes have left.
    fn pop(&mut self, len: usize) {
        self.sent = (self.sent + len).min(self.queue.len());
        // The bytes that left go once they are most of the buffer.
        if self.sent * 2 >= self.queue.len() {
            self.queue.drain(..self.sent);
            self.sent = 0;
        }
    }

    /// Whether the reactor watches the socket.
    fn registered(&self) -> bool {
        let socket = self.socket.as_ref();
        socket.is_some_and(|socket| socket.socket().read(SocketFields::is_registered))
    }

    fn cancel_expiry(&mut self) {
        if let Some(timer) = self.expiry.take() {
            swoole_rs_corebase::timer::cancel_held(timer);
        }
    }
}

impl Drop for Forwarder {
    fn drop(&mut self) {
        self.cancel_expiry();
        // The loop may still meet the record through an event of this pass.
        if let Some(socket) = self.socket.take()
            && let Err(socket) = swoole_rs_corebase::reactor::defer_free(socket)
        {
            socket.into_box().close_and_free();
        }
    }
}

#[derive(Default)]
struct Channel {
    /// The socket this worker's results are forwarded to, its path, and what takes
    /// each result.
    receiver: Option<(OwnedSocket, PathBuf, Deliver)>,
    /// One for each replaced worker whose results still arrive: a handful.
    forwarders: Vec<Forwarder>,
    /// The bytes of every forwarder's unsent results.
    queued_bytes: usize,
}

impl Channel {
    const fn new() -> Self {
        Self {
            receiver: None,
            forwarders: Vec::new(),
            queued_bytes: 0,
        }
    }

    /// `TaskResultChannel::listen()`: binds this worker's socket at `path`, once.
    fn listen(&mut self, path: PathBuf, deliver: Deliver) -> bool {
        // Housekeeping must not keep a draining worker alive: its exit budget
        // already bounds any queued forwards.
        for forwarder in &mut self.forwarders {
            forwarder.cancel_expiry();
        }
        if self.receiver.is_some() {
            return true;
        }
        let socket = UnixDatagram::bind(&path).ok().and_then(endpoint);
        if let Some(socket) = socket {
            if event_add(socket.heap(), Events::READ) {
                self.receiver = Some((socket, path, deliver));
                return true;
            }
            socket.into_box().close_and_free();
        }
        _ = std::fs::remove_file(path);
        false
    }

    /// `TaskResultChannel::forward(result)`: to the worker `result` names, queued
    /// behind the results its socket has no room for yet. `peer` connects to a
    /// worker this has not forwarded to.
    fn forward(&mut self, result: Packed<'_>, peer: impl FnOnce(u32) -> Option<Forwarder>) {
        const ORIGIN: &core::ffi::CStr = c"Server::TaskResultChannel::forward";
        let pid = result.head().reserved;
        let known = self.forwarders.iter().position(|f| f.pid == pid);
        let Some(index) = known.or_else(|| {
            self.forwarders.push(peer(pid)?);
            self.forwarders.len().checked_sub(1)
        }) else {
            // Its callback never runs in this process.
            return result.discard();
        };
        let Some(forwarder) = self.forwarders.get_mut(index) else {
            return;
        };
        let message = result.bytes();
        if forwarder.unsent().is_empty() {
            match forwarder.send(message) {
                Sent::Whole => return,
                Sent::Blocked => {}
                Sent::Failed(error) => {
                    let m = format_args!("forward task result to worker[{pid}] failed");
                    log::sys_warning_errno(error, ORIGIN, m);
                    result.discard();
                    return self.remove(pid);
                }
            }
        }
        // Only a backpressured send copies the result; one behind unsent results
        // queues to keep their order.
        let limit = swoole_rs_corebase::reactor::SOCKET_DEFAULTS.buffer_size() as usize;
        if !fits(self.queued_bytes, message.len(), limit) {
            let m = format_args!("task result forwarding buffer is full");
            log::error_log(SW_LOG_WARNING, PIPE_BUFFER_FULL, ORIGIN, m);
            return result.discard();
        }
        forwarder.queue.extend_from_slice(message);
        self.queued_bytes += message.len();
        let socket = forwarder.socket.as_ref();
        let watched = forwarder.registered()
            || socket.is_some_and(|socket| event_add(socket.heap(), Events::WRITE));
        if !watched {
            self.remove(pid);
        }
    }

    /// `TaskResultChannel::flush(pid)` of the forwarder whose socket is `fd`: the
    /// queued results its socket has room for now, in order.
    fn flush(&mut self, fd: c_int) {
        let at = |forwarder: &&mut Forwarder| {
            let socket = forwarder.socket.as_ref();
            socket.is_some_and(|socket| socket.socket().fd() == fd)
        };
        let Some(forwarder) = self.forwarders.iter_mut().find(at) else {
            return;
        };
        while let Some(message) = forwarder.front() {
            let len = message.len();
            match forwarder.send(message) {
                Sent::Whole => {
                    self.queued_bytes -= len;
                    forwarder.pop(len);
                }
                Sent::Blocked => return,
                Sent::Failed(error) => {
                    let pid = forwarder.pid;
                    let m = format_args!("forward task result to worker[{pid}] failed");
                    log::sys_warning_errno(error, c"Server::TaskResultChannel::flush", m);
                    return self.remove(pid);
                }
            }
        }
        // The connected sender stays for later results, but an idle one must not
        // hold this worker's reactor open.
        if let Some(socket) = forwarder.socket.as_ref().filter(|_| forwarder.registered()) {
            _ = event_interest(socket.heap(), Interest::RemoveWrite, Events::NONE);
        }
    }

    /// The forwarder for `pid` goes, and the results it had queued.
    fn remove(&mut self, pid: u32) {
        if let Some(index) = self.forwarders.iter().position(|f| f.pid == pid) {
            let forwarder = self.forwarders.swap_remove(index);
            self.queued_bytes -= discard_queue(forwarder.unsent());
        }
    }

    /// The expiry timer of the forwarder for `pid` fired: it goes.
    fn expire(&mut self, pid: u32) {
        // The timer that is running is not one to cancel.
        if let Some(forwarder) = self.forwarders.iter_mut().find(|f| f.pid == pid) {
            forwarder.expiry = None;
        }
        self.remove(pid);
    }

    /// `TaskResultChannel::close()`: every forwarder goes, and this worker's socket
    /// closes now: an `onWorkerStop` callback must not find an undrained endpoint open.
    fn close(&mut self) {
        for forwarder in self.forwarders.drain(..) {
            self.queued_bytes -= discard_queue(forwarder.unsent());
        }
        if let Some((socket, path, _)) = self.receiver.take() {
            if socket.socket().read(SocketFields::is_registered) {
                _ = swoole_rs_corebase::reactor::event_api::event_del(socket.socket());
            }
            socket.socket().edit(SocketFields::close_descriptor);
            if let Err(socket) = swoole_rs_corebase::reactor::defer_free(socket) {
                socket.into_box().close_and_free();
            }
            _ = std::fs::remove_file(path);
        }
    }

    /// What takes the results this worker's socket receives, while it listens.
    fn taker(&self) -> Option<Deliver> {
        self.receiver.as_ref().map(|receiver| receiver.2)
    }

    /// The reactor's `EXIT_CONDITION_SERVER_TASK` over its count of registered
    /// sockets: this worker's idle socket is not one to wait for, and every queued
    /// result must have left.
    fn drained(&self, event_num: &mut usize) -> bool {
        let listening = self.receiver.as_ref();
        if listening.is_some_and(|(socket, ..)| socket.socket().read(SocketFields::is_registered)) {
            *event_num = event_num.saturating_sub(1);
        }
        self.queued_bytes == 0
    }
}

/// `datagram` as a nonblocking socket of this channel's kind, with room in the kernel
/// for two of the largest results, whose record owns its descriptor.
fn endpoint(datagram: UnixDatagram) -> Option<OwnedSocket> {
    use std::os::fd::AsRawFd;
    datagram.set_nonblocking(true).ok()?;
    let size = SW_IPC_MAX_SIZE * 2;
    swoole_rs_corebase::reactor::set_socket_buffer_size(datagram.as_raw_fd(), true, true, size)
        .ok()?;
    let record = SocketRecord::with_fd(datagram.into_raw_fd(), FD_TASK_RESULT);
    Some(OwnedSocket::new(Box::new(record)))
}

/// Whether a result of `size` bytes may join `queued` bytes of them under `limit`.
const fn fits(queued: usize, size: usize, limit: usize) -> bool {
    size <= limit && queued <= limit - size
}

/// Removes the file of each result in `queue` that spilled into one: the bytes the
/// queue held.
fn discard_queue(queue: &[u8]) -> usize {
    let mut rest = queue;
    while let Some(result) = Packed::from_bytes(rest) {
        result.discard();
        rest = rest.get(result.bytes().len()..).unwrap_or_default();
    }
    queue.len()
}

/// The result a received `datagram` is, when it is one whole FINISH event for the
/// worker `pid`.
fn own_result(datagram: &[u8], pid: u32) -> Option<Packed<'_>> {
    if datagram.len() > EVENT_SIZE {
        return None;
    }
    let result = Packed::from_bytes(datagram)?;
    let head = result.head();
    let whole = result.bytes().len() == datagram.len();
    (whole && head.event() == Some(ServerEvent::Finish) && head.reserved == pid).then_some(result)
}

/// The read handler of this worker's socket: each forwarded result to its taker.
fn on_read(_: Running<'_>, event: &mut Event) -> bool {
    let Some(deliver) = CHANNEL.with(|channel| channel.with_taken(|c| c.taker())) else {
        return false;
    };
    let pid = swoole_get_worker_pid().cast_unsigned();
    for _ in 0..SW_WORKER_MAX_RECV_CHUNK_COUNT {
        // One byte more than an event, so that a longer datagram shows.
        let mut buffer = [0_u8; EVENT_SIZE + 1];
        let Some(received) = sys::read(event.fd(), &mut buffer) else {
            match sys::errno() {
                libc::EINTR => continue,
                libc::EAGAIN => {}
                error => {
                    let m = format_args!("read forwarded task result failed");
                    log::sys_warning_errno(error, c"Server::TaskResultChannel", m);
                }
            }
            break;
        };
        if let Some(result) = buffer.get(..received).and_then(|d| own_result(d, pid)) {
            deliver(result);
            if swoole_rs_corebase::process::pool::bailout_pending() {
                break;
            }
        }
    }
    true
}

/// The write and error handler of a forwarder's socket: its queue.
fn on_writable(_: Running<'_>, event: &mut Event) -> bool {
    CHANNEL.with(|channel| channel.with_taken(|channel| channel.flush(event.fd())));
    true
}

/// The channel's handlers on this thread's reactor.
fn handle_events() {
    let error = ErrorHandler::Callback(on_writable);
    set_handlers(FD_TASK_RESULT, Some(on_read), Some(on_writable), error);
}

/// `Server::prepare_task_result_channel()`: a worker that starts to drain publishes
/// its socket at `path` before its replacement reads their pipe, and gives each
/// result forwarded there to `deliver`. False when it could not.
pub(crate) fn listen(path: Option<PathBuf>, deliver: Deliver) -> bool {
    handle_events();
    path.is_some_and(|path| {
        CHANNEL.with(|channel| channel.with_taken(|channel| channel.listen(path, deliver)))
    })
}

/// `Server::finish_task(result)`'s forward of a result another process waits for,
/// to the socket `peer` says the process `pid` listens on, kept for at most the
/// milliseconds it names.
pub(crate) fn forward(result: Packed<'_>, peer: impl FnOnce(u32) -> Option<(PathBuf, c_long)>) {
    handle_events();
    let peer = |pid| {
        let (path, delay) = peer(pid)?;
        Forwarder::connect(&path, pid, delay)
    };
    CHANNEL.with(|channel| channel.with_taken(|channel| channel.forward(result, peer)));
}

/// How long an idle forwarder is kept: twice `max_wait_time` seconds, in the
/// milliseconds a timer takes (`SW_TIMER_MIN_MS` to `SW_TIMER_MAX_MS`).
pub(crate) fn expiry_delay(max_wait_time: u32) -> c_long {
    let msec = u64::from(max_wait_time) * 2000;
    c_long::try_from(msec).unwrap_or(c_long::MAX).max(1)
}

/// Whether a callback or coroutine of a process other than `pid` waits for the
/// result under `head`.
pub(crate) fn awaited_by_another(head: &DataHead, pid: u32) -> bool {
    let flags = TaskFlag::from_bits(head.ext_flags);
    let awaited =
        flags.contains(TaskFlag::SW_TASK_COROUTINE) || flags.contains(TaskFlag::SW_TASK_CALLBACK);
    awaited && head.reserved != 0 && head.reserved != pid
}

/// `TaskResultChannel::close()` of this worker's channel, once its loop has ended.
pub(crate) fn close() {
    CHANNEL.with(|channel| channel.with_taken(Channel::close));
}

/// The channel's part of the reactor's `EXIT_CONDITION_SERVER_TASK`, over the count
/// of registered sockets, which it lowers by the one that only listens.
#[must_use]
pub fn drained(event_num: &mut usize) -> bool {
    CHANNEL.with(|channel| channel.with_taken(|channel| channel.drained(event_num)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use swoole_rs_corebase::constants::SW_TASK_TMP_PATH_SIZE;
    use swoole_rs_corebase::process::process_pool::head_view;

    const PID: u32 = 4321;

    /// The event under `head` with `payload`, as its bytes.
    fn event(head: DataHead, payload: &[u8]) -> Vec<u8> {
        let head = DataHead {
            len: u32::try_from(payload.len()).unwrap(),
            ..head
        };
        [&head_view(&head)[..], payload].concat()
    }

    /// The head of a coroutine's result for [`PID`].
    fn finish_head() -> DataHead {
        DataHead {
            fd: 7,
            kind: ServerEvent::Finish.code(),
            ext_flags: TaskFlag::SW_TASK_COROUTINE.bits(),
            reserved: PID,
            ..DataHead::default()
        }
    }

    /// A result whose payload spilled into the file at `path`.
    fn spilled(path: &Path) -> Vec<u8> {
        use std::os::unix::ffi::OsStrExt;
        let mut name = [0_u8; SW_TASK_TMP_PATH_SIZE as usize];
        let bytes = path.as_os_str().as_bytes();
        name[..bytes.len()].copy_from_slice(bytes);
        let head = DataHead {
            ext_flags: TaskFlag::SW_TASK_TMPFILE.bits() | TaskFlag::SW_TASK_COROUTINE.bits(),
            ..finish_head()
        };
        event(head, &[&16384_usize.to_ne_bytes()[..], &name].concat())
    }

    /// A path of this test's own under the temporary directory.
    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "swoole-rs-task-result-{}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn a_datagram_is_a_result_only_when_it_is_one_whole_finish_event_for_this_pid() {
        let whole = event(finish_head(), b"result");
        let result = own_result(&whole, PID).expect("a whole result for this worker");
        assert_eq!(result.bytes(), &whole[..]);
        assert_eq!(result.head().fd, 7);
        let empty = event(finish_head(), b"");
        assert!(own_result(&empty, PID).is_some(), "a head alone");
        let largest = event(finish_head(), &vec![0; EVENT_SIZE - size_of::<DataHead>()]);
        assert!(own_result(&largest, PID).is_some(), "sizeof(EventData)");

        assert!(own_result(&whole, PID + 1).is_none(), "another worker's");
        assert!(own_result(&whole[..size_of::<DataHead>() - 1], PID).is_none());
        let cut = &whole[..whole.len() - 1];
        assert!(own_result(cut, PID).is_none(), "cut short");
        let longer = [&whole[..], b"\0"].concat();
        assert!(own_result(&longer, PID).is_none(), "bytes past its length");
        let task = DataHead {
            kind: ServerEvent::Task.code(),
            ..finish_head()
        };
        assert!(own_result(&event(task, b"result"), PID).is_none());
        // The extra byte the receive buffer has for it.
        let payload = vec![0; EVENT_SIZE - size_of::<DataHead>() + 1];
        let oversized = event(finish_head(), &payload);
        assert_eq!(oversized.len(), EVENT_SIZE + 1);
        assert!(
            own_result(&oversized, PID).is_none(),
            "longer than an event"
        );
    }

    #[test]
    fn only_results_a_callback_or_coroutine_of_another_process_awaits_are_forwarded() {
        let head = |ext_flags: u16, reserved| DataHead {
            ext_flags,
            reserved,
            ..finish_head()
        };
        let coroutine = TaskFlag::SW_TASK_COROUTINE.bits();
        let callback = TaskFlag::SW_TASK_CALLBACK.bits();
        let nonblock = TaskFlag::SW_TASK_NONBLOCK.bits();
        assert!(awaited_by_another(&head(coroutine, PID), PID + 1));
        assert!(awaited_by_another(&head(callback | nonblock, PID), PID + 1));
        assert!(!awaited_by_another(&head(coroutine, PID), PID), "its own");
        assert!(!awaited_by_another(&head(coroutine, 0), PID), "no source");
        let global = head(nonblock, PID);
        assert!(!awaited_by_another(&global, PID + 1), "onFinish's");
    }

    #[test]
    fn the_queue_takes_a_result_while_it_stays_within_the_limit() {
        assert!(fits(0, 100, 100));
        assert!(!fits(0, 101, 100), "larger than the limit itself");
        assert!(fits(60, 40, 100));
        assert!(!fits(61, 40, 100));
        assert!(!fits(usize::MAX, 1, 100));
        assert!(fits(0, 0, 0));
    }

    #[test]
    fn an_idle_forwarder_is_kept_for_twice_the_exit_wait() {
        assert_eq!(expiry_delay(3), 6000);
        assert_eq!(expiry_delay(0), 1, "SW_TIMER_MIN_MS");
        assert_eq!(expiry_delay(u32::MAX), c_long::from(u32::MAX) * 2000);
    }

    #[test]
    fn a_discarded_queue_counts_its_bytes_and_removes_spilled_files() {
        let path = scratch("spill");
        std::fs::write(&path, b"a large result").unwrap();
        let queue = [event(finish_head(), b"small"), spilled(&path)].concat();
        assert_eq!(discard_queue(&queue), queue.len());
        assert!(!path.exists(), "the spilled result's file");
        assert_eq!(discard_queue(&[]), 0);
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no AF_UNIX sockets")]
    fn a_forwarder_sends_whole_datagrams_and_queues_in_order_once_its_peer_is_full() {
        let path = scratch("peer.sock");
        _ = std::fs::remove_file(&path);
        assert!(Forwarder::connect(&path, PID, 1000).is_none(), "no owner");
        let receiver = UnixDatagram::bind(&path).unwrap();
        receiver.set_nonblocking(true).unwrap();
        let mut forwarder = Forwarder::connect(&path, PID, 1000).expect("a bound owner");
        assert!(!forwarder.registered());
        let result = event(finish_head(), &[b'x'; 1024]);
        assert!(matches!(forwarder.send(&result), Sent::Whole));
        let mut buffer = [0; EVENT_SIZE + 1];
        let received = receiver.recv(&mut buffer).unwrap();
        let read = own_result(&buffer[..received], PID).unwrap();
        assert_eq!(read.bytes(), &result[..]);
        // Nobody reads: the kernel takes some, then the send would block.
        let sent = (0..100_000).find(|_| !matches!(forwarder.send(&result), Sent::Whole));
        assert!(sent.is_some_and(|sent| sent > 0), "room for some, not all");
        assert!(matches!(forwarder.send(&result), Sent::Blocked));

        // What waits leaves oldest first, and the buffer forgets what left.
        let (first, second) = (event(finish_head(), b"first"), event(finish_head(), b"2nd"));
        forwarder.queue.extend_from_slice(&first);
        forwarder.queue.extend_from_slice(&second);
        assert_eq!(forwarder.front(), Some(&first[..]));
        forwarder.pop(first.len());
        assert_eq!(forwarder.front(), Some(&second[..]));
        assert_eq!(forwarder.unsent().len(), second.len());
        forwarder.pop(second.len());
        assert_eq!((forwarder.front(), forwarder.queue.len()), (None, 0));

        drop(receiver);
        let refused = forwarder.send(&result);
        assert!(matches!(refused, Sent::Failed(libc::ECONNREFUSED)));
        drop(forwarder);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no AF_UNIX sockets")]
    fn a_channel_keeps_results_in_order_within_its_limit_and_forgets_a_lost_peer() {
        let path = scratch("channel.sock");
        _ = std::fs::remove_file(&path);
        let receiver = UnixDatagram::bind(&path).unwrap();
        receiver.set_nonblocking(true).unwrap();
        let mut channel = Channel::new();
        let result = event(finish_head(), &[b'x'; 1024]);
        let packed = Packed::from_bytes(&result).unwrap();
        // No owner listens: the result is dropped and nothing is kept.
        channel.forward(packed, |_| None);
        assert!(channel.forwarders.is_empty());
        let mut event_num = 3;
        assert!(channel.drained(&mut event_num));
        assert_eq!(event_num, 3, "no socket of its own to leave out");

        // Without a reactor a blocked forwarder can't wait, so it goes with its queue.
        let mut forwarded = 0;
        while channel.queued_bytes == 0 && forwarded < 100_000 {
            channel.forward(packed, |pid| Forwarder::connect(&path, pid, 1000));
            forwarded += 1;
            if channel.forwarders.is_empty() {
                break;
            }
        }
        assert!(forwarded > 1, "the kernel took the first results");
        assert!(channel.forwarders.is_empty(), "the blocked forwarder left");
        assert_eq!(channel.queued_bytes, 0, "and its queue with it");
        let mut buffer = [0; EVENT_SIZE + 1];
        let mut received = 0;
        while let Ok(len) = receiver.recv(&mut buffer) {
            assert_eq!(&buffer[..len], &result[..]);
            received += 1;
        }
        assert_eq!(received, forwarded - 1, "all but the one that blocked");
        channel.close();
        std::fs::remove_file(path).unwrap();
    }
}
