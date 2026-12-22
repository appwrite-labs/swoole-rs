//! Rust-owned configuration and native-object loans for one Server.
//!
//! C++ retains borrowed reference views for the original embedding API. The
//! configuration allocation and defaults belong to `ServerState`; Rust server
//! operations read these records directly, without per-field native callbacks.
use core::ffi::{c_int, c_void};
use core::sync::atomic::{
    AtomicBool, AtomicI32, AtomicI64, AtomicU8, AtomicU16, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::Relaxed,
};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::constants::{SW_COMPRESSION_MIN_LENGTH_DEFAULT, SW_Z_BEST_SPEED};
use swoole_rs_corebase::worker_registry::WorkerRegistry;

/// A value a [`Setting`] holds, and the atomic of its layout that holds it.
pub trait Plain: Copy {
    type Atomic;
    fn atomic(self) -> Self::Atomic;
    fn load(atomic: &Self::Atomic) -> Self;
    fn store(atomic: &Self::Atomic, value: Self);
}

macro_rules! plain {
    ($($value:ty => $atomic:ty;)*) => {$(
        impl Plain for $value {
            type Atomic = $atomic;
            fn atomic(self) -> $atomic {
                <$atomic>::new(self)
            }
            fn load(atomic: &$atomic) -> Self {
                atomic.load(Relaxed)
            }
            fn store(atomic: &$atomic, value: Self) {
                atomic.store(value, Relaxed);
            }
        }
    )*};
}

plain! {
    bool => AtomicBool;
    u8 => AtomicU8;
    u16 => AtomicU16;
    i32 => AtomicI32;
    u32 => AtomicU32;
    u64 => AtomicU64;
    usize => AtomicUsize;
}

/// A `double` setting, kept as its bits.
impl Plain for f64 {
    type Atomic = AtomicU64;
    fn atomic(self) -> AtomicU64 {
        AtomicU64::new(self.to_bits())
    }
    fn load(atomic: &AtomicU64) -> Self {
        Self::from_bits(atomic.load(Relaxed))
    }
    fn store(atomic: &AtomicU64, value: Self) {
        atomic.store(value.to_bits(), Relaxed);
    }
}

/// A server setting: written through `&` while the server is configured and
/// read by every thread once it runs, so an atomic, read and written relaxed.
/// It is laid out as the value it holds.
#[repr(transparent)]
pub struct Setting<T: Plain>(T::Atomic);

impl<T: Plain> Setting<T> {
    pub fn new(value: T) -> Self {
        Self(value.atomic())
    }

    #[inline]
    pub fn get(&self) -> T {
        T::load(&self.0)
    }

    #[inline]
    pub fn set(&self, value: T) {
        T::store(&self.0, value);
    }
}

/// A port field no atomic holds (a struct native code reads by reference, or an
/// owner), written through `&` while the port is configured. Reads copy and
/// writes replace, so no reference into it outlives a call; the port's own
/// synchronization ([`crate::view::Port::from_raw`]) keeps writers apart from
/// readers, as for every other setting. It is laid out as the value it holds.
#[repr(transparent)]
pub struct Shared<T>(core::cell::Cell<T>);

impl<T> Shared<T> {
    pub const fn new(value: T) -> Self {
        Self(core::cell::Cell::new(value))
    }

    #[inline]
    pub fn get(&self) -> T
    where
        T: Copy,
    {
        self.0.get()
    }

    /// The value before `value`, which the caller drops once the cell holds `value`.
    #[must_use]
    pub fn replace(&self, value: T) -> T {
        self.0.replace(value)
    }

    pub fn set(&self, value: T) {
        drop(self.replace(value));
    }

    /// `f` over a copy, which then replaces the value.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R
    where
        T: Copy,
    {
        let mut value = self.get();
        let result = f(&mut value);
        self.set(value);
        result
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.0.get_mut()
    }

