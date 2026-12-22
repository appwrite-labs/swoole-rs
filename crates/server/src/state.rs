//! The server's Rust-owned state (`Server::state_`: the round-robin counter and the
//! command id counter) and the operations over the rest of `Server` that
//! `master.cc` kept: worker scheduling, commands, the document root, worker counters, aborts, connection iteration, sends, timers
//! and the startup error message.
use core::ffi::c_int;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::OnceLock;

use crate::port_config::PortConfig;
use crate::view::Port;
use std::ffi::CString;
use swoole_rs_corebase::tls::socket_pair::SocketPair;

/// Reactor threads use their IDs as thread keys.
pub(crate) const HEARTBEAT: u64 = u64::MAX;

/// Owned by `Server::state_`, from the constructor to the destructor. Reactor threads
/// share it, so each counter is atomic.
pub struct ServerState {
    /// `worker_round_id`: the next worker `DISPATCH_ROUND` and idle dispatch try.
    round: AtomicU32,
    /// `command_current_id`: the id the next command gets, from 1.
    pub(crate) next_command: AtomicI32,
    /// Each kept in its own allocation, whose address native code and the writers
    /// under the server's own synchronization hold: an `Rc`, never cloned, is never retagged unique.
    config: std::rc::Rc<crate::config::ServerConfig>,
    tables: std::rc::Rc<crate::records::ServerTables>,
    pub(crate) static_config: crate::static_config::Configs,
    pub(crate) commands: std::sync::Mutex<crate::commands::Commands>,
    /// `Server::ports`, which the state deletes as it drops, as `~Server` did.
    pub(crate) ports: Ports,
    /// The on* members and `dispatch_func` (`callbacks.rs`).
    pub(crate) callbacks: crate::callbacks::ServerCallbacks,
    /// `upload_tmp_dir`, the HTTP server's directory for uploaded files
    /// (`None`: `/tmp`), as `set()` gave it.
    upload_tmp_dir: std::sync::Mutex<Option<Box<[u8]>>>,
    /// `task_result_directory_`: where each event worker binds the socket that takes
    /// the task results a replacement received for it. Made in process mode with the
    /// task pool, and removed with it.
    task_result_dir: std::sync::Mutex<Option<std::path::PathBuf>>,
    /// `chroot_`, `user_`, `group_`, `pid_file` and `document_root`, in
    /// [`ServerText`] order. Readers share the value; a write replaces it.
    texts: [std::sync::Mutex<std::sync::Arc<[u8]>>; 5],
    /// `Server::lock_`, the connection list's fd range lock.
    pub(crate) locked: FdLock,
    local_bounds: crate::shared::FdBounds,
    /// The reactor threads and the heartbeat thread, by `start_thread`'s `arg`.
    threads: std::sync::Mutex<Vec<(u64, std::thread::JoinHandle<()>)>>,
    master_shutdown_started: AtomicBool,
    heartbeat_stopped: AtomicBool,
    /// The interface addresses `Server::create` first read (`local_addr`); none before.
    pub(crate) local_addrs: std::sync::OnceLock<crate::local_addr::LocalAddrs>,
    /// `gs->pipe_packet_msg_id`, which numbers every bus's messages: the shared
    /// counter `swr_v1_server_shared_init` returned, mapped as long as the buses use it.
    pub(crate) msg_ids: std::sync::OnceLock<&'static core::sync::atomic::AtomicU64>,
    /// `Server::task_notify_pipes`: a blocking `Pipe` per event worker, which
    /// `task_sync` waits on. Set once, so a pipe lent out stays put; the state's drop
    /// closes them, as `~Server` did.
    task_pipes: OnceLock<Box<[SocketPair]>>,
    /// `Server::worker_pipes`: each event worker's `UnixSocket`, which
    /// the state's drop closes, as `~Server` did.
    #[expect(clippy::vec_box, reason = "a worker holds its pair's address")]
    worker_pipes: std::sync::Mutex<Vec<Box<SocketPair>>>,
    /// Thread mode's factory's manager, from its factory's creation to its deletion.
    pub(crate) thread_manager:
        std::sync::Mutex<Option<std::sync::Arc<crate::thread_mode::ThreadManager>>>,
    /// Unpublished accepted sockets. The mutex transfers exclusive ownership from
    /// the acceptor to the reactor; pipe events carry only the descriptor key.
    pending_connections:
        std::sync::Mutex<Vec<Option<(c_int, swoole_rs_corebase::reactor::OwnedSocket)>>>,
    /// `Server::reactor_thread_barrier`.
    pub(crate) reactor_thread_barrier: swoole_rs_corebase::locks::Barrier,
}

