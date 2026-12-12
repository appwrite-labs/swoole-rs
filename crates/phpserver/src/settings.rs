//! `Swoole\Server::set()`: every option's lookup, conversion, bounds and the
//! order upstream reads them in, written straight into the Server's Rust
//! records, including the build switches config.h would define.
use crate::lifecycle::ServerObject;
use crate::server::{server, set_last_error};
use std::{
    ffi::{CStr, c_int},
    sync::atomic::Ordering,
};
use swoole_rs_corebase::CCast;
use swoole_rs_server::{ServerText, server_methods, view};
use swoole_rs_zend::{Array, Call, E_WARNING, Owned, Value, ZString, bailout, message, report};

const SW_ERROR_SERVER_UNRELATED_THREAD: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_SERVER_UNRELATED_THREAD as c_int;
/// `SW_WORKER_MIN_REQUEST`.
const WORKER_MIN_REQUEST: i64 = swoole_rs_corebase::constants::SW_WORKER_MIN_REQUEST as i64;

/// Server fields by id (`SWR_PHPSERVER_SET_*`).
mod field {
    pub(super) const DAEMONIZE: u32 = 1;
    pub(super) const REACTOR_NUM: u32 = 2;
    pub(super) const SINGLE_THREAD: u32 = 3;
    pub(super) const WORKER_NUM: u32 = 4;
    pub(super) const MAX_WAIT_TIME: u32 = 5;
    pub(super) const MAX_QUEUED_BYTES: u32 = 6;
    pub(super) const MAX_CONCURRENCY: u32 = 7;
    pub(super) const WORKER_MAX_CONCURRENCY: u32 = 8;
    pub(super) const ENABLE_COROUTINE: u32 = 9;
    pub(super) const DISPATCH_MODE: u32 = 10;
    pub(super) const SEND_YIELD: u32 = 11;
    pub(super) const DISCARD_TIMEOUT_REQUEST: u32 = 12;
    pub(super) const ENABLE_UNSAFE_EVENT: u32 = 13;
    pub(super) const ENABLE_DELAY_RECEIVE: u32 = 14;
    pub(super) const ENABLE_REUSE_PORT: u32 = 15;
    pub(super) const TASK_OBJECT: u32 = 16;
    pub(super) const EVENT_OBJECT: u32 = 17;
    pub(super) const TASK_ENABLE_COROUTINE: u32 = 18;
    pub(super) const TASK_WORKER_NUM: u32 = 19;
    pub(super) const TASK_IPC_MODE: u32 = 20;
    pub(super) const TASK_MAX_REQUEST: u32 = 21;
    pub(super) const TASK_MAX_REQUEST_GRACE: u32 = 22;
    pub(super) const MAX_CONNECTION: u32 = 23;
    pub(super) const START_SESSION_ID: u32 = 24;
    pub(super) const HEARTBEAT_CHECK_INTERVAL: u32 = 25;
    pub(super) const MAX_REQUEST: u32 = 26;
    pub(super) const MAX_REQUEST_GRACE: u32 = 27;
    pub(super) const RELOAD_ASYNC: u32 = 28;
    pub(super) const OPEN_CPU_AFFINITY: u32 = 29;
    pub(super) const HTTP_PARSE_COOKIE: u32 = 30;
    pub(super) const HTTP_PARSE_POST: u32 = 31;
    pub(super) const HTTP_PARSE_FILES: u32 = 32;
    pub(super) const HTTP_COMPRESSION: u32 = 33;
    pub(super) const HTTP_COMPRESSION_LEVEL: u32 = 34;
    pub(super) const COMPRESSION_MIN_LENGTH: u32 = 35;
    pub(super) const WEBSOCKET_COMPRESSION: u32 = 36;
    pub(super) const UPLOAD_MAX_FILESIZE: u32 = 37;
    pub(super) const ENABLE_STATIC_HANDLER: u32 = 38;
    pub(super) const HTTP_AUTOINDEX: u32 = 39;
    pub(super) const INPUT_BUFFER_SIZE: u32 = 40;
    pub(super) const OUTPUT_BUFFER_SIZE: u32 = 41;
    pub(super) const MESSAGE_QUEUE_KEY: u32 = 42;
    /// Read-only facts.
    pub(super) const CPU_NUM: u32 = 100;
    pub(super) const GLOBAL_ENABLE_COROUTINE: u32 = 101;
    /// Build switches: `HAVE_REUSEPORT` on Linux, `HAVE_CPU_AFFINITY`,
    /// `SW_HAVE_COMPRESSION`, `SW_HAVE_ZLIB`, `HAVE_MSGQUEUE`, `SW_THREAD`.
    pub(super) const HAVE_REUSE_PORT: u32 = 110;
    pub(super) const HAVE_CPU_AFFINITY: u32 = 111;
    pub(super) const HAVE_COMPRESSION: u32 = 112;
    pub(super) const HAVE_ZLIB: u32 = 113;
    pub(super) const HAVE_MSGQUEUE: u32 = 114;
    pub(super) const THREAD: u32 = 115;
    pub(super) const PATH_MAX: u32 = 116;
}

