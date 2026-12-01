//! Server events into PHP callbacks: the arguments (`Swoole\Server\Event` and
//! friends, or plain values), the call and its "handler error" warning. The
//! Server's on* slots hold this module's `extern "C"` fns (stored with a null
//! `ctx`, see `swoole_rs_server::callbacks`); each re-raises a bailout it
//! trapped last, from its outermost frame (docs/zend.md).
use crate::callable::Callable;
use crate::lifecycle::{Install, PortCallback, ServerCallback};
use crate::lifecycle::{Props, ServerObject};
use crate::server::DATA;
use std::{
    any::Any,
    ffi::{CStr, c_int},
    mem::ManuallyDrop,
    sync::Arc,
};
use swoole_rs_clients::address::{address_port, with_host};
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::constants::{SW_IPC_BUFFER_SIZE, SocketType};
use swoole_rs_corebase::process::methods::ExitStatus;
use swoole_rs_corebase::process::task_file::Packed;
use swoole_rs_corebase::process::worker_record::Worker;
use swoole_rs_corebase::{DataHead, log, net_types::SocketAddress};
use swoole_rs_server::Connection;
use swoole_rs_server::callbacks::{Callback, CallbackError, CallbackKind, CallbackResult};
use swoole_rs_zend::host::callable;
use swoole_rs_zend::{
    E_WARNING, Owned, OwnedArray, Value, ZString, Zvals,
    bailout::{self, Bailout},
    message, report,
};

/// `SW_ERROR_PHP_RUNTIME_NOTICE`.
const SW_ERROR_PHP_RUNTIME_NOTICE: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_PHP_RUNTIME_NOTICE as c_int;

use crate::instance::{php_swoole_get_recv_data, php_swoole_server_get_callback};
use swoole_rs_server::{Mode, server_methods, view};

/// What the dispatch reads of the Server, per event.
struct Facts {
    master_pid: i64,
    manager_pid: i64,
    event_object: bool,
    enable_coroutine: bool,
    coroutine: bool,
    enable_library: bool,
    task_worker: bool,
}

/// A datagram and its sender, for onPacket.
struct Packet<'a> {
    data: &'a [u8],
    address: Option<&'a CStr>,
    port: i64,
    server_port: i64,
}

/// `DATA`'s classes.
const EVENT: usize = 0;
const PACKET: usize = 1;
const PIPE_MESSAGE: usize = 2;
const STATUS_INFO: usize = 3;

/// The result of a call through the host.
#[derive(PartialEq, Eq)]
enum Called {
    Failed,
    Done,
    Bailout,
}

/// `zend::function::call(cb, argc, args, nullptr, coroutine)`, warning
/// "`<class>->on<event> handler error`" (`php_swoole_error`) when it fails.
#[inline]
fn call(cb: &Callable, args: &[Owned], coroutine: bool, event: &str) -> Called {
    with_server(args, |argv| call_argv(cb, argv, coroutine, event))
}

/// [`call`] over the whole argument array, the server's first.
#[inline]
fn call_argv(cb: &Callable, argv: Zvals<'_>, coroutine: bool, event: &str) -> Called {
    match invoke_argv(cb, argv, None, coroutine) {
        Ok(true) => Called::Done,
        Err(_) => Called::Bailout,
        Ok(false) => failed(event),
    }
}

/// `zend::function::call(cb, argc, args, retval, coroutine)` with the server,
/// then `args`: whether the callable ran (or its coroutine started), or the
/// bailout it raised, which the caller re-raises or hands to C++ (it is no
/// longer pending here).
pub(crate) fn invoke(
    cb: &Callable,
    args: &[Owned],
    retval: Option<&Value>,
    coroutine: bool,
) -> Result<bool, Bailout> {
    with_server(args, |argv| invoke_argv(cb, argv, retval, coroutine))
}

/// [`invoke`] over the whole argument array, the server's first.
fn invoke_argv(
    cb: &Callable,
    argv: Zvals<'_>,
    retval: Option<&Value>,
    coroutine: bool,
) -> Result<bool, Bailout> {
    let called = swoole_rs_phpcoroutines::call_args(cb, argv, retval, coroutine);
    called.map_err(|bailout| {
        // The Err returned below carries the bailout after relay_to_c consumes the pending flag.
        let _relayed = bailout::relay_to_c(Err(bailout));
        Bailout
    })
}

/// The warning of a failed call; a user error handler that bails out ends
/// the event there, as upstream.
#[cold]
fn failed(event: &str) -> Called {
    set_last_error(SW_ERROR_PHP_RUNTIME_NOTICE);
    if crate::server::display_errors() {
        let held = ServerObject::running();
        let object = held.as_deref().and_then(ServerObject::of);
        let name = object.map_or_default(crate::lifecycle::class);
        let text = message!("{name}->{event} handler error");
        if report(E_WARNING, text.as_cstr()).is_err() {
            return Called::Bailout;
        }
    }
    Called::Failed
}