/// A port's place in [`Ports`], set once.
type Slot = OnceLock<Box<PortConfig>>;

/// `Server::ports`: the listen ports in listen order, each owned from its push to the
/// state's drop. Append-only, in chunks that never move, so a [`Port`] lent out stays
/// valid while more ports are added, as upstream's `ListenPort *`s did.
#[derive(Default)]
pub struct Ports {
    /// Chunk `k` holds ports `2^k - 1` to `2^(k+1) - 2`: sixteen hold 65,535, more than
    /// `add_port` allows.
    chunks: [OnceLock<Box<[Slot]>>; 16],
    /// How many are pushed: every port below it is set before the count is published.
    len: AtomicUsize,
    /// Held by a push.
    push: std::sync::Mutex<()>,
}

impl Ports {
    /// The chunk and the slot in it of port `index`.
    fn slot(index: usize) -> (usize, usize) {
        let n = index + 1;
        let chunk = usize::try_from(n.ilog2()).unwrap_or(0);
        (chunk, n - (1 << chunk))
    }

    /// How many ports the server has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len.load(Ordering::Acquire)
    }

    /// Whether the server has no port.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `ports[index]`, or `None` past the last.
    #[must_use]
    #[inline]
    pub fn get(&self, index: usize) -> Option<Port<'_>> {
        if index >= self.len() {
            return None;
        }
        let (chunk, at) = Self::slot(index);
        let port = self.chunks.get(chunk)?.get()?.get(at)?.get()?;
        Some(Port::from(&**port))
    }

    /// The ports in listen order.
    #[must_use]
    pub fn iter(&self) -> PortsIter<'_> {
        PortsIter {
            ports: self,
            range: 0..self.len(),
        }
    }

    /// The last port added.
    #[must_use]
    pub fn last(&self) -> Option<Port<'_>> {
        self.get(self.len().checked_sub(1)?)
    }

    /// `ports.push_back(port)`: the list owns the port from now on, and the port's
    /// `object_id` is the new count.
    pub(crate) fn push(&self, mut port: Box<PortConfig>) -> Port<'_> {
        let push = lock(&self.push);
        let index = self.len.load(Ordering::Relaxed);
        port.object_id = u16::try_from(index + 1).unwrap_or(u16::MAX);
        let (chunk, at) = Self::slot(index);
        let Some(slots) = self.chunks.get(chunk) else {
            swoole_rs_corebase::fatal("more ports than the list holds");
        };
        let slots = slots.get_or_init(|| (0..1 << chunk).map(|_| OnceLock::new()).collect());
        if slots.get(at).is_none_or(|slot| slot.set(port).is_err()) {
            swoole_rs_corebase::fatal("a port slot is taken");
        }
        self.len.store(index + 1, Ordering::Release);
        drop(push);
        self.get(index)
            .unwrap_or_else(|| swoole_rs_corebase::fatal("a pushed port is not listed"))
    }

    /// The ports, which the list no longer holds.
    fn drain(&mut self) -> impl Iterator<Item = Box<PortConfig>> {
        *self.len.get_mut() = 0;
        self.chunks
            .iter_mut()
            .filter_map(OnceLock::take)
            .flat_map(|slots| slots.into_iter().filter_map(OnceLock::into_inner))
    }
}

/// [`Ports::iter`]: the ports listed when it began.
pub struct PortsIter<'a> {
    ports: &'a Ports,
    range: core::ops::Range<usize>,
}

impl<'a> Iterator for PortsIter<'a> {
    type Item = Port<'a>;

    fn next(&mut self) -> Option<Port<'a>> {
        self.ports.get(self.range.next()?)
    }
}

impl DoubleEndedIterator for PortsIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.ports.get(self.range.next_back()?)
    }
}

impl<'a> IntoIterator for &'a Ports {
    type Item = Port<'a>;
    type IntoIter = PortsIter<'a>;

    fn into_iter(self) -> PortsIter<'a> {
        self.iter()
    }
}

/// Serializes changes to the connection list's descriptor range with scan snapshots.
#[derive(Default)]
pub(crate) struct FdLock(std::sync::Mutex<()>);

impl FdLock {
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        lock(&self.0)
    }
}