/// `serv->reload_async = true` (`on_before_start` with coroutines on).
pub(crate) fn set_reload_async(serv: view::Server<'_>) {
    serv.config().reload_async.set(true);
}

/// The Server field `id` (`field::*`), read as C++ reads it.
fn fact(serv: view::Server<'_>, id: u32) -> i64 {
    use field as f;
    use swoole_rs_corebase::{Switch, built_with};
    let config = serv.config();
    match id {
        f::WORKER_MAX_CONCURRENCY => i64::from(config.worker_max_concurrency.get()),
        f::MAX_CONCURRENCY => i64::from(
            serv.counters()
                .max_concurrency
                .load(core::sync::atomic::Ordering::Relaxed),
        ),
        f::ENABLE_COROUTINE => i64::from(config.enable_coroutine.get()),
        f::DISPATCH_MODE => i64::from(config.dispatch_mode.get().0),
        f::TASK_IPC_MODE => i64::from(config.task_ipc_mode.get()),
        f::TASK_ENABLE_COROUTINE => i64::from(config.task_enable_coroutine.get()),
        f::CPU_NUM => i64::from(swoole_rs_corebase::swr_v1_core_cpu_num()),
        f::GLOBAL_ENABLE_COROUTINE => i64::from(swoole_rs_corebase::swr_v1_core_enable_coroutine()),
        f::PATH_MAX => i64::from(libc::PATH_MAX),
        f::HAVE_CPU_AFFINITY => i64::from(built_with(Switch::Affinity)),
        // Upstream only exposes enable_reuse_port on Linux.
        f::HAVE_REUSE_PORT => i64::from(cfg!(target_os = "linux") && built_with(Switch::ReusePort)),
        f::HAVE_MSGQUEUE => i64::from(built_with(Switch::MsgQueue)),
        f::HAVE_COMPRESSION => i64::from(swoole_rs_phpswoole::codecs() != 0),
        f::HAVE_ZLIB => i64::from(built_with(Switch::Zlib)),
        f::THREAD => i64::from(crate::server::THREAD.load(Ordering::Relaxed)),
        _ => 0,
    }
}