/// `\Swoole\Server\Helper::<name>($server, ...args)` when the library is enabled.
#[inline]
fn helper(facts: &Facts, name: &CStr, args: &[Owned]) -> bool {
    if !facts.enable_library {
        return false;
    }
    let name = [br"\Swoole\Server\Helper::", name.to_bytes()].concat();
    let server = zserv();
    let args: Vec<&Value> = std::iter::once(&*server)
        .chain(args.iter().map(|arg| &**arg))
        .collect();
    swoole_rs_zend::host::named_call(&name, &args).is_err()
}

fn facts(server: view::Server<'_>) -> Facts {
    let config = server.config();
    let gs = server.counters();
    let task_worker = crate::server::worker_type() == Some(crate::server::WorkerType::Task);
    Facts {
        master_pid: i64::from(gs.master_pid.load(core::sync::atomic::Ordering::Relaxed)),
        manager_pid: i64::from(gs.manager_pid.load(core::sync::atomic::Ordering::Relaxed)),
        event_object: config.event_object.get(),
        enable_coroutine: config.enable_coroutine.get(),
        coroutine: coroutine_enabled(server),
        enable_library: swoole_rs_phpswoole::enable_library(),
        task_worker,
    }
}

fn coroutine_enabled(server: view::Server<'_>) -> bool {
    let config = server.config();
    match crate::server::worker_type() {
        Some(crate::server::WorkerType::Task) => config.task_enable_coroutine.get(),
        Some(crate::server::WorkerType::Manager) => false,
        _ => config.enable_coroutine.get(),
    }
}

/// `SWR_PHPSERVER_INSTALL_ALLOCATORS`: the server's message bus, and its receive
/// buffers in base and thread mode, allocate Zend strings.
pub(crate) fn use_zend_strings(server: view::Server<'_>) {
    server.set_bus_allocator(false, swoole_rs_phpswoole::zend_string_allocator());
    let config = server.config();
    if config.mode_ != Mode::Process {
        config
            .recv_buffer_allocator
            .set(Some(swoole_rs_phpswoole::zend_string_allocator()));
    }
}

/// onWorkerStart's preparation: a task worker without coroutines unhooks the
/// runtime, and process workers' buses allocate Zend strings.
fn prepare_worker(server: view::Server<'_>) {
    let config = server.config();
    let worker_type = crate::server::worker_type();
    if config.mode_ == Mode::Process
        && config.task_worker_num.get() > 0
        && worker_type == Some(crate::server::WorkerType::Event)
    {
        swoole_rs_corebase::reactor::swr_v1_event_set_exit_condition(
            swoole_rs_corebase::reactor::ExitCondition::ServerTask,
            crate::task::tasks_complete,
        );
    }
    if worker_type == Some(crate::server::WorkerType::Task)
        && !config.task_enable_coroutine.get()
        && config.mode_ != Mode::Thread
    {
        // Worker startup continues after disabling hooks, as in php_swoole_server_onWorkerStart.
        let _unhooked = swoole_rs_phpruntime::php_coroutine_disable_hook();
    }
    if config.mode_ != Mode::Thread {
        server.set_bus_allocator(true, swoole_rs_phpswoole::zend_string_allocator());
    }
}

/// The running server's object, held as a callback's first argument.
#[must_use]
#[inline]
pub fn zserv() -> Owned {
    crate::instance::server_object().unwrap_or_default()
}

/// `f` over a callback's argument array: the server's object, then `args`
/// (at most four). The values stay held while Zend copies the lent arguments.
fn with_server<R>(args: &[Owned], f: impl FnOnce(Zvals<'_>) -> R) -> R {
    let server = zserv();
    let empty = Owned::default();
    let mut argv = [&*server, &*empty, &*empty, &*empty, &*empty];
    for (slot, arg) in argv.iter_mut().skip(1).zip(args) {
        *slot = arg;
    }
    let result = Zvals::with(argv, |argv| f(argv.take(args.len() + 1)));
    // The Server::start frame keeps the server through every event callback.
    server.delref();
    result
}

/// A callback's arguments, after a bailout: left unreleased, as upstream's
/// jump skipped their release, so no destructor runs with it pending.
fn leak<const N: usize>(args: [Owned; N]) -> bool {
    #[expect(
        clippy::mem_forget,
        reason = "upstream's bailout jumps over its arguments' release"
    )]
    std::mem::forget(args);
    true
}

/// The first `argc` of `args`, those the callback takes.
pub(crate) fn used(args: &[Owned], argc: usize) -> &[Owned] {
    args.get(..argc).unwrap_or_default()
}

/// `php_swoole_server_onReceive`'s held arguments and the number passed to PHP.
/// Move the event or data into its slot, without another reference or allocation.
fn receive_args(
    server: view::Server<'_>,
    request: &mut RecvData<'_>,
    event_object: bool,
) -> ([Owned; 4], usize) {
    let info = request.info();
    let (fd, reactor_id, time) = (info.fd, i64::from(info.reactor_id), info.time);
    if event_object {
        let mut event = Owned::default();
        let props = Props::init(&mut event, &DATA[EVENT]);
        props.long(c"fd", fd);
        props.long(c"reactor_id", reactor_id);
        props.double(c"dispatch_time", time);
        props.set(c"data", &php_swoole_get_recv_data(server, request));
        ([zserv(), event, Owned::default(), Owned::default()], 2)
    } else {
        let data = php_swoole_get_recv_data(server, request);
        let argv = [zserv(), Owned::long(fd), Owned::long(reactor_id), data];
        (argv, 4)
    }
}