/// The server's text members, `ServerState::texts`' slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerText {
    Chroot,
    User,
    Group,
    PidFile,
    DocumentRoot,
}

impl Default for ServerState {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerState {
    pub(crate) fn new() -> Self {
        Self::with(
            crate::config::ServerConfig::default(),
            crate::records::ServerTables::default(),
        )
    }

    /// A state that owns `config` and `tables`, so neither pointer is ever null.
    pub(crate) fn with(
        config: crate::config::ServerConfig,
        tables: crate::records::ServerTables,
    ) -> Self {
        Self {
            round: AtomicU32::new(0),
            next_command: AtomicI32::new(1),
            config: std::rc::Rc::new(config),
            tables: std::rc::Rc::new(tables),
            static_config: std::sync::OnceLock::new(),
            commands: std::sync::Mutex::new(crate::commands::Commands::new()),
            ports: Ports::default(),
            callbacks: crate::callbacks::ServerCallbacks::new(),
            upload_tmp_dir: std::sync::Mutex::new(None),
            task_result_dir: std::sync::Mutex::new(None),
            texts: Default::default(),
            locked: FdLock::default(),
            local_bounds: crate::shared::FdBounds::default(),
            threads: std::sync::Mutex::new(Vec::new()),
            master_shutdown_started: AtomicBool::new(false),
            heartbeat_stopped: AtomicBool::new(false),
            local_addrs: std::sync::OnceLock::new(),
            msg_ids: std::sync::OnceLock::new(),
            task_pipes: OnceLock::new(),
            worker_pipes: std::sync::Mutex::new(Vec::new()),
            thread_manager: std::sync::Mutex::new(None),
            pending_connections: std::sync::Mutex::default(),
            reactor_thread_barrier: swoole_rs_corebase::locks::Barrier::new(),
        }
    }

    /// Publish only the pending ownership; no session or connection slot is active.
    pub(crate) fn queue_connection(
        &self,
        server_fd: c_int,
        socket: swoole_rs_corebase::reactor::OwnedSocket,
    ) {
        let index = usize::try_from(socket.socket().fd()).unwrap_or_default();
        let mut pending = lock(&self.pending_connections);
        if pending.len() <= index {
            pending.resize_with(index + 1, || None);
        }
        let slot = pending
            .get_mut(index)
            .unwrap_or_else(|| swoole_rs_corebase::fatal("pending table lacks the accepted fd"));
        debug_assert!(slot.is_none(), "an accepted descriptor has only one owner");
        *slot = Some((server_fd, socket));
    }

    /// The receiving reactor, or discard path, takes the sole socket owner once.
    pub(crate) fn take_connection(
        &self,
        fd: c_int,
    ) -> Option<(c_int, swoole_rs_corebase::reactor::OwnedSocket)> {
        lock(&self.pending_connections)
            .get_mut(usize::try_from(fd).ok()?)
            .and_then(Option::take)
    }

    /// After all producers and consumers stop, take every unconsumed socket.
    pub(crate) fn drain_connections(
        &self,
    ) -> impl Iterator<Item = (c_int, swoole_rs_corebase::reactor::OwnedSocket)> {
        core::mem::take(&mut *lock(&self.pending_connections))
            .into_iter()
            .flatten()
    }

    /// `new UnixSocket(true, SOCK_DGRAM)` for `worker`'s pipes: false, closing it,
    /// when the pair isn't ready.
    pub(crate) fn push_worker_pipe(
        &self,
        worker: swoole_rs_corebase::process::worker_record::Worker<'_>,
    ) -> bool {
        let mut pair = Box::new(swoole_rs_corebase::tls::socket_pair::unix_socket(
            true,
            libc::SOCK_DGRAM,
        ));
        let (master, end) = pair.raw_ends();
        if master.is_null() || end.is_null() {
            swoole_rs_corebase::tls::socket_pair::drop(&mut pair);
            return false;
        }
        let mut pipes = lock(&self.worker_pipes);
        pipes.push(pair);
        // The box keeps the pair at this address while the list owns it.
        let pipe = pipes
            .last_mut()
            .map_or(core::ptr::null_mut(), |pair| &raw mut **pair);
        // SAFETY: the two ends of the boxed pair the server's list now owns, which
        // the state keeps for as long as the server has its workers.
        unsafe { worker.set_pipes(pipe.cast(), master.cast(), end.cast()) };
        true
    }