/// `serv-><field> = v` for the Server field `id`, converted as C++ assigns it.
fn apply(serv: view::Server<'_>, id: u32, v: i64) {
    use field as f;
    let c = serv.config();
    let on = v != 0;
    match id {
        f::DAEMONIZE => c.daemonize.set(on),
        f::REACTOR_NUM => c.reactor_num.set(v.c_cast::<u16>()),
        f::SINGLE_THREAD => c.single_thread.set(on),
        f::WORKER_NUM => c.worker_num.set(v.c_cast::<u32>()),
        f::MAX_WAIT_TIME => c.max_wait_time.set(v.c_cast::<u32>()),
        f::MAX_QUEUED_BYTES => c.max_queued_bytes.set(v.c_cast::<u32>()),
        f::MAX_CONCURRENCY => serv
            .counters()
            .max_concurrency
            .store(limit(v), core::sync::atomic::Ordering::Relaxed),
        f::WORKER_MAX_CONCURRENCY => c.worker_max_concurrency.set(limit(v)),
        f::ENABLE_COROUTINE => c.enable_coroutine.set(on),
        f::DISPATCH_MODE => c
            .dispatch_mode
            .set(swoole_rs_server::DispatchMode(v.c_cast::<u8>())),
        f::SEND_YIELD => c.send_yield.set(on),
        f::DISCARD_TIMEOUT_REQUEST => c.discard_timeout_request.set(on),
        f::ENABLE_UNSAFE_EVENT => c.enable_unsafe_event.set(on),
        f::ENABLE_DELAY_RECEIVE => c.enable_delay_receive.set(on),
        f::ENABLE_REUSE_PORT => c.enable_reuse_port.set(on),
        f::TASK_OBJECT => c.task_object.set(on),
        f::EVENT_OBJECT => c.event_object.set(on),
        f::TASK_ENABLE_COROUTINE => c.task_enable_coroutine.set(on),
        f::TASK_WORKER_NUM => c.task_worker_num.set(v.c_cast::<u32>()),
        f::TASK_IPC_MODE => c.task_ipc_mode.set(v.c_cast::<u8>()),
        f::TASK_MAX_REQUEST => c.task_max_request.set(v.c_cast::<u32>()),
        f::TASK_MAX_REQUEST_GRACE => c.task_max_request_grace.set(v.c_cast::<u32>()),
        f::MAX_CONNECTION => server_methods::set_max_connection(serv, v.c_cast::<u32>()),
        f::START_SESSION_ID => {
            let round = v.min(i64::from(u32::MAX));
            serv.counters()
                .session_round
                .store(round, core::sync::atomic::Ordering::Relaxed);
        }
        f::HEARTBEAT_CHECK_INTERVAL => c.heartbeat_check_interval.set(v.c_cast::<u16>()),
        f::MAX_REQUEST => c.max_request.set(v.c_cast::<u32>()),
        f::MAX_REQUEST_GRACE => c.max_request_grace.set(v.c_cast::<u32>()),
        f::RELOAD_ASYNC => c.reload_async.set(on),
        f::OPEN_CPU_AFFINITY => c.open_cpu_affinity.set(on),
        f::HTTP_PARSE_COOKIE => c.http_parse_cookie.set(on),
        f::HTTP_PARSE_POST => c.http_parse_post.set(on),
        f::HTTP_PARSE_FILES => c.http_parse_files.set(on),
        f::HTTP_COMPRESSION => c.http_compression.set(on),
        f::HTTP_COMPRESSION_LEVEL => c.http_compression_level.set(v.c_cast::<u8>()),
        f::COMPRESSION_MIN_LENGTH => c.compression_min_length.set(v.c_cast::<u32>()),
        f::WEBSOCKET_COMPRESSION => c.websocket_compression.set(on),
        f::UPLOAD_MAX_FILESIZE => c.upload_max_filesize.set(v.c_cast::<usize>()),
        f::ENABLE_STATIC_HANDLER => c.enable_static_handler.set(on),
        f::HTTP_AUTOINDEX => c.http_autoindex.set(on),
        f::INPUT_BUFFER_SIZE => c.input_buffer_size.set(v.c_cast::<u32>()),
        f::OUTPUT_BUFFER_SIZE => c.output_buffer_size.set(v.c_cast::<u32>()),
        f::MESSAGE_QUEUE_KEY => c.message_queue_key.set(v.c_cast::<u64>()),
        _ => unreachable!("not a Server field: {id}"),
    }
}

/// A concurrency limit, for which `0` is unlimited.
fn limit(v: i64) -> u32 {
    if v.c_cast::<u32>() == 0 {
        u32::MAX
    } else {
        v.c_cast::<u32>()
    }
}

/// The settings array and the Server being configured.
pub(crate) struct Settings<'a> {
    pub(crate) serv: view::Server<'a>,
    pub(crate) vht: Option<&'a Array>,
}

/// Stop applying settings after an exception or a bailout.
pub(crate) struct Stop;

pub(crate) fn invalid_setting(message: &CStr) -> Stop {
    swoole_rs_phpswoole::invalid_setting(message);
    Stop
}

pub(crate) type Step = Result<(), Stop>;

pub(crate) fn checked() -> Step {
    swoole_rs_phpswoole::setting_ok().then_some(()).ok_or(Stop)
}