/// `php_swoole_server_onConnect`/`onClose`'s call, with the chosen callback.
fn on_connection(
    server: view::Server<'_>,
    cb: &Callable,
    close: bool,
    fd: i64,
    reactor_id: i64,
    time: f64,
) -> bool {
    let facts = facts(server);
    let mut args = [Owned::default(), Owned::default()];
    let argc = if facts.event_object {
        let props = Props::init(&mut args[0], &DATA[EVENT]);
        props.long(c"fd", fd);
        props.long(c"reactor_id", reactor_id);
        props.double(c"dispatch_time", time);
        1
    } else {
        args[0] = Owned::long(fd);
        args[1] = Owned::long(reactor_id);
        2
    };
    let event = if close { "onClose" } else { "onConnect" };
    let called = call(cb, used(&args, argc), facts.enable_coroutine, event);
    called == Called::Bailout && leak(args)
}

/// Events whose PHP callbacks run after the current reactor pass.
enum DeferredEvent {
    Close(DataHead),
    Buffer {
        fd: i64,
        server_fd: u16,
        kind: PortCallback,
        name: &'static str,
    },
}

impl swoole_rs_corebase::reactor::event_api::Deferred for DeferredEvent {
    fn run(self) {
        let Some(object) = ServerObject::running() else {
            return;
        };
        let Some(server) = ServerObject::of(&object).and_then(ServerObject::server) else {
            return;
        };
        match self {
            Self::Close(info) => close(server, &info),
            Self::Buffer {
                fd,
                server_fd,
                kind,
                name,
            } => {
                if let Some(cb) = port_callback(server, server_fd, kind) {
                    relay(call(&cb, &[Owned::long(fd)], false, name) == Called::Bailout);
                }
            }
        }
    }

    fn dispose(self) {}
}

fn defer_buffer(server: view::Server<'_>, info: &DataHead, kind: PortCallback, name: &'static str) {
    if port_callback(server, info.server_fd, kind).is_some() {
        _ = swoole_rs_corebase::reactor::event_api::swoole_event_defer_value(
            DeferredEvent::Buffer {
                fd: info.fd,
                server_fd: info.server_fd,
                kind,
                name,
            },
        );
    }
}

/// `php_swoole_server_onPacket`'s call, once the datagram is read.
fn on_packet(server: view::Server<'_>, packet: &Packet<'_>, server_fd: c_int, time: f64) -> bool {
    let config = server.config();
    let mut args = [Owned::default(), Owned::default()];
    let argc = if config.event_object.get() {
        let props = Props::init(&mut args[0], &DATA[PACKET]);
        props.long(c"server_socket", i64::from(server_fd));
        props.double(c"dispatch_time", time);
        if packet.server_port >= 0 {
            props.long(c"server_port", packet.server_port);
        }
        if let Some(address) = packet.address {
            props.string(c"address", address);
            if packet.port >= 0 {
                props.long(c"port", packet.port);
            }
        }
        props.bytes(c"data", packet.data);
        1
    } else {
        let mut address = OwnedArray::default();
        address.insert_long(b"server_socket", i64::from(server_fd));
        address.insert_double(b"dispatch_time", time);
        if packet.server_port >= 0 {
            address.insert_long(b"server_port", packet.server_port);
        }
        if let Some(text) = packet.address {
            address.insert_bytes(b"address", Some(text.to_bytes()));
            if packet.port >= 0 {
                address.insert_long(b"port", packet.port);
            }
        }
        args[0] = Owned::string(ZString::new(packet.data));
        args[1] = address.into_owned();
        2
    };
    let Some(cb) = php_swoole_server_get_callback(server, server_fd, PortCallback::Packet) else {
        return false;
    };
    // Moved into one array, as onReceive's: with_server's copies cost this hot path.
    let [data, address] = args;
    let argv = [zserv(), data, address];
    let argc = argc + 1;
    let coroutine = config.enable_coroutine.get();
    // Upstream names onPipeMessage in onPacket's warning.
    let called = call_argv(
        &cb,
        Zvals::owned(&argv).take(argc),
        coroutine,
        "onPipeMessage",
    );
    // The Server::start frame keeps the server through every event callback.
    let [server, args @ ..] = argv;
    server.delref();
    called == Called::Bailout && leak(args)
}

/// `php_swoole_server_onPipeMessage`'s call with the unpacked `data`.
fn on_pipe_message(
    server: view::Server<'_>,
    data: Owned,
    source_worker_id: i64,
    time: f64,
) -> bool {
    let Some(cb) = crate::lifecycle::callback(ServerCallback::PipeMessage) else {
        return false;
    };
    let facts = facts(server);
    // `data` is the last argument, or the event's property and released with the others.
    let mut args = [Owned::default(), data];
    let argc = if facts.event_object {
        let [event, data] = &mut args;
        let props = Props::init(event, &DATA[PIPE_MESSAGE]);
        props.long(c"worker_id", source_worker_id);
        props.long(c"source_worker_id", source_worker_id);
        props.double(c"dispatch_time", time);
        props.set(c"data", data);
        1
    } else {
        args[0] = Owned::long(source_worker_id);
        2
    };
    let called = call(&cb, used(&args, argc), facts.coroutine, "onPipeMessage");
    called == Called::Bailout && leak(args)
}