    /// `task_notify_pipes.emplace_back(new Pipe(true))` for each of `count` workers:
    /// Publish the pipes only once all are open and the task workers initialize.
    pub(crate) fn open_task_pipes(&self, count: u32, init: impl FnOnce() -> bool) -> bool {
        let mut pipes = Vec::new();
        let ready = (0..count).all(|_| {
            let pair = swoole_rs_corebase::tls::socket_pair::pipe(true);
            let ready = pair.master_end().is_some() && pair.worker_end().is_some();
            pipes.push(pair);
            ready
        }) && init();
        if ready {
            pipes = match self.task_pipes.set(pipes.into_boxed_slice()) {
                Ok(()) => return true,
                Err(existing) => existing.into_vec(),
            };
        }
        for pipe in &mut pipes {
            swoole_rs_corebase::tls::socket_pair::drop(pipe);
        }
        ready
    }

    /// `task_notify_pipes.at(index)`, or `None` past the end.
    pub(crate) fn task_pipe(&self, index: usize) -> Option<&SocketPair> {
        self.task_pipes.get()?.get(index)
    }

    fn slot(&self, kind: ServerText) -> &std::sync::Mutex<std::sync::Arc<[u8]>> {
        let [chroot, user, group, pid_file, document_root] = &self.texts;
        match kind {
            ServerText::Chroot => chroot,
            ServerText::User => user,
            ServerText::Group => group,
            ServerText::PidFile => pid_file,
            ServerText::DocumentRoot => document_root,
        }
    }

    /// Text member `kind`.
    pub(crate) fn text(&self, kind: ServerText) -> std::sync::Arc<[u8]> {
        std::sync::Arc::clone(&lock(self.slot(kind)))
    }

    /// Sets text member `kind`.
    pub(crate) fn set_text(&self, kind: ServerText, value: &[u8]) {
        *lock(self.slot(kind)) = value.into();
    }

    /// `Server::set_document_root(path)`: the path's real path, if it exists.
    pub(crate) fn set_document_root(&self, path: &[u8]) -> bool {
        use std::os::unix::ffi::OsStrExt;
        /// `SW_LOG_WARNING`.
        use swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING as LOG_WARNING;
        let origin = c"Server::set_document_root";
        if path.len() > usize::try_from(libc::PATH_MAX).unwrap_or(usize::MAX) {
            let code = swoole_rs_error::ErrorCode::SW_ERROR_NAME_TOO_LONG as c_int;
            let m = format_args!(
                "The length of document_root must be less than {}",
                libc::PATH_MAX
            );
            swoole_rs_corebase::log::error_log(LOG_WARNING, code, origin, m);
            return false;
        }
        // `realpath` reads the path up to its first NUL.
        let path = path.split(|byte| *byte == 0).next().unwrap_or_default();
        let real = std::fs::canonicalize(std::ffi::OsStr::from_bytes(path));
        let Ok(real) = real else {
            let code = swoole_rs_error::ErrorCode::SW_ERROR_DIR_NOT_EXIST as c_int;
            let m = format_args!(
                "document_root[{}] does not exist",
                String::from_utf8_lossy(path)
            );
            swoole_rs_corebase::log::error_log(LOG_WARNING, code, origin, m);
            return false;
        };
        self.set_text(ServerText::DocumentRoot, real.as_os_str().as_bytes());
        true
    }

    /// `swoole_set_isolation(group_, user_, chroot_)` for a process worker.
    #[must_use]
    pub(crate) fn set_isolation(&self) -> bool {
        use swoole_rs_corebase::log::{self, LogLevel::SW_LOG_WARNING};
        let [Ok(group), Ok(user), Ok(root)] =
            [ServerText::Group, ServerText::User, ServerText::Chroot]
                .map(|kind| CString::new(&*self.text(kind)))
        else {
            log::error_log(
                SW_LOG_WARNING,
                libc::EINVAL,
                c"swoole_set_isolation",
                format_args!("isolation settings must not contain null bytes"),
            );
            return false;
        };
        swoole_rs_corebase::ossupport::set_isolation(&group, &user, &root)
    }