impl<'a> Settings<'a> {
    /// The server being configured.
    pub(crate) fn server(&self) -> view::Server<'_> {
        self.serv
    }

    /// `php_swoole_array_get_value(vht, key, ztmp)`: present and not null.
    pub(crate) fn get(&self, key: &CStr) -> Option<&'a Value> {
        self.vht?.get(key.to_bytes())
    }

    fn get_any(&self, keys: &[&CStr]) -> Option<&Value> {
        keys.iter().find_map(|key| self.get(key))
    }

    fn fact(&self, id: u32) -> i64 {
        fact(self.serv, id)
    }

    fn set(&self, id: u32, value: i64) {
        apply(self.serv, id, value);
    }

    pub(crate) fn long(value: &Value) -> Result<i64, Stop> {
        let value = value.long();
        checked().map(|()| value)
    }

    pub(crate) fn size(value: &Value) -> Result<i64, Stop> {
        swoole_rs_phpswoole::php_swoole_parse_to_size(value).ok_or(Stop)
    }

    pub(crate) fn truth(value: &Value) -> i64 {
        i64::from(value.truthy())
    }

    /// `zend::String(value)`, handed to `each` and released; `each` doesn't run
    /// after the conversion's bailout, as upstream's code after it didn't.
    pub(crate) fn string<R>(value: &Value, each: impl FnOnce(&[u8]) -> R) -> Result<R, Stop> {
        let string = value.string();
        checked()?;
        Ok(each(string.bytes()))
    }

    /// `serv-><text> = value`.
    fn text(&self, kind: ServerText, value: &[u8]) {
        self.server().set_text(kind, value);
    }

    /// `insert(value)` into a static handler collection.
    fn insert(&self, collection: swoole_rs_server::StaticCollection, value: &[u8]) {
        self.server().insert_static_string(collection, value);
    }

    /// A boolean option.
    fn flag(&self, key: &CStr, id: u32) {
        if let Some(value) = self.get(key) {
            self.set(id, Self::truth(value));
        }
    }

    /// An integer option clamped to `[min, max]`.
    fn clamped(&self, key: &CStr, id: u32, min: i64, max: i64) -> Step {
        if let Some(value) = self.get(key) {
            self.set(id, Self::long(value)?.clamp(min, max));
        }
        Ok(())
    }

    /// A string option.
    fn string_option(&self, key: &CStr, each: impl FnOnce(&[u8])) -> Step {
        if let Some(value) = self.get(key) {
            Self::string(value, each)?;
        }
        Ok(())
    }

    /// Each value of an array option, as a string, raising a setting exception for a non-array.
    fn list(&self, keys: &[&CStr], error: &CStr, each: impl Fn(&[u8])) -> Step {
        let Some(value) = self.get_any(keys) else {
            return Ok(());
        };
        let Some(array) = value.array() else {
            return Err(invalid_setting(error));
        };
        let items: Vec<&Value> = array.entries().map(|(_, item)| item).collect();
        for item in items {
            Self::string(item, &each)?;
        }
        Ok(())
    }
}

/// Native server and listener settings are fixed once the server starts.
pub(crate) fn check_before_start(serv: view::Server<'_>, call: &Call) -> Step {
    if serv.is_started() {
        let name = crate::server::this_class(call);
        let text = message!(
            "server is running, unable to execute {}->set",
            name.to_string_lossy()
        );
        return Err(invalid_setting(text.as_cstr()));
    }
    Ok(())
}

fn set(call: &Call) {
    let Some(serv) = server(call) else { return };
    if serv.is_worker_thread() {
        let Ok(settings) = call.arity(1, 1).and_then(|()| call.array(1)) else {
            return;
        };
        let primary = ServerObject::this(call).port(0);
        if crate::port::worker_length(&primary, settings).is_err() {
            return;
        }
        set_last_error(SW_ERROR_SERVER_UNRELATED_THREAD);
        return call.set_bool(false);
    }
    if check_before_start(serv, call).is_err() {
        return;
    }
    let Ok(vht) = call.arity(1, 1).and_then(|()| call.array(1)) else {
        return call.set_bool(false);
    };
    let s = Settings {
        serv,
        vht: vht.array(),
    };
    // Every early exit after an `E_ERROR` or a deferred bailout leaves the
    // handler, whose last step raises it.
    let this = ServerObject::this(call);
    // Kept to the end: the destructor of a callable this replaces may call set()
    // again, and finds this one complete.
    let _replaced = (this.dispatch_func(), crate::port::length_of(&this.port(0)));
    if let Ok(bootstrap) = options(&s, this) {
        match finish(this, vht, bootstrap) {
            Ok(result) => call.set_bool(result),
            Err(bailed) => bailed.defer(),
        }
    } else if !bailout::pending() {
        call.set_bool(false);
    }
}

/// `$this->ports[0]->set($settings)` (Port's own method), then the merge into
/// `$this->setting`.
fn finish(
    this: ServerObject<'_>,
    settings: &Value,
    bootstrap: Option<ZString>,
) -> Result<bool, bailout::Bailout> {
    let result = this
        .port(0)
        .call_method(Some(&crate::PORT), b"set", &[settings])?;
    if !swoole_rs_phpswoole::setting_ok() || !result.truthy() {
        return Ok(false);
    }
    crate::lifecycle::Props::server(this).merge(c"setting", settings);
    if swoole_rs_phpswoole::setting_ok() && crate::server::THREAD.load(Ordering::Relaxed) {
        let merged = this.value().property(c"setting");
        if let Some(arguments) = merged
            .as_deref()
            .and_then(Value::array)
            .and_then(|a| a.get(b"init_arguments"))
        {
            this.set_init_arguments(arguments);
        }
        if let Some(bootstrap) = bootstrap.filter(|_| swoole_rs_phpswoole::setting_ok()) {
            crate::lifecycle::Props::own(this).set(c"bootstrap", &Owned::string(bootstrap));
        }
    }
    bailout::outcome(true)
}