/// What a lifecycle event does: its warning name, the helper it runs first and
/// whether its callback may run in a coroutine.
fn lifecycle(kind: ServerCallback) -> Option<(&'static str, &'static CStr, bool)> {
    Some(match kind {
        ServerCallback::Start => ("onStart", c"onStart", true),
        ServerCallback::ManagerStart => ("onManagerStart", c"onManagerStart", false),
        ServerCallback::ManagerStop => ("onManagerStop", c"onManagerStop", false),
        ServerCallback::BeforeShutdown => ("onBeforeShutdown", c"onBeforeShutdown", true),
        ServerCallback::Shutdown => ("onShutdown", c"onShutdown", false),
        ServerCallback::WorkerStart => ("onWorkerStart", c"onWorkerStart", true),
        ServerCallback::BeforeReload => ("onBeforeReload", c"onBeforeReload", false),
        ServerCallback::AfterReload => ("onAfterReload", c"onAfterReload", false),
        ServerCallback::WorkerStop => ("onWorkerStop", c"onWorkerStop", false),
        ServerCallback::WorkerExit => ("onWorkerExit", c"onWorkerExit", false),
        _ => return None,
    })
}

/// The lifecycle events' bodies (`php_swoole_server_onStart` and friends);
/// `worker_id` is the worker's for the worker events.
fn on_lifecycle(server: view::Server<'_>, kind: ServerCallback, worker_id: i64) -> bool {
    let Some((event, helper_name, coroutine)) = lifecycle(kind) else {
        return false;
    };
    // An event with no server object to hand PHP (the object is being freed,
    // which shuts down a server still running) calls nothing.
    if ServerObject::running().is_none() {
        return false;
    }
    let cb = crate::lifecycle::callback(kind);
    let facts = facts(server);
    let args = [Owned::long(worker_id)];
    {
        // The running server's object, held only for these writes.
        let held = ServerObject::running();
        let props = Props::running(held.as_deref());
        if matches!(
            kind,
            ServerCallback::Start | ServerCallback::ManagerStart | ServerCallback::WorkerStart
        ) {
            props.long(c"master_pid", facts.master_pid);
            props.long(c"manager_pid", facts.manager_pid);
        }
        if kind == ServerCallback::WorkerStart {
            props.long(c"worker_id", worker_id);
            props.bool(c"taskworker", facts.task_worker);
            props.long(c"worker_pid", i64::from(std::process::id()));
        }
    }
    if kind == ServerCallback::WorkerStart {
        prepare_worker(server);
    }
    let worker_event = matches!(
        kind,
        ServerCallback::WorkerStart | ServerCallback::WorkerStop | ServerCallback::WorkerExit
    );
    let args = if worker_event { &args[..] } else { &[] };
    if helper(&facts, helper_name, args) {
        return true;
    }
    let Some(cb) = cb else {
        return false;
    };
    let coroutine = coroutine && facts.coroutine;
    call(&cb, args, coroutine, event) == Called::Bailout
}

/// `php_swoole_server_onWorkerError`'s body.
fn on_worker_error(
    server: view::Server<'_>,
    worker_id: i64,
    pid: i64,
    status: i64,
    code: i64,
    signal: i64,
) -> bool {
    let cb = crate::lifecycle::callback(ServerCallback::WorkerError);
    let facts = facts(server);
    let mut args = [
        Owned::default(),
        Owned::default(),
        Owned::default(),
        Owned::default(),
    ];
    let argc = if facts.event_object {
        let props = Props::init(&mut args[0], &DATA[STATUS_INFO]);
        props.long(c"worker_id", worker_id);
        props.long(c"worker_pid", pid);
        props.long(c"status", status);
        props.long(c"exit_code", code);
        props.long(c"signal", signal);
        1
    } else {
        args[0] = Owned::long(worker_id);
        args[1] = Owned::long(pid);
        args[2] = Owned::long(code);
        args[3] = Owned::long(signal);
        4
    };
    if helper(&facts, c"onWorkerError", &[]) {
        return leak(args);
    }
    cb.is_some_and(|cb| call(&cb, used(&args, argc), false, "onWorkerError") == Called::Bailout)
        && leak(args)
}

// The Server's on* slots. Each fn takes the slot's null `ctx`, then the
// member's own arguments, and relays a trapped bailout last: its frame owns
// nothing that needs a drop by then.

/// Raise a bailout the event trapped, from this outermost Rust frame.
fn relay(bailed: bool) {
    if bailed {
        Bailout.defer();
    }
    stop_if_bailed();
}

pub(crate) fn stop_if_bailed() {
    if bailout::pending() {
        swoole_rs_corebase::reactor::event_api::swoole_event_bail_out();
    }
}

/// `RecvData`: the event's head, then its payload, which a receive slot may take
/// when the message owns it.
pub use swoole_rs_server::reactor_entry::RecvData;

