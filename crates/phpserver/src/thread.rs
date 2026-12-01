//! A thread-mode Server (`SW_THREAD`): the settings its worker threads share,
//! the PHP thread each worker runs in, and `start()` inside that thread, which
//! runs the worker's body.
use crate::lifecycle::{Props, ServerObject};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError, atomic::Ordering},
};
use swoole_rs_corebase::{CellExt, Thread};
use swoole_rs_phpthread::Arguments;
use swoole_rs_server::Mode;
use swoole_rs_server::thread_mode::set_worker_thread_start;
use swoole_rs_server::{SharedServer, view};
use swoole_rs_zend::{
    Key, OwnedArray, Value,
    bailout::{self, Bailout},
};

/// What every worker thread starts its PHP request with: the bootstrap script
/// and the `init_arguments` result.
struct Start {
    bootstrap: Vec<u8>,
    argv: Option<Arguments>,
}

/// The running thread-mode server's [`Start`], while `with_start` runs.
static START: Mutex<Option<Arc<Start>>> = Mutex::new(None);

/// The settings `copy_setting` serialized for the worker threads, until `free_setting`.
static SETTING: Mutex<Option<Arc<[u8]>>> = Mutex::new(None);

/// Replace the serialized settings.
fn set_setting(setting: Option<Arc<[u8]>>) {
    *SETTING.lock().unwrap_or_else(PoisonError::into_inner) = setting;
}

/// Replace the running server's [`Start`].
fn set_start(start: Option<Start>) {
    *START.lock().unwrap_or_else(PoisonError::into_inner) = start.map(Arc::new);
}

thread_local! {
    /// Upstream's `worker_thread_fn`: this worker thread's body, which
    /// [`start_thread`] keeps here while the thread's script runs. Taken out and
    /// put back, never borrowed.
    static MAIN: Cell<Option<Rc<dyn Fn()>>> = const { Cell::new(None) };
}

/// Thread mode, in a build with `SW_THREAD`.
fn thread_mode(serv: view::Server<'_>) -> bool {
    crate::server::THREAD.load(Ordering::Relaxed) && serv.config().mode_ == Mode::Thread
}

/// What `__construct` may do.
pub(crate) enum Admission {
    /// Create the server: there is none yet.
    New,
    /// Bind this worker thread's server.
    Worker(SharedServer),
    /// Refuse: not the main thread.
    NotMainThread,
    /// Refuse: a server already exists.
    Running,
}

/// `__construct`'s check.
pub(crate) fn admit() -> Admission {
    let current = SharedServer::current();
    if !crate::server::THREAD.load(Ordering::Relaxed) {
        return if current.is_none() {
            Admission::New
        } else {
            Admission::Running
        };
    }
    if let Some(server) = current
        && server.view().is_worker_thread()
    {
        return Admission::Worker(server);
    }
    if swoole_rs_zend::is_main_thread() {
        Admission::New
    } else {
        Admission::NotMainThread
    }
}

/// `start()` on a worker thread: the settings the master serialized, this
/// thread's coroutine options, then the worker's body. `None`: not a worker
/// thread.
pub(crate) fn worker(
    object: ServerObject<'_>,
    serv: view::Server<'_>,
) -> Option<Result<(), Bailout>> {
    if !serv.is_worker_thread() {
        return None;
    }
    Some(run_worker(object, serv))
}

fn run_worker(object: ServerObject<'_>, serv: view::Server<'_>) -> Result<(), Bailout> {
    let text = SETTING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let text = text.as_deref().unwrap_or_default();
    let (setting, restored, bailed) =
        swoole_rs_phpswoole::unserialize_from(c"php_swoole_unserialize", text);
    bailed?;
    let Some(options) = setting
        .array()
        .filter(|_| restored && swoole_rs_phpswoole::setting_ok())
    else {
        swoole_rs_phpswoole::invalid_setting(c"failed to restore worker settings");
        return bailout::outcome(());
    };
    Props::own(object).set(c"setting", &setting);
    // The coroutine options are thread-local: each worker thread sets them once.
    if !swoole_rs_phpcoroutines::set_coroutine_option(options) || !swoole_rs_phpswoole::setting_ok()
    {
        return bailout::outcome(());
    }
    // A conversion's bailout ends the start here, as upstream's did.
    if bailout::pending() {
        return Err(Bailout);
    }
    let php_length: swoole_rs_clients::protocol::GetPackageLength =
        swoole_rs_phpswoole::length::length::<crate::dispatch::Length>;
    if serv.ports().iter().any(|port| {
        let config = port.config();
        config
            .protocol
            .get()
            .get_package_length
            .is_some_and(|get| std::ptr::fn_addr_eq(get, php_length))
            && config.length_owner().is_none()
    }) {
        swoole_rs_phpswoole::invalid_setting(
            c"package_length_func must be registered in each worker thread",
        );
        return bailout::outcome(());
    }
    let main = MAIN.with(|slot| slot.with_taken(|main| main.clone()));
    let Some(main) = main else {
        return Ok(());
    };
    // The ThreadFactory's body runs the worker's loop, whose frames own nothing a
    // bailout skips.
    swoole_rs_zend::contain_with(&*main)
}