/// Resolve isolation settings before changing either the PHP or native configuration.
fn isolation(s: &Settings, key: &CStr) -> Result<Option<ZString>, Stop> {
    use swoole_rs_corebase::sys;
    let Some(value) = s.get(key) else {
        return Ok(None);
    };
    let text = value.string();
    checked()?;
    let option = key.to_string_lossy();
    let Ok(name) = CStr::from_bytes_with_nul(text.bytes_with_nul()) else {
        return Err(invalid_setting(
            message!("{option} must not contain null bytes").as_cstr(),
        ));
    };
    if !name.is_empty() {
        let label = name.to_string_lossy();
        if (key == c"user" && sys::user_id(name).is_none())
            || (key == c"group" && sys::group_id(name).is_none())
        {
            return Err(invalid_setting(
                message!("{option} '{label}' does not exist").as_cstr(),
            ));
        }
        if key == c"chroot" {
            let Some(st) = sys::stat(name) else {
                return Err(invalid_setting(
                    message!("cannot access chroot '{label}'").as_cstr(),
                ));
            };
            if st.st_mode & libc::S_IFMT != libc::S_IFDIR {
                return Err(invalid_setting(
                    message!("chroot '{label}' is not a directory").as_cstr(),
                ));
            }
        }
    }
    Ok(Some(text))
}

/// Parse options in upstream order, holding the bootstrap until the port accepts its settings.
fn options(s: &Settings, object: ServerObject<'_>) -> Result<Option<ZString>, Stop> {
    use field as f;
    let Some(vht) = s.vht else {
        return Ok(None);
    };
    let chroot = isolation(s, c"chroot")?;
    let user = isolation(s, c"user")?;
    let group = isolation(s, c"group")?;
    if let Some(value) = s.get(c"task_tmpdir") {
        let dir = value.string();
        checked()?;
        let Ok(dir) = CStr::from_bytes_with_nul(dir.bytes_with_nul()) else {
            swoole_rs_corebase::log::warning(
                c"swoole_set_task_tmpdir",
                format_args!("task tmp_dir must not contain null bytes"),
            );
            return Err(Stop);
        };
        if !swoole_rs_corebase::set_task_tmpdir(dir) {
            return Err(Stop);
        }
    }
    // php_swoole_set_global_option, _coroutine_option and _aio_option; the
    // first defers its fatal error for a size that does not parse.
    if !swoole_rs_phpswoole::set_global(vht) {
        return Err(Stop);
    }
    if !swoole_rs_phpcoroutines::set_coroutine_option(vht) {
        return Err(Stop);
    }
    if !swoole_rs_phpswoole::php_swoole_set_aio_option(vht) {
        return Err(Stop);
    }
    for (kind, value) in [
        (ServerText::Chroot, chroot),
        (ServerText::User, user),
        (ServerText::Group, group),
    ] {
        if let Some(text) = value {
            s.text(kind, text.bytes());
        }
    }
    s.flag(c"daemonize", f::DAEMONIZE);
    s.string_option(c"pid_file", |v| s.text(ServerText::PidFile, v))?;
    if let Some(value) = s.get(c"reactor_num") {
        let v = Settings::long(value)?.clamp(0, i64::from(u16::MAX));
        s.set(f::REACTOR_NUM, if v == 0 { s.fact(f::CPU_NUM) } else { v });
    }
    s.flag(c"single_thread", f::SINGLE_THREAD);
    if let Some(value) = s.get(c"worker_num") {
        let v = Settings::long(value)?.clamp(0, i64::from(u32::MAX));
        s.set(f::WORKER_NUM, if v == 0 { s.fact(f::CPU_NUM) } else { v });
    }
    s.clamped(c"max_wait_time", f::MAX_WAIT_TIME, 0, i64::from(u32::MAX))?;
    if let Some(value) = s.get(c"max_queued_bytes") {
        s.set(
            f::MAX_QUEUED_BYTES,
            Settings::size(value)?.clamp(0, i64::from(u32::MAX)),
        );
    }
    if let Some(value) = s.get(c"max_concurrency") {
        let v = Settings::long(value)?.clamp(1, i64::from(u32::MAX));
        s.set(f::MAX_CONCURRENCY, v);
        if s.fact(f::WORKER_MAX_CONCURRENCY) == i64::from(u32::MAX) {
            s.set(f::WORKER_MAX_CONCURRENCY, s.fact(f::MAX_CONCURRENCY));
        }
    }
    s.clamped(
        c"worker_max_concurrency",
        f::WORKER_MAX_CONCURRENCY,
        1,
        i64::from(u32::MAX),
    )?;
    match s.get(c"enable_coroutine") {
        Some(value) => s.set(f::ENABLE_COROUTINE, Settings::truth(value)),
        None => s.set(f::ENABLE_COROUTINE, s.fact(f::GLOBAL_ENABLE_COROUTINE)),
    }
    if let Some(value) = s.get(c"http2_cancel_on_stream_reset") {
        s.server()
            .config()
            .http2_cancel_on_stream_reset
            .set(value.truthy());
    }
    if let Some(value) = s.get(c"send_timeout") {
        let v = value.double();
        checked()?;
        s.server().config().send_timeout.set(v);
    }
    s.clamped(c"dispatch_mode", f::DISPATCH_MODE, 0, i64::from(u8::MAX))?;
    match s.get(c"send_yield") {
        Some(value) => {
            let on = Settings::truth(value);
            s.set(f::SEND_YIELD, on);
            let mode = s.fact(f::DISPATCH_MODE);
            if on != 0 && !(mode == 2 || mode == 4) {
                return Err(invalid_setting(
                    c"'send_yield' option can only be set when using dispatch_mode=2/4",
                ));
            }
        }
        None => s.set(f::SEND_YIELD, s.fact(f::ENABLE_COROUTINE)),
    }
    if let Some(value) = s.get(c"dispatch_func") {
        if s.server().config().mode_ != swoole_rs_server::Mode::Process {
            return Err(invalid_setting(
                c"dispatch_func is only supported in PROCESS mode",
            ));
        }
        let callable = swoole_rs_phpswoole::setting_callable(value).ok_or(Stop)?;
        crate::dispatch::set_dispatch_func(s.serv, object, callable).map_err(|bailed| {
            bailed.defer();
            Stop
        })?;
    }
    workers(s)?;
    http(s)
}