fn port_callback(server: view::Server<'_>, server_fd: u16, kind: PortCallback) -> Option<Callable> {
    php_swoole_server_get_callback(server, c_int::from(server_fd), kind)
}

fn worker_id(worker: Worker<'_>) -> i64 {
    i64::from(worker.id())
}

macro_rules! lifecycle_slots {
    ($($name:ident => $kind:expr;)*) => {$(
        fn $name(server: view::Server<'_>) {
            relay(on_lifecycle(server, $kind, 0));
        }
    )*};
}

lifecycle_slots! {
    on_start => ServerCallback::Start;
    on_before_shutdown => ServerCallback::BeforeShutdown;
    on_shutdown => ServerCallback::Shutdown;
    on_manager_start => ServerCallback::ManagerStart;
    on_manager_stop => ServerCallback::ManagerStop;
    on_before_reload => ServerCallback::BeforeReload;
    on_after_reload => ServerCallback::AfterReload;
}

fn on_worker_start(server: view::Server<'_>, worker: Worker<'_>) {
    relay(on_lifecycle(
        server,
        ServerCallback::WorkerStart,
        worker_id(worker),
    ));
}

fn on_worker_stop(server: view::Server<'_>, worker: Worker<'_>) {
    if swoole_rs_corebase::process::methods::worker_is_running() {
        relay(on_lifecycle(
            server,
            ServerCallback::WorkerStop,
            worker_id(worker),
        ));
    }
}

fn on_worker_exit(server: view::Server<'_>, worker: Worker<'_>) {
    relay(on_lifecycle(
        server,
        ServerCallback::WorkerExit,
        worker_id(worker),
    ));
}

fn on_worker_error_slot(server: view::Server<'_>, worker: Worker<'_>, exit: &ExitStatus) {
    let (pid, status) = (exit.pid(), exit.status());
    let (code, signal) = (libc::WEXITSTATUS(status), libc::WTERMSIG(status));
    let id = worker_id(worker);
    let error = |n: c_int| i64::from(n);
    relay(on_worker_error(
        server,
        id,
        error(pid),
        error(status),
        error(code),
        error(signal),
    ));
}

/// A task event's result, or its bailout raised.
fn task_result(outcome: Result<bool, Bailout>) -> CallbackResult {
    let ok = outcome.unwrap_or_else(|bailed| {
        bailed.defer();
        true
    });
    // A callable's release can leave one pending behind an `Ok`.
    stop_if_bailed();
    ok.then_some(()).ok_or(CallbackError::Failed)
}

fn on_task(server: view::Server<'_>, task: Packed<'_>) -> CallbackResult {
    task_result(crate::task::on_task(server, task))
}

fn on_finish(server: view::Server<'_>, task: Packed<'_>) -> CallbackResult {
    task_result(crate::task::on_finish(server, task))
}

fn on_pipe_message_slot(server: view::Server<'_>, message: Packed<'_>) {
    let bailed = match crate::task::decode(message) {
        Ok(Some((data, true))) => {
            let info = message.head();
            // `Server::get_task_src_worker_id`.
            let source = i64::from(info.reactor_id);
            on_pipe_message(server, data, source, info.time)
        }
        Ok(_) => false,
        Err(Bailout) => true,
    };
    relay(bailed);
}

/// `php_swoole_server_onReceive`: the port's `onReceive`, if any (and
/// crates/phphttp's fallback).
pub fn php_swoole_server_on_receive(server: view::Server<'_>, request: &mut RecvData<'_>) {
    let (fd, server_fd) = (request.info().fd, request.info().server_fd);
    let Some(cb) = port_callback(server, server_fd, PortCallback::Receive) else {
        return;
    };
    let config = server.config();
    let (owned, argc) = receive_args(server, request, config.event_object.get());
    let argv = Zvals::owned(&owned).take(argc);
    let called = call_argv(&cb, argv, config.enable_coroutine.get(), "onReceive");
    if called == Called::Failed {
        server_methods::close(server, fd, false);
    }
    // Server::start keeps the server alive even when the callback bails out.
    let [object, args @ ..] = owned;
    object.delref();
    let bailed = called == Called::Bailout && leak(args);
    relay(bailed);
}

/// `php_swoole_redis_server_onReceive`: Redis ports parse the request in
/// crates/phpredis, others take the plain `onReceive`.
fn on_redis_receive(server: view::Server<'_>, request: &mut RecvData<'_>) -> CallbackResult {
    let fd = request.info().fd;
    let Some(conn) = server.by_session(fd) else {
        log::warning(
            c"php_swoole_redis_server_onReceive",
            format_args!("connection[{fd}] is closed"),
        );
        return Err(CallbackError::Failed);
    };
    if !server
        .port_of_fd(conn.fd())
        .is_some_and(|port| port.open_redis_protocol.get())
    {
        php_swoole_server_on_receive(server, request);
        return Ok(());
    }
    let Some(redis) = crate::server::redis_receive() else {
        php_swoole_server_on_receive(server, request);
        return Ok(());
    };
    let data = php_swoole_get_recv_data(server, request);
    let result = redis(server, fd, &data, coroutine_enabled(server));
    // The relay's longjmp would skip `data`'s release.
    drop(data);
    relay(result.is_err());
    result
        .unwrap_or(false)
        .then_some(())
        .ok_or(CallbackError::Failed)
}