    /// The value's address, which native code reads and writes by reference.
    pub const fn as_ptr(&self) -> *mut T {
        self.0.as_ptr()
    }
}

/// A value set while the server or a port is configured and read by every thread
/// once it runs. A reader takes its own reference under the lock and a write swaps
/// it, so neither sees a value the other frees. A thin box: native code's mirror
/// holds a `void *` here.
#[repr(transparent)]
pub struct Published<T>(Box<std::sync::Mutex<Option<std::sync::Arc<T>>>>);

impl<T> Default for Published<T> {
    fn default() -> Self {
        Self(Box::default())
    }
}

impl<T> Published<T> {
    #[must_use]
    pub fn get(&self) -> Option<std::sync::Arc<T>> {
        self.slot().clone()
    }

    /// Publishes `value`, or none, and hands back the one it replaces, for the
    /// caller to drop once the lock is released.
    #[must_use]
    pub fn replace(&self, value: Option<T>) -> Option<std::sync::Arc<T>> {
        core::mem::replace(&mut *self.slot(), value.map(std::sync::Arc::new))
    }

    /// Publishes `value`; the one it replaces drops once the lock is released.
    pub fn set(&self, value: T) {
        drop(self.replace(Some(value)));
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<std::sync::Arc<T>>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The independently configurable server fields and borrowed native handles.
pub struct ServerConfig {
    pub reactor_num: Setting<u16>,
    pub worker_num: Setting<u32>,
    pub dgram_port_num: Setting<u8>,
    pub dispatch_mode: Setting<DispatchMode>,
    /// Set and cleared by whichever thread dispatches, so an atomic.
    pub scheduler_warning: AtomicBool,
    pub max_request: Setting<u32>,
    pub max_request_grace: Setting<u32>,
    pub max_wait_time: Setting<u32>,
    pub worker_max_concurrency: Setting<u32>,
    pub daemonize: Setting<bool>,
    pub have_dgram_sock: Setting<bool>,
    pub have_stream_sock: Setting<bool>,
    pub open_cpu_affinity: Setting<bool>,
    pub disable_notify: Setting<bool>,
    pub discard_timeout_request: Setting<bool>,
    pub http_parse_cookie: Setting<bool>,
    pub http_parse_post: Setting<bool>,
    pub http_parse_files: Setting<bool>,
    pub http_compression: Setting<bool>,
    pub http2_cancel_on_stream_reset: Setting<bool>,
    pub websocket_compression: Setting<bool>,
    pub enable_static_handler: Setting<bool>,
    pub http_autoindex: Setting<bool>,
    pub enable_unsafe_event: Setting<bool>,
    pub enable_delay_receive: Setting<bool>,
    /// Deliver empty datagrams to the native packet handler.
    pub enable_empty_packet: Setting<bool>,
    pub enable_reuse_port: Setting<bool>,
    pub reload_async: Setting<bool>,
    pub event_object: Setting<bool>,
    pub task_object: Setting<bool>,
    pub task_enable_coroutine: Setting<bool>,
    pub send_yield: Setting<bool>,
    pub enable_coroutine: Setting<bool>,
    pub single_thread: Setting<bool>,
    /// Cleared by whichever thread stops the server while the others read it
    /// ([`crate::ServerState::running`]).
    pub running: AtomicBool,
    /// The CPUs `cpu_affinity_ignore` leaves workers; none for every CPU.
    pub cpu_affinity_available: Published<Vec<c_int>>,
    pub pipe_command: CommandPipe,
    pub send_timeout: Setting<f64>,
    pub heartbeat_check_interval: Setting<u16>,
    /// `time_t`, reset with `scheduler_warning` by whichever thread dispatches.
    pub warning_time: AtomicI64,
    pub timezone_: libc::c_long,
    /// Armed and deleted by the master (or a base-mode worker) after its threads
    /// start, so an atomic; only that thread uses the node.
    pub master_timer: swoole_rs_corebase::timer_key::AtomicHeld,
    /// Armed by the heartbeat thread (or a single-threaded reactor), as `master_timer`.
    pub heartbeat_timer: swoole_rs_corebase::timer_key::AtomicHeld,
    pub output_buffer_size: Setting<u32>,
    pub input_buffer_size: Setting<u32>,
    pub max_queued_bytes: Setting<u32>,
    /// Raised at start, by whichever factory starts; read through [`Self::ipc_max_size`].
    pub ipc_max_size: AtomicU32,
    pub private_data_1: *mut c_void,
    pub private_data_2: *mut c_void,
    /// The `dispatch_func` callable's owner, which phpserver sets and downcasts.
    pub private_data_3: Published<Box<dyn core::any::Any>>,
    pub private_data_4: *mut c_void,
    pub factory_: Shared<*mut c_void>,
    /// The manager's state, live while it runs in this process.
    pub(crate) manager: crate::manager::Manager,
    pub task_worker_num: Setting<u32>,
    pub task_ipc_mode: Setting<u8>,
    pub task_max_request: Setting<u32>,
    pub task_max_request_grace: Setting<u32>,
    /// The server's worker registry, which `corebase::process` and the manager reach
    /// through `registry`'s pointer and write through `&`; native sees only a
    /// `void *` handle.
    pub worker_registry: Option<Box<WorkerRegistry<crate::process_worker::ProcessWorker>>>,
    pub(crate) gs: crate::table::Table<crate::shared::ServerShared>,
    pub upload_max_filesize: Setting<usize>,
    pub http_compression_level: Setting<u8>,
    pub compression_min_length: Setting<u32>,
    /// The allocator of the sessions' receive buffers, `None` for the default.
    pub recv_buffer_allocator: Shared<Option<swoole_rs_corebase::TrustedAllocator>>,
    pub recv_buffer_size: usize,
    pub message_queue_key: Setting<u64>,
    /// `Server::Mode`, fixed by the constructor.
    pub mode_: Mode,
}

/// `Server::Mode`: where connections and workers run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    Base = 1,
    Process = 2,
    Thread = 3,
}

impl Mode {
    /// The mode of a `Server::Mode` code.
    #[must_use]
    pub const fn from_code(code: i64) -> Option<Self> {
        match code {
            1 => Some(Self::Base),
            2 => Some(Self::Process),
            3 => Some(Self::Thread),
            _ => None,
        }
    }
}

/// Worker dispatch setting. PHP retains unknown codes, which use idle-worker routing for streams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchMode(pub u8);

impl DispatchMode {
    pub const ROUND: Self = Self(1);
    pub const FD_MOD: Self = Self(2);
    pub const IDLE_WORKER: Self = Self(3);
    pub const IP_MOD: Self = Self(4);
    pub const UID_MOD: Self = Self(5);
    pub const USER_FUNC: Self = Self(6);
    pub const STREAM: Self = Self(7);
    pub const CO_CONN_LB: Self = Self(8);
    pub const CO_REQ_LB: Self = Self(9);
    pub const CONCURRENT_LB: Self = Self(10);