fn thread_options(s: &Settings) -> Result<Option<ZString>, Stop> {
    let bootstrap = s.get(c"bootstrap").map(Value::string);
    checked()?;
    if let Some(value) = s.get(c"init_arguments") {
        let valid = swoole_rs_zend::host::callable::is_callable(value).map_err(|bailed| {
            bailed.defer();
            Stop
        })?;
        checked()?;
        if !valid {
            return Err(invalid_setting(c"init_arguments must be callable or null"));
        }
    }
    Ok(bootstrap)
}

/// The task, worker and connection options.
fn workers(s: &Settings) -> Step {
    use field as f;
    s.flag(c"discard_timeout_request", f::DISCARD_TIMEOUT_REQUEST);
    s.flag(c"enable_unsafe_event", f::ENABLE_UNSAFE_EVENT);
    s.flag(c"enable_delay_receive", f::ENABLE_DELAY_RECEIVE);
    if s.fact(f::HAVE_REUSE_PORT) != 0 {
        s.flag(c"enable_reuse_port", f::ENABLE_REUSE_PORT);
    }
    if let Some(value) = s.get_any(&[c"task_use_object", c"task_object"]) {
        s.set(f::TASK_OBJECT, Settings::truth(value));
    }
    if let Some(value) = s.get(c"event_object") {
        let on = Settings::truth(value);
        s.set(f::EVENT_OBJECT, on);
        if on != 0 {
            s.set(f::TASK_OBJECT, 1);
        }
    }
    s.flag(c"task_enable_coroutine", f::TASK_ENABLE_COROUTINE);
    s.clamped(
        c"task_worker_num",
        f::TASK_WORKER_NUM,
        0,
        i64::from(u32::MAX),
    )?;
    s.clamped(c"task_ipc_mode", f::TASK_IPC_MODE, 0, i64::from(u8::MAX))?;
    if let Some(value) = s.get(c"task_max_request") {
        let v = Settings::long(value)?.clamp(0, i64::from(u32::MAX));
        s.set(f::TASK_MAX_REQUEST, v);
        if let Some(grace) = s.get(c"task_max_request_grace") {
            s.set(
                f::TASK_MAX_REQUEST_GRACE,
                Settings::long(grace)?.clamp(0, i64::from(u32::MAX)),
            );
        } else if v > WORKER_MIN_REQUEST {
            s.set(f::TASK_MAX_REQUEST_GRACE, v / 2);
        }
    }
    if let Some(value) = s.get_any(&[c"max_connection", c"max_conn"]) {
        s.set(
            f::MAX_CONNECTION,
            Settings::long(value)?.clamp(0, i64::from(u32::MAX)),
        );
    }
    if let Some(value) = s.get(c"start_session_id") {
        s.set(f::START_SESSION_ID, Settings::long(value)?);
    }
    if let Some(value) = s.get(c"heartbeat_check_interval") {
        s.set(
            f::HEARTBEAT_CHECK_INTERVAL,
            Settings::long(value)?.clamp(0, i64::from(u16::MAX)),
        );
    } else if let Some(value) = s.get(c"heartbeat_idle_time") {
        let v = Settings::long(value)?;
        s.set(f::HEARTBEAT_CHECK_INTERVAL, if v > 2 { v / 2 } else { 1 });
    }
    if let Some(value) = s.get(c"max_request") {
        let v = Settings::long(value)?.clamp(0, i64::from(u32::MAX));
        s.set(f::MAX_REQUEST, v);
        if let Some(grace) = s.get(c"max_request_grace") {
            s.set(
                f::MAX_REQUEST_GRACE,
                Settings::long(grace)?.clamp(0, i64::from(u32::MAX)),
            );
        } else if v > WORKER_MIN_REQUEST {
            s.set(f::MAX_REQUEST_GRACE, v / 2);
        }
    }
    s.flag(c"reload_async", f::RELOAD_ASYNC);
    s.flag(c"open_cpu_affinity", f::OPEN_CPU_AFFINITY);
    if s.fact(f::HAVE_CPU_AFFINITY) != 0
        && let Some(value) = s.get(c"cpu_affinity_ignore")
    {
        cpu_affinity_ignore(s, value)?;
    }
    Ok(())
}