fn on_packet_slot(server: view::Server<'_>, request: &mut RecvData<'_>) -> CallbackResult {
    let datagram = swoole_rs_server::reactor_entry::datagram(request.payload());
    let Some((socket_type, socket_addr, data)) = datagram else {
        return Err(CallbackError::Failed);
    };
    let info = request.info();
    // The sender, of the packet's socket type: an IP address and port, or a path.
    let sender = SocketAddress {
        kind: socket_type.0,
        ..socket_addr
    };
    let kind = socket_type.known();
    let port = if kind.is_some_and(SocketType::is_udp) {
        i64::from(address_port(&sender))
    } else {
        -1
    };
    with_host(&sender, |address| {
        let sender = Packet {
            data,
            address: kind.is_some_and(SocketType::is_dgram).then_some(address),
            port,
            server_port: server
                .at(c_int::from(info.server_fd))
                .map_or(-1, |sock| i64::from(address_port(&sock.info()))),
        };
        relay(on_packet(
            server,
            &sender,
            c_int::from(info.server_fd),
            info.time,
        ));
    });
    Ok(())
}

fn on_connect(server: view::Server<'_>, info: &DataHead) {
    if let Some(cb) = port_callback(server, info.server_fd, PortCallback::Connect) {
        let reactor_id = i64::from(info.reactor_id);
        relay(on_connection(
            server, &cb, false, info.fd, reactor_id, info.time,
        ));
    }
}

/// Wake the coroutines `send_yield` parked on a session: resume them when
/// its output drained, or cancel them when it closed (each leaves the queue
/// as it wakes).
fn send_wake(session_id: i64, cancel: bool) {
    let Some(waiters) = crate::lifecycle::send_waiters(session_id) else {
        return;
    };
    let mut woken = Ok(());
    while woken.is_ok()
        && let Some(waiter) = crate::lifecycle::send_next(&waiters, !cancel)
    {
        woken = if cancel {
            waiter.cancel()
        } else {
            waiter.wake()
        };
    }
    drop(waiters);
    // A woken coroutine's bailout, raised once this frame owns nothing.
    bailout::defer(woken);
    stop_if_bailed();
}

/// Release this worker's session resources for a late CLOSE, without another user callback.
pub(crate) fn cleanup_connection(server: view::Server<'_>, info: &DataHead) {
    if server.config().enable_coroutine.get() && server.config().send_yield.get() {
        send_wake(info.fd, true);
    }
    if let Some(families) = swoole_rs_phpswoole::families() {
        (families.http.cleanup_connection)(info.fd);
        (families.http.http2_on_close)(info.fd);
    }
}

/// `php_swoole_server_onClose` (crates/phphttp's fallback).
pub fn php_swoole_server_on_close(server: view::Server<'_>, info: &DataHead) {
    if info.ext_flags & swoole_rs_server::callbacks::CLOSE_CALLBACK_ACTIVELY != 0 {
        _ = swoole_rs_corebase::reactor::event_api::swoole_event_defer_value(DeferredEvent::Close(
            *info,
        ));
    } else {
        close(server, info);
    }
}

/// `php_swoole_server_onClose`: wake the session's senders, then `onClose`
/// (`onDisconnect` for a WebSocket port's connection that never opened).
fn close(server: view::Server<'_>, info: &DataHead) {
    let session_id = info.fd;
    let config = server.config();
    if config.enable_coroutine.get() && config.send_yield.get() {
        send_wake(session_id, true);
        if bailout::pending() {
            return;
        }
    }
    let mut cb = port_callback(server, info.server_fd, PortCallback::Close);
    if info.ext_flags & swoole_rs_server::callbacks::CLOSE_CALLBACK_WEBSOCKET == 0 {
        let port = server.port_by_server_fd(c_int::from(info.server_fd));
        let websocket = port.is_some_and(|port| port.config().open_websocket_protocol.get());
        if websocket
            && crate::instance::php_swoole_server_isset_callback(
                server,
                port,
                PortCallback::Disconnect,
            )
        {
            cb = port_callback(server, info.server_fd, PortCallback::Disconnect);
        }
    }
    let reactor_id = i64::from(info.reactor_id);
    if let Some(cb) = cb {
        relay(on_connection(
            server, &cb, true, session_id, reactor_id, info.time,
        ));
    }
    if bailout::pending() {
        return;
    }
    if info.ext_flags & swoole_rs_server::callbacks::CLOSE_CALLBACK_HTTP2 != 0
        && let Some(families) = swoole_rs_phpswoole::families()
    {
        (families.http.http2_on_close)(session_id);
    }
}

fn on_buffer_full(server: view::Server<'_>, info: &DataHead) {
    defer_buffer(server, info, PortCallback::BufferFull, "onBufferFull");
}

fn on_buffer_empty(server: view::Server<'_>, info: &DataHead) {
    defer_buffer(server, info, PortCallback::BufferEmpty, "onBufferEmpty");
    if server.config().send_yield.get() {
        send_wake(info.fd, false);
    }
}