    #[must_use]
    pub const fn is_hash(self) -> bool {
        matches!(self, Self::FD_MOD | Self::IP_MOD | Self::CO_CONN_LB)
    }
}

impl Plain for DispatchMode {
    type Atomic = AtomicU8;
    fn atomic(self) -> AtomicU8 {
        AtomicU8::new(self.0)
    }
    fn load(atomic: &AtomicU8) -> Self {
        Self(atomic.load(Relaxed))
    }
    fn store(atomic: &AtomicU8, value: Self) {
        atomic.store(value.0, Relaxed);
    }
}

/// `Server::TaskIpcMode`: how task workers receive their tasks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TaskIpcMode {
    UnixSock = 1,
    MsgQueue = 2,
    Preemptive = 3,
    Stream = 4,
}

impl TaskIpcMode {
    /// The mode of a `task_ipc_mode` setting.
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            1 => Self::UnixSock,
            2 => Self::MsgQueue,
            3 => Self::Preemptive,
            4 => Self::Stream,
            _ => return None,
        })
    }
}

impl ServerConfig {
    /// The `task_ipc_mode` setting, `None` for a code no mode has.
    #[must_use]
    pub fn task_ipc(&self) -> Option<TaskIpcMode> {
        TaskIpcMode::from_code(self.task_ipc_mode.get())
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            reactor_num: Setting::new(0),
            worker_num: Setting::new(0),
            dgram_port_num: Setting::new(0),
            dispatch_mode: Setting::new(DispatchMode::FD_MOD),
            scheduler_warning: AtomicBool::new(false),
            max_request: Setting::new(0),
            max_request_grace: Setting::new(0),
            max_wait_time: Setting::new(swoole_rs_corebase::constants::SW_WORKER_MAX_WAIT_TIME),
            worker_max_concurrency: Setting::new(u32::MAX),
            daemonize: Setting::new(false),
            have_dgram_sock: Setting::new(false),
            have_stream_sock: Setting::new(false),
            open_cpu_affinity: Setting::new(false),
            disable_notify: Setting::new(false),
            discard_timeout_request: Setting::new(false),
            http_parse_cookie: Setting::new(true),
            http_parse_post: Setting::new(true),
            http_parse_files: Setting::new(false),
            http_compression: Setting::new(false),
            http2_cancel_on_stream_reset: Setting::new(false),
            websocket_compression: Setting::new(false),
            enable_static_handler: Setting::new(false),
            http_autoindex: Setting::new(false),
            enable_unsafe_event: Setting::new(false),
            enable_delay_receive: Setting::new(false),
            enable_empty_packet: Setting::new(false),
            enable_reuse_port: Setting::new(false),
            reload_async: Setting::new(true),
            event_object: Setting::new(false),
            task_object: Setting::new(false),
            task_enable_coroutine: Setting::new(false),
            send_yield: Setting::new(true),
            enable_coroutine: Setting::new(true),
            single_thread: Setting::new(false),
            running: AtomicBool::new(true),
            cpu_affinity_available: Published::default(),
            pipe_command: CommandPipe(std::sync::OnceLock::new()),
            send_timeout: Setting::new(0.0),
            heartbeat_check_interval: Setting::new(0),
            warning_time: AtomicI64::new(0),
            timezone_: 0,
            master_timer: swoole_rs_corebase::timer_key::AtomicHeld::new(),
            heartbeat_timer: swoole_rs_corebase::timer_key::AtomicHeld::new(),
            output_buffer_size: Setting::new(u32::MAX),
            input_buffer_size: Setting::new(2 * 1024 * 1024),
            max_queued_bytes: Setting::new(0),
            ipc_max_size: AtomicU32::new(if cfg!(target_vendor = "apple") {
                2048
            } else {
                8192
            }),
            private_data_1: core::ptr::null_mut(),
            private_data_2: core::ptr::null_mut(),
            private_data_3: Published::default(),
            private_data_4: core::ptr::null_mut(),
            factory_: Shared::new(core::ptr::null_mut()),
            manager: crate::manager::Manager::default(),
            task_worker_num: Setting::new(0),
            task_ipc_mode: Setting::new(TaskIpcMode::UnixSock as u8),
            task_max_request: Setting::new(0),
            task_max_request_grace: Setting::new(0),
            worker_registry: None,
            gs: crate::table::Table::empty(),
            upload_max_filesize: Setting::new(0),
            http_compression_level: Setting::new(0),
            compression_min_length: Setting::new(SW_COMPRESSION_MIN_LENGTH_DEFAULT),
            recv_buffer_allocator: Shared::new(None),
            recv_buffer_size: 65_536,
            message_queue_key: Setting::new(0),
            mode_: Mode::Base,
        }
    }
}