/// The CPUs `swoole_get_cpu_affinity` allows this process, or its errno.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn affinity() -> Result<Vec<c_int>, c_int> {
    let mut set = swoole_rs_corebase::ossupport::CpuSet::empty();
    if !set.get_process(swoole_rs_corebase::sys::getpid()) {
        return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0));
    }
    Ok(set
        .cpus()
        .filter_map(|cpu| c_int::try_from(cpu).ok())
        .collect())
}

/// No `HAVE_CPU_AFFINITY`: `set()` never asks.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature the affinity targets share"
)]
fn affinity() -> Result<Vec<c_int>, c_int> {
    Ok(Vec::new())
}

/// `php_swoole_server_set_cpu_affinity_ignore`: the CPUs left to bind workers
/// to once `value`'s are taken out of this process's affinity.
fn cpu_affinity_ignore(s: &Settings, value: &Value) -> Step {
    let Some(ignored) = value.array() else {
        return Err(invalid_setting(c"cpu_affinity_ignore must be array"));
    };
    let mut cpus = affinity().map_err(|_| invalid_setting(c"sched_getaffinity() failed"))?;
    let items: Vec<&Value> = ignored.entries().map(|(_, item)| item).collect();
    for item in items {
        let cpu = Settings::long(item)?;
        cpus.retain(|&available| i64::from(available) != cpu);
    }
    if cpus.is_empty() {
        return Err(invalid_setting(
            c"cpu_affinity_ignore excludes all available CPUs",
        ));
    }
    s.server().config().cpu_affinity_available.set(cpus);
    Ok(())
}