    /// Starts a thread of `serv`, whose state this is, running `body`, which owns
    /// what it reads of the server (a share); `take_thread(arg)` hands it back. A
    /// thread that can't start aborts, as `std::thread`'s uncaught `system_error` does.
    pub(crate) fn start_thread(
        serv: crate::view::Server<'_>,
        arg: u64,
        body: impl FnOnce() + Send + 'static,
    ) {
        let thread = std::thread::Builder::new().spawn(body);
        let Ok(thread) = thread else {
            swoole_rs_corebase::fatal("a server thread can't start");
        };
        serv.state()
            .threads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((arg, thread));
    }

    /// Only the first shutdown signal starts the master deadline and callbacks.
    pub(crate) fn begin_master_shutdown(&self) -> bool {
        !self.master_shutdown_started.swap(true, Ordering::Relaxed)
    }

    pub(crate) fn start_heartbeat(
        serv: crate::view::Server<'_>,
        body: impl FnOnce() + Send + 'static,
    ) {
        serv.state()
            .heartbeat_stopped
            .store(false, Ordering::Release);
        Self::start_thread(serv, HEARTBEAT, body);
    }

    pub(crate) fn join_heartbeat(&self) {
        if let Some(heartbeat) = self.take_thread(HEARTBEAT) {
            self.heartbeat_stopped.store(true, Ordering::Release);
            heartbeat.thread().unpark();
            heartbeat.join().unwrap_or_default();
        }
    }

    pub(crate) fn heartbeat_running(&self) -> bool {
        self.running() && !self.heartbeat_stopped.load(Ordering::Acquire)
    }

    /// The running thread `start_thread` started with `arg`, if any.
    pub(crate) fn take_thread(&self, arg: u64) -> Option<std::thread::JoinHandle<()>> {
        let mut threads = self
            .threads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let index = threads.iter().position(|(id, _)| *id == arg)?;
        Some(threads.swap_remove(index).1)
    }

    /// `serv->running`.
    pub(crate) fn running(&self) -> bool {
        self.config_ref().running.load(Ordering::Acquire)
    }

    /// `serv->running = running`, seen by every thread's next [`Self::running`].
    pub(crate) fn set_running(&self, running: bool) {
        self.config_ref().running.store(running, Ordering::Release);
    }

    /// The configuration's address, which tests write through.
    #[cfg(test)]
    pub(crate) fn config(&self) -> *mut crate::config::ServerConfig {
        std::rc::Rc::as_ptr(&self.config).cast_mut()
    }

    pub(crate) fn tables(&self) -> *mut crate::records::ServerTables {
        std::rc::Rc::as_ptr(&self.tables).cast_mut()
    }

    /// The configuration, which native code writes only before the server
    /// starts or under the server's own synchronization.
    pub(crate) fn config_ref(&self) -> &crate::config::ServerConfig {
        &self.config
    }