/// `start()` in thread mode, before the server starts: the bootstrap script,
/// the `init_arguments` result, and the thread starter; the runtime hooks are
/// enabled before any thread is created.
pub(crate) fn with_start(
    object: ServerObject<'_>,
    serv: view::Server<'_>,
    start: impl FnOnce(),
) -> Result<(), Bailout> {
    if !thread_mode(serv) {
        start();
        return Ok(());
    }
    let this = object.value();
    // The Server class declares `bootstrap`; read again after the write.
    let bootstrap = || {
        this.property(c"bootstrap")
            .as_deref()
            .map_or(&[][..], string_of)
            .to_vec()
    };
    if bootstrap().is_empty()
        && let Some(path) = swoole_rs_phpthread::main_script()
    {
        Props::own(object).string(c"bootstrap", &path);
    }
    let bootstrap = bootstrap();
    let argv = init_arguments(object)?;
    if !swoole_rs_phpswoole::setting_ok() {
        return Ok(());
    }
    let flags = swoole_rs_phpcoroutines::hook_flags();
    if flags > 0 {
        swoole_rs_phpruntime::enable_hook(flags)?;
    }
    set_start(Some(Start { bootstrap, argv }));
    set_worker_thread_start(Some(start_thread));
    start();
    set_worker_thread_start(None);
    set_start(None);
    Ok(())
}

/// A string property's bytes (upstream reads it as a string); empty otherwise.
fn string_of(slot: &Value) -> &[u8] {
    slot.bytes().unwrap_or_default()
}

/// `init_arguments()`'s array, copied for the threads.
fn init_arguments(object: ServerObject<'_>) -> Result<Option<Arguments>, Bailout> {
    let callable = object.init_arguments();
    if callable.is_null() {
        return Ok(None);
    }
    let result = callable.call()?;
    result.array().map(Arguments::copy).transpose()
}

/// The thread starter: this `ThreadFactory` thread becomes a PHP thread running
/// the bootstrap script, whose `start()` runs `run`.
fn start_thread(fresh: swoole_rs_corebase::Fresh, thread: &Thread, run: Rc<dyn Fn()>) {
    // `prepare` set it before the server started threads; `release` clears it
    // once `start()` returned, after every thread ended.
    let start = START.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(start) = start else { return };
    MAIN.set(Some(run));
    swoole_rs_phpthread::run(
        fresh,
        &start.bootstrap,
        start.argv.clone(),
        || thread.enter(),
        |status| thread.exit(status),
    );
    MAIN.set(None);
}

/// `copy_setting`: the serializable settings, serialized for the worker
/// threads to read back.
pub(crate) fn copy_setting(setting: &Value) -> Result<(), Bailout> {
    // `zend_array_dup` of the settings, without the elements that don't serialize.
    let mut copy = OwnedArray::default();
    if let Some(setting) = setting.array() {
        let mut entries = setting.entries();
        while let Some((key, value)) = entries.next_keyed() {
            if !swoole_rs_phpswoole::sw_zval_is_serializable(value) {
                continue;
            }
            match key {
                Key::Name(name) => copy.insert(name, value.copy()),
                Key::Index(index) => copy.insert_index(index, value.copy()),
            }
        }
    }
    let copy = copy.into_owned();
    let (serialized, bailed) = swoole_rs_phpswoole::serialize(&copy);
    drop(copy);
    bailed?;
    if let Some(serialized) = serialized {
        set_setting(Some(Arc::from(serialized)));
    }
    Ok(())
}

/// Before the Server is deleted: the serialized settings go.
pub(crate) fn free_setting(serv: view::Server<'_>) {
    if !thread_mode(serv) {
        return;
    }
    set_setting(None);
}