impl ServerConfig {
    /// `serv->ipc_max_size`.
    pub(crate) fn ipc_max_size(&self) -> u32 {
        self.ipc_max_size.load(Relaxed)
    }

    /// `Server::init_ipc_max_size()`.
    pub(crate) fn init_ipc_max_size(&self) {
        let size = swoole_rs_corebase::constants::SW_IPC_BUFFER_MAX_SIZE;
        self.ipc_max_size.store(size, Relaxed);
    }

    /// `serv->pipe_command`: the command pipe, once `add_command` has made it.
    pub(crate) fn command_pipe(&self) -> Option<&swoole_rs_corebase::tls::socket_pair::SocketPair> {
        self.pipe_command.0.get().map(|pipe| &**pipe)
    }
}

/// `serv->pipe_command`: the command pipe `add_command` opened, if it has, which the
/// server keeps as long as its configuration.
pub struct CommandPipe(
    std::sync::OnceLock<std::sync::Arc<swoole_rs_corebase::tls::socket_pair::SocketPair>>,
);

impl Drop for CommandPipe {
    fn drop(&mut self) {
        if let Some(mut pipe) = self.0.take().and_then(std::sync::Arc::into_inner) {
            swoole_rs_corebase::tls::socket_pair::drop(&mut pipe);
        }
    }
}