    /// BASE workers inherit a private connection table and bounds at fork.
    pub(crate) fn fd_bounds<'a>(
        &'a self,
        shared: &'a crate::ServerCounters,
    ) -> &'a crate::shared::FdBounds {
        if self.config_ref().mode_ == crate::Mode::Base {
            &self.local_bounds
        } else {
            &shared.bounds
        }
    }

    /// A scan's fixed descriptor range, copied under the accept/close bounds lock.
    /// The caller holds no lock while visiting slots or running callbacks.
    pub(crate) fn connection_fds(&self) -> Option<core::ops::RangeInclusive<c_int>> {
        let shared = &crate::shared::ServerShared::of_state(self)?.counters;
        let _guard = self.locked.lock();
        let bounds = self.fd_bounds(shared);
        Some(bounds.min_fd()..=bounds.max_fd())
    }

    /// The table view, written as `config_ref` says.
    pub(crate) fn tables_ref(&self) -> &crate::records::ServerTables {
        &self.tables
    }

    #[cfg(test)]
    pub(crate) fn with_tables(tables: crate::records::ServerTables) -> Self {
        Self::with(crate::config::ServerConfig::default(), tables)
    }

    /// `upload_tmp_dir = dir`; only before the server starts.
    pub(crate) fn set_upload_tmp_dir(&self, dir: &[u8]) {
        *self
            .upload_tmp_dir
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(dir.into());
    }

    /// `upload_tmp_dir.c_str()`: the directory up to its first NUL, copied under its lock.
    pub(crate) fn upload_tmp_dir(&self) -> CString {
        let dir = self
            .upload_tmp_dir
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        c_path(dir.as_deref().unwrap_or(b"/tmp"))
    }

    /// `Server::create_task_result_directory(uid, gid)`: a directory of this server's
    /// own under `/tmp`, given to `owner` when the workers run as another user.
    pub(crate) fn create_task_result_dir(&self, owner: Option<(u32, u32)>) -> bool {
        let Some(dir) = make_task_result_dir() else {
            return false;
        };
        let owned = owner
            .is_none_or(|(uid, gid)| std::os::unix::fs::chown(&dir, Some(uid), Some(gid)).is_ok());
        *lock(&self.task_result_dir) = Some(dir);
        if !owned {
            self.destroy_task_result_dir();
        }
        owned
    }

    /// `Server::destroy_task_result_directory()`: the sockets left in the directory,
    /// then the directory.
    pub(crate) fn destroy_task_result_dir(&self) {
        let Some(dir) = lock(&self.task_result_dir).take() else {
            return;
        };
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if !entry.file_name().as_encoded_bytes().starts_with(b".") {
                _ = std::fs::remove_file(entry.path());
            }
        }
        _ = std::fs::remove_dir(dir);
    }

    /// `Server::get_task_result_socket_path(pid)`; none without the directory.
    pub(crate) fn task_result_socket(&self, pid: c_int) -> Option<std::path::PathBuf> {
        let dir = lock(&self.task_result_dir);
        dir.as_deref().map(|dir| task_result_socket(dir, pid))
    }

    /// The master's pid in the pid file, when there is one.
    pub(crate) fn write_pid(&self) {
        let file = self.text(ServerText::PidFile);
        if !file.is_empty() {
            let pid = std::process::id().cast_signed().to_string();
            swoole_rs_corebase::ossupport::file_put_contents(&c_path(&file), pid.as_bytes());
        }
    }

    /// The pid file removed, when there is one.
    pub(crate) fn unlink_pid(&self) {
        let file = self.text(ServerText::PidFile);
        if !file.is_empty() {
            _ = swoole_rs_corebase::sys::unlink(&c_path(&file));
        }
    }

    /// The round before this call; it wraps as `sw_atomic_fetch_add` does.
    pub(crate) fn next_round(&self) -> u32 {
        self.round.fetch_add(1, Ordering::SeqCst)
    }
}

/// `text.c_str()`: the bytes up to the first NUL.
fn c_path(text: &[u8]) -> CString {
    let end = text
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(text.len());
    CString::new(text.get(..end).unwrap_or_default()).unwrap_or_default()
}

/// A new server's records, before a state owns them: the defaults and an empty
/// worker registry.
pub(crate) fn fresh_records() -> (crate::config::ServerConfig, crate::records::ServerTables) {
    let config = crate::config::ServerConfig {
        worker_registry: Some(Box::default()),
        ..Default::default()
    };
    (config, crate::records::ServerTables::default())
}

/// The state of a server with these records.
pub(crate) fn boxed(
    config: crate::config::ServerConfig,
    tables: crate::records::ServerTables,
) -> Box<ServerState> {
    Box::new(ServerState::with(config, tables))
}

#[cfg(test)]
pub(crate) use tests::TestServer;

/// `<directory>/<pid>.sock`.
fn task_result_socket(dir: &std::path::Path, pid: c_int) -> std::path::PathBuf {
    dir.join(format!("{pid}.sock"))
}

/// `mkdtemp("/tmp/swoole.task-result.XXXXXX")`: a new directory only its owner can
/// use, or none when it can't be made.
fn make_task_result_dir() -> Option<std::path::PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    // A taken name is drawn again, as mkdtemp does.
    for _ in 0..64 {
        let mut suffix = [0; 7];
        swoole_rs_corebase::swoole_random_string(&mut suffix);
        let name = suffix.split_last().map_or(&[][..], |(_, name)| name);
        let dir = format!("/tmp/swoole.task-result.{}", name.escape_ascii());
        match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Some(dir.into()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return None,
        }
    }
    None
}