/// `php_swoole_server_onUserWorkerStart`: run the user process's callable in
/// the worker `addProcess` added. The worker is a [`Worker`] handle: starting the
/// process writes its pid and pipe, so no reference to the record may live here.
fn on_user_worker_start(server: view::Server<'_>, worker: Worker<'_>) {
    let id = i64::from(worker.id());
    let config = server.config();
    let index = id - i64::from(config.worker_num.get()) - i64::from(config.task_worker_num.get());
    let index = usize::try_from(index).unwrap_or(usize::MAX);
    // Not dropped: the process may exit through a bailout, which skips drops.
    let process = ServerObject::with_running(|object| object.user_process(index))
        .flatten()
        .map(ManuallyDrop::new);
    if config.mode_ == Mode::Thread {
        // A user worker: just the message bus allocator.
        prepare_worker(server);
    }
    let props = (process.as_deref())
        .and_then(|process| process.props(Some(swoole_rs_phpprocess::process_class())));
    if let Some(props) = props {
        props.long(c"id", id);
    }
    let gs = server.counters();
    {
        // The running server's object, held only for these writes.
        let held = ServerObject::running();
        let props = Props::running(held.as_deref());
        props.long(
            c"master_pid",
            i64::from(gs.master_pid.load(core::sync::atomic::Ordering::Relaxed)),
        );
        props.long(
            c"manager_pid",
            i64::from(gs.manager_pid.load(core::sync::atomic::Ordering::Relaxed)),
        );
    }
    if let Some(process) = process {
        // This frame owns nothing that needs a drop, as the process exits through a
        // bailout.
        swoole_rs_phpprocess::start_worker(worker, &process);
        // It returned without starting: the Server object's copy outlives ours.
        drop(ManuallyDrop::into_inner(process));
    }
}

/// A port callback just set: install the Server's slot it needs unless one is set.
pub(crate) fn port_hook(server: view::Server<'_>, port: PortCallback) {
    let callback = match port {
        PortCallback::Connect => Callback::Connect(on_connect),
        PortCallback::Packet => Callback::Packet(on_packet_slot),
        PortCallback::Close => Callback::Close(php_swoole_server_on_close),
        PortCallback::BufferFull => Callback::BufferFull(on_buffer_full),
        PortCallback::BufferEmpty => Callback::BufferEmpty(on_buffer_empty),
        PortCallback::Receive
        | PortCallback::Request
        | PortCallback::Handshake
        | PortCallback::BeforeHandshakeResponse
        | PortCallback::Open
        | PortCallback::Message
        | PortCallback::Disconnect => return,
    };
    if !server.has_callback(callback.slot()) {
        server.set_callback(callback);
    }
}

/// The slots an [`Install`] group fills.
pub(crate) fn install(server: view::Server<'_>, which: Install) {
    let slots: &[Callback] = match which {
        Install::Control => &[
            Callback::Start(on_start),
            Callback::BeforeShutdown(on_before_shutdown),
            Callback::Shutdown(on_shutdown),
            Callback::WorkerStart(on_worker_start),
            Callback::WorkerStop(on_worker_stop),
            Callback::WorkerExit(on_worker_exit),
            Callback::BeforeReload(on_before_reload),
            Callback::AfterReload(on_after_reload),
            Callback::ManagerStart(on_manager_start),
            Callback::ManagerStop(on_manager_stop),
            Callback::WorkerError(on_worker_error_slot),
        ],
        Install::Task => &[Callback::Task(on_task), Callback::Finish(on_finish)],
        Install::PipeMessage => &[Callback::PipeMessage(on_pipe_message_slot)],
        Install::BufferEmpty => &[Callback::BufferEmpty(on_buffer_empty)],
        Install::Close => &[Callback::Close(php_swoole_server_on_close)],
        Install::Receive => &[Callback::Receive(|server, request| {
            php_swoole_server_on_receive(server, request);
            Ok(())
        })],
        Install::RedisReceive => &[Callback::Receive(on_redis_receive)],
        Install::UserWorkerStart if server.has_callback(CallbackKind::UserWorkerStart) => &[],
        Install::UserWorkerStart => &[Callback::UserWorkerStart(on_user_worker_start)],
        Install::Allocators | Install::AdminCommands => return,
    };
    for &callback in slots {
        server.set_callback(callback);
    }
}

/// The `dispatch_func` setting: `callable`, which the config's slot holds until
/// `release_dispatch_func`, picks the worker of each event from now on, in the
/// reactor's one thread; the previous one is released.
/// # Errors
/// The previous one's destructor bailed out.
pub(crate) fn set_dispatch_func(
    server: view::Server<'_>,
    callable: Callable,
) -> Result<(), Bailout> {
    let config = server.config();
    let owner: Box<dyn Any> = Box::new(callable);
    let previous = config.private_data_3.replace(Some(owner));
    server.set_callback(Callback::DispatchFunc(on_dispatch));
    config.single_thread.set(true);
    release_dispatch_func(previous)
}