impl CommandPipe {
    /// `serv->pipe_command = pipe`: the server keeps it, unless it kept one already,
    /// whose place it doesn't take: then it closes.
    pub(crate) fn keep(&self, pipe: Box<swoole_rs_corebase::tls::socket_pair::SocketPair>) {
        // The rejected Arc was never shared.
        if let Err(rejected) = self.0.set(std::sync::Arc::from(pipe))
            && let Some(mut pipe) = std::sync::Arc::into_inner(rejected)
        {
            swoole_rs_corebase::tls::socket_pair::drop(&mut pipe);
        }
    }

    /// The pipe's address, or null.
    #[must_use]
    pub fn as_ptr(&self) -> *mut c_void {
        self.0.get().map_or(core::ptr::null_mut(), |pipe| {
            std::sync::Arc::as_ptr(pipe).cast_mut().cast()
        })
    }
}

impl ServerConfig {
    /// The platform/runtime-dependent defaults a new server starts with.
    pub(crate) fn init_defaults(
        &mut self,
        cpu_num: u32,
        timezone: libc::c_long,
        allocator: Option<swoole_rs_corebase::TrustedAllocator>,
    ) {
        self.reactor_num
            .set(u16::try_from(cpu_num.min(8)).unwrap_or(8));
        self.worker_num.set(cpu_num);
        self.timezone_ = timezone;
        self.http_compression.set(true);
        self.http_compression_level
            .set(SW_Z_BEST_SPEED.c_cast::<u8>());
        self.compression_min_length
            .set(SW_COMPRESSION_MIN_LENGTH_DEFAULT);
        self.recv_buffer_allocator.set(allocator);
    }
}

#[cfg(test)]
mod tests {
    use crate::TestServer;

    #[test]
    fn runtime_defaults() {
        let mut server = TestServer::new();
        let config = server.config_mut();
        config.init_defaults(16, 3600, None);
        assert_eq!(config.worker_num.get(), 16);
        assert_eq!(config.reactor_num.get(), 8);
        assert_eq!(config.timezone_, 3600);
        let state = server.state();
        state.set_running(false);
        assert!(!state.running());
    }

    #[test]
    fn pushed_ports_are_numbered_in_order() {
        let server = TestServer::new();
        let state = server.state();
        assert!(state.ports.is_empty());
        for _ in 0..2 {
            let _ = state.ports.push(crate::port_config::PortConfig::boxed(0));
        }
        assert_eq!(state.ports.len(), 2);
        assert_eq!(state.ports.get(1).unwrap().config().object_id, 2);
    }
}