/// Recover the state's mutex guard if a previous holder unwound.
fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Drop for ServerState {
    fn drop(&mut self) {
        // Normal shutdown already counted and drained these. Failed startup still
        // closes any unconsumed descriptors before freeing their ports and SSL contexts.
        let pending = self
            .pending_connections
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (_, socket) in core::mem::take(pending).into_iter().flatten() {
            swoole_rs_corebase::tls::upstream::socket_free(Some(socket));
        }
        // `~Server` closes `task_notify_pipes` and `worker_pipes`.
        {
            let worker = self.worker_pipes.get_mut();
            let worker = worker.unwrap_or_else(std::sync::PoisonError::into_inner);
            let task = self
                .task_pipes
                .get_mut()
                .into_iter()
                .flat_map(|pipes| pipes.iter_mut());
            for pipe in task.chain(worker.iter_mut().map(|pipe| &mut **pipe)) {
                swoole_rs_corebase::tls::socket_pair::drop(pipe);
            }
        }
        for port in self.ports.drain() {
            port.delete();
        }
        // The tables' message bus numbers its messages from a counter in the shared
        // record, so the tables go first.
        drop(core::mem::replace(
            &mut self.tables,
            std::rc::Rc::new(crate::records::ServerTables::default()),
        ));
        // The state's own configuration, so nothing borrows its shared record.
        if let Some(config) = std::rc::Rc::get_mut(&mut self.config) {
            config.gs.free();
        }
    }
}