/// The HTTP, buffer, queue and thread options, and the final checks.
fn http(s: &Settings) -> Result<Option<ZString>, Stop> {
    use field as f;
    s.flag(c"http_parse_cookie", f::HTTP_PARSE_COOKIE);
    s.flag(c"http_parse_post", f::HTTP_PARSE_POST);
    s.flag(c"http_parse_files", f::HTTP_PARSE_FILES);
    if s.fact(f::HAVE_COMPRESSION) != 0 {
        s.flag(c"http_compression", f::HTTP_COMPRESSION);
        if let Some(value) = s.get_any(&[
            c"http_compression_level",
            c"compression_level",
            c"http_gzip_level",
        ]) {
            s.set(
                f::HTTP_COMPRESSION_LEVEL,
                Settings::long(value)?.clamp(0, i64::from(u8::MAX)),
            );
        }
        if let Some(value) = s.get_any(&[c"http_compression_min_length", c"compression_min_length"])
        {
            let size = swoole_rs_phpswoole::nonnegative_setting(
                c"compression_min_length",
                Settings::size(value)?,
            )
            .ok_or(Stop)?;
            s.set(f::COMPRESSION_MIN_LENGTH, i64::from(size));
        }
    }
    if s.fact(f::HAVE_ZLIB) != 0 {
        s.flag(c"websocket_compression", f::WEBSOCKET_COMPRESSION);
    }
    if let Some(value) = s.get(c"upload_tmp_dir") {
        let created = Settings::string(value, |dir| {
            let created = crate::instance::php_swoole_create_dir(dir);
            if created {
                s.server().set_upload_tmp_dir(dir);
            } else {
                let shown = dir.split(|&b| b == 0).next().unwrap_or_default();
                let text = message!(
                    "Unable to create upload_tmp_dir[{}]",
                    String::from_utf8_lossy(shown)
                );
                invalid_setting(text.as_cstr());
            }
            created
        })?;
        if !created {
            return Err(Stop);
        }
    }
    if let Some(value) = s.get(c"upload_max_filesize") {
        let size = Settings::size(value)?;
        swoole_rs_phpswoole::nonnegative_setting(c"upload_max_filesize", size).ok_or(Stop)?;
        s.set(f::UPLOAD_MAX_FILESIZE, size);
    }
    s.flag(c"enable_static_handler", f::ENABLE_STATIC_HANDLER);
    if let Some(value) = s.get(c"document_root") {
        let path_max = s.fact(f::PATH_MAX);
        let configured = Settings::string(value, |root| {
            if i64::try_from(root.len()).unwrap_or(i64::MAX) >= path_max {
                let text = message!("The length of document_root must be less than {path_max}");
                invalid_setting(text.as_cstr());
                return false;
            }
            server_methods::set_document_root(s.serv, root)
        })?;
        if !configured {
            return Err(Stop);
        }
    }
    s.flag(c"http_autoindex", f::HTTP_AUTOINDEX);
    s.list(
        &[c"http_index_files"],
        c"http_index_files must be array",
        |name| {
            if !name.is_empty() {
                s.insert(swoole_rs_server::StaticCollection::IndexFiles, name);
            }
        },
    )?;
    s.list(
        &[c"http_compression_types", c"compression_types"],
        c"http_compression_types must be array",
        |kind| {
            if !kind.is_empty() && s.fact(f::HAVE_COMPRESSION) != 0 {
                s.insert(swoole_rs_server::StaticCollection::CompressionTypes, kind);
            }
        },
    )?;
    s.list(
        &[c"static_handler_locations"],
        c"static_handler_locations num must be array",
        |location| {
            if location.first() == Some(&b'/') {
                s.insert(swoole_rs_server::StaticCollection::Locations, location);
            }
        },
    )?;
    rewrite_rules(s)?;
    if let Some(value) = s.get_any(&[c"input_buffer_size", c"buffer_input_size"]) {
        s.set(
            f::INPUT_BUFFER_SIZE,
            Settings::size(value)?.clamp(0, i64::from(u32::MAX)),
        );
    }
    if let Some(value) = s.get_any(&[c"output_buffer_size", c"buffer_output_size"]) {
        s.set(
            f::OUTPUT_BUFFER_SIZE,
            Settings::size(value)?.clamp(0, i64::from(u32::MAX)),
        );
    }
    if let Some(value) = s.get(c"message_queue_key") {
        let v = Settings::long(value)?;
        // A positive SysV key must fit key_t's unsigned counterpart.
        if v > i64::from(u32::MAX) {
            return Err(invalid_setting(c"message_queue_key is out of range"));
        }
        s.set(f::MESSAGE_QUEUE_KEY, v.max(0));
    }
    let bootstrap = if s.fact(f::THREAD) != 0 {
        thread_options(s)?
    } else {
        None
    };
    let ipc = s.fact(f::TASK_IPC_MODE);
    let queue = ipc == 2 || ipc == 3;
    if s.fact(f::HAVE_MSGQUEUE) == 0 && queue {
        return Err(invalid_setting(c"not support `sysvmsg`"));
    }
    if s.fact(f::TASK_ENABLE_COROUTINE) != 0 && queue {
        return Err(invalid_setting(
            c"cannot use msgqueue when `task_enable_coroutine` is enable",
        ));
    }
    Ok(bootstrap)
}

/// `url_rewrite_rules`: string keys to string replacements.
fn rewrite_rules(s: &Settings) -> Step {
    let Some(value) = s.get(c"url_rewrite_rules") else {
        return Ok(());
    };
    let Some(array) = value.array() else {
        return Err(invalid_setting(c"The `url_rewrite_rules` must be array"));
    };
    for (key, value) in array.entries() {
        let value = value.dereferenced();
        let Some(replacement) = value.bytes() else {
            return Err(invalid_setting(c"The `replacement` must be string"));
        };
        // An integer key has no pattern: an empty one.
        let pattern = key.unwrap_or_default();
        if s.server().add_rewrite_rule(pattern, replacement).is_err() {
            // Upstream would run this rule; here it never matches, so say so once, at set().
            let text = message!(
                "url_rewrite_rules: the pattern '{}' uses a backreference or lookahead, which is not supported; the rule never matches",
                String::from_utf8_lossy(pattern)
            );
            bailout::defer(report(E_WARNING, text.as_cstr()));
            checked()?;
        }
    }
    Ok(())
}

swoole_rs_zend::handlers! {
    zim_swoole_server_set => set;
}