/// Drop a `dispatch_func` callable the config's slot gave back, if any.
/// # Errors
/// A destructor bailed out.
pub(crate) fn release_dispatch_func(owner: Option<Arc<Box<dyn Any>>>) -> Result<(), Bailout> {
    if owner.is_none() {
        return Ok(());
    }
    drop(owner);
    bailout::outcome(())
}

/// `sw_zend_call_function_ex(nullptr, cache, args, retval)` under
/// `HOOK_PHP_CALL_STACK`: the reactor thread's stack is not the VM's.
fn call_unlimited(
    callable: &callable::Callable,
    args: Zvals<'_>,
    retval: &Value,
) -> Result<bool, Bailout> {
    swoole_rs_zend::with_unlimited_stack(|| {
        swoole_rs_phpcoroutines::call_args(callable, args, Some(retval), false)
    })
}

/// `php_swoole_server_dispatch_func`: `dispatch_func($server, $fd, $type[, $data])`'s
/// worker id, or -1.
fn on_dispatch(
    server: view::Server<'_>,
    conn: Option<Connection<'_>>,
    send: Option<&swoole_rs_server::SendData<'_>>,
) -> Result<u32, c_int> {
    let config = server.config();
    // Its own reference for the call: the `Rc` inside is only read, so a thread-mode
    // worker leaves the master's count alone.
    let owner = config.private_data_3.get();
    let Some(dispatch) = owner
        .as_deref()
        .and_then(|owner| owner.downcast_ref::<Callable>())
    else {
        return Err(-1);
    };
    let session = match conn {
        Some(conn) => conn.session_id(),
        None => send.map_or(0, |send| send.info().fd),
    };
    let kind = send.map_or(ServerEvent::Close.code(), |send| send.info().kind);
    let mut args = [
        Owned::long(session),
        Owned::long(i64::from(kind)),
        Owned::default(),
    ];
    let mut argc = 2;
    if let Some(send) = send.filter(|_| dispatch.max_num_args() > 3) {
        let payload = send.payload();
        let bytes = payload.get(..SW_IPC_BUFFER_SIZE).unwrap_or(payload);
        args[2] = Owned::string(ZString::new(bytes));
        argc = 3;
    }
    let retval = Owned::default();
    let mut worker_id = -1;
    let called = with_server(used(&args, argc), |argv| {
        call_unlimited(dispatch, argv, &retval)
    });
    match called {
        Ok(false) => {
            if failed("onDispatch") == Called::Bailout {
                Bailout.defer();
            }
        }
        Ok(true) if !retval.is_null() => {
            let id = retval.long();
            if id >= i64::from(config.worker_num.get()) {
                let text = message!("invalid target worker-id[{id}]");
                crate::server::fatal(E_WARNING, text.as_cstr());
            } else {
                worker_id = id;
            }
        }
        Ok(true) => {}
        Err(_) => Bailout.defer(),
    }
    // Released first: `finish` may jump over this frame.
    drop(retval);
    drop(args);
    drop(owner);
    stop_if_bailed();
    let id = c_int::try_from(worker_id).unwrap_or(-1);
    u32::try_from(id).map_err(|_| id)
}

/// `php_swoole_server_length_func`: a port's `package_length_func($data)`.
pub(crate) struct Length;

impl swoole_rs_phpswoole::length::PackageLength for Length {
    fn callable(owner: Option<std::rc::Rc<dyn Any>>) -> Option<Callable> {
        let callable = owner.and_then(|owner| crate::port::length_callable(&*owner));
        if callable.is_none() {
            crate::server::fatal(
                E_WARNING,
                c"package_length_func is not registered in the current thread",
            );
        }
        callable
    }

    fn length(callable: &callable::Callable, bytes: &[u8]) -> Option<usize> {
        let data = Owned::string(ZString::new(bytes));
        let retval = Owned::default();
        let mut result = None;
        match call_unlimited(callable, Zvals::one(&data), &retval) {
            Ok(false) => crate::server::fatal(E_WARNING, c"length function handler error"),
            Ok(true) => result = usize::try_from(retval.long()).ok(),
            Err(_) => Bailout.defer(),
        }
        drop(retval);
        drop(data);
        result
    }
}

/// The "`<class>->on<event> handler error`" warning of a failed call.
pub(crate) fn handler_error(event: &str) -> Result<(), Bailout> {
    if failed(event) == Called::Bailout {
        return Err(Bailout);
    }
    Ok(())
}

pub(crate) use crate::server::set_last_error;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lifecycle_event_is_named() {
        for kind in [
            ServerCallback::Start,
            ServerCallback::ManagerStart,
            ServerCallback::ManagerStop,
            ServerCallback::BeforeShutdown,
            ServerCallback::Shutdown,
            ServerCallback::WorkerStart,
            ServerCallback::BeforeReload,
            ServerCallback::AfterReload,
            ServerCallback::WorkerStop,
            ServerCallback::WorkerExit,
        ] {
            let (event, helper, _) = lifecycle(kind).unwrap();
            assert_eq!(event.as_bytes(), helper.to_bytes());
        }
        assert!(lifecycle(ServerCallback::WorkerError).is_none());
        assert!(lifecycle(ServerCallback::PipeMessage).is_none());
    }
}