/// `Server::get_startup_error_message`: the last error message, or the last error
/// code as text when there is no message.
pub(crate) fn startup_error(message: CString, code: c_int) -> CString {
    if !message.is_empty() || code <= 0 {
        return message;
    }
    CString::new(code.to_string()).unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    impl ServerState {
        /// The configuration, to write: borrowing the state whole, so no reference
        /// this state lent is live.
        fn config_mut(&mut self) -> &mut crate::config::ServerConfig {
            std::rc::Rc::get_mut(&mut self.config).expect("a state's own configuration")
        }

        /// The table view, to write, as [`Self::config_mut`].
        fn tables_mut(&mut self) -> &mut crate::records::ServerTables {
            std::rc::Rc::get_mut(&mut self.tables).expect("a state's own tables")
        }
    }

    /// A new server's state and the head a `Server *` points at, owned by a test: its
    /// views borrow it, and its writes take it whole.
    pub(crate) struct TestServer {
        head: Box<crate::view::Fields>,
        // Not a `Box`: moving one asserts it unique, which would leave `head` stale.
        state: std::rc::Rc<ServerState>,
    }

    impl TestServer {
        /// A server with a new server's records.
        pub(crate) fn new() -> Self {
            let (config, tables) = fresh_records();
            Self::of(boxed(config, tables))
        }

        /// A server with these tables.
        pub(crate) fn with_tables(tables: crate::records::ServerTables) -> Self {
            Self::of(Box::new(ServerState::with_tables(tables)))
        }

        fn of(state: Box<ServerState>) -> Self {
            let state = std::rc::Rc::from(state);
            let head = Box::new(crate::view::Fields::of(&state));
            Self { head, state }
        }

        pub(crate) fn serv(&self) -> crate::view::Server<'_> {
            // SAFETY: the head of a live server, which this value owns for the borrow.
            unsafe { crate::view::Server::from_raw((&raw const *self.head).cast_mut().cast()) }
        }

        pub(crate) fn state(&self) -> &ServerState {
            &self.state
        }

        pub(crate) fn port_mut(&mut self, index: usize) -> &mut PortConfig {
            let (chunk, at) = Ports::slot(index);
            self.state_mut().ports.chunks[chunk].get_mut().unwrap()[at]
                .get_mut()
                .unwrap()
        }

        pub(crate) fn config_mut(&mut self) -> &mut crate::config::ServerConfig {
            self.state_mut().config_mut()
        }

        pub(crate) fn tables_mut(&mut self) -> &mut crate::records::ServerTables {
            self.state_mut().tables_mut()
        }

        fn state_mut(&mut self) -> &mut ServerState {
            std::rc::Rc::get_mut(&mut self.state).expect("a test's own state")
        }
    }

    impl Drop for TestServer {
        /// As a server's owner does: this thread's reactor holds it no more.
        fn drop(&mut self) {
            crate::reactor_handle::release_server(self.serv());
        }
    }

    #[test]
    fn document_root_is_the_real_path() {
        let state = ServerState::new();
        let dir = std::env::temp_dir().join(format!("swoole-rs-root-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        let dotted = dir.join("inner/..");
        assert!(state.set_document_root(dotted.to_str().unwrap().as_bytes()));
        let real = std::fs::canonicalize(&dir).unwrap();
        assert_eq!(
            &*state.text(ServerText::DocumentRoot),
            real.to_str().unwrap().as_bytes(),
            "the real path"
        );
        let mut nul = real.to_str().unwrap().as_bytes().to_vec();
        nul.extend_from_slice(b"\0/ignored");
        assert!(state.set_document_root(&nul), "read up to the first NUL");
        assert!(!state.set_document_root(b"/does/not/exist/swoole-rs"));
        let long = vec![b'a'; usize::try_from(libc::PATH_MAX).unwrap() + 1];
        assert!(!state.set_document_root(&long), "too long");
        assert_eq!(
            &*state.text(ServerText::DocumentRoot),
            real.to_str().unwrap().as_bytes(),
            "failures keep the root"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn task_result_sockets_are_named_by_pid_in_the_servers_own_directory() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::path::Path::new("/tmp/swoole.task-result.AbC123");
        let socket = task_result_socket(dir, 4321);
        assert_eq!(
            socket.to_str(),
            Some("/tmp/swoole.task-result.AbC123/4321.sock")
        );

        let state = ServerState::new();
        assert_eq!(state.task_result_socket(1), None, "no directory yet");
        state.destroy_task_result_dir();
        assert!(state.create_task_result_dir(None));
        let socket = state.task_result_socket(1).unwrap();
        let dir = socket.parent().unwrap().to_owned();
        let name = dir.to_str().unwrap();
        let suffix = name.strip_prefix("/tmp/swoole.task-result.").unwrap();
        assert!(suffix.len() == 6 && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric()));
        assert_eq!(socket, dir.join("1.sock"));
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "its owner's alone");
        // Sockets left behind go with the directory; a dot file would keep it.
        std::fs::write(&socket, b"").unwrap();
        state.destroy_task_result_dir();
        assert!(!dir.exists());
        assert_eq!(state.task_result_socket(1), None);
    }

    #[test]
    fn startup_error_falls_back_to_the_code() {
        let text = |message: &std::ffi::CStr, code| startup_error(message.to_owned(), code);
        assert_eq!(text(c"bind failed", 98), c"bind failed");
        assert_eq!(text(c"", 1004), c"1004");
        assert_eq!(text(c"", 0), c"");
    }

    #[test]
    fn state_round_trips() {
        assert_eq!(TestServer::new().state().next_round(), 0);
    }

    #[test]
    fn worker_settings_use_the_full_input() {
        let state = ServerState::new();
        assert!(state.set_isolation());
        for field in [ServerText::Group, ServerText::User, ServerText::Chroot] {
            state.set_text(field, b"invalid\0value");
            assert!(!state.set_isolation());
            state.set_text(field, b"");
        }
    }

    #[test]
    fn texts_and_the_lock_are_answered_without_native() {
        let state = ServerState::new();
        state.set_text(ServerText::DocumentRoot, b"/srv/www");
        assert_eq!(&*state.text(ServerText::DocumentRoot), b"/srv/www");
        assert_eq!(&*state.text(ServerText::PidFile), b"");

        let lock = std::sync::Arc::new(FdLock::default());
        let guard = lock.lock();
        let (ready, attempts) = std::sync::mpsc::channel();
        let waiters: Vec<_> = (0..2)
            .map(|_| {
                let lock = std::sync::Arc::clone(&lock);
                let ready = ready.clone();
                std::thread::spawn(move || {
                    assert!(matches!(
                        lock.0.try_lock(),
                        Err(std::sync::TryLockError::WouldBlock)
                    ));
                    ready.send(()).unwrap();
                    drop(ready);
                    drop(lock.lock());
                })
            })
            .collect();
        drop(ready);
        for _ in 0..2 {
            attempts.recv().unwrap();
        }
        assert!(
            !waiters.iter().any(std::thread::JoinHandle::is_finished),
            "the lock is held"
        );
        drop(guard);
        for waiter in waiters {
            waiter.join().unwrap();
        }
        assert!(lock.0.try_lock().is_ok(), "free, no waiters");
    }

    #[test]
    fn the_pid_file_is_written_then_unlinked() {
        // What swoole_init sets.
        swoole_rs_corebase::swr_v1_core_set_max_file_content(64 * 1024 * 1024);
        let state = ServerState::new();
        // No pid_file: neither touches the file system.
        state.write_pid();
        state.unlink_pid();
        let path = std::env::temp_dir().join(format!("swoole-rs-pid-{}", std::process::id()));
        let bytes = path.to_str().unwrap().as_bytes();
        state.set_text(ServerText::PidFile, bytes);
        state.write_pid();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            std::process::id().to_string()
        );
        state.unlink_pid();
        assert!(!path.exists());
    }
}
