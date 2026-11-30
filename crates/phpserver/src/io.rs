//! `Swoole\Server`'s `on`, `getCallback`, `listen`, the send family,
//! `sendMessage` and `finish` (also `Swoole\Server\Task::finish`), over the
//! Server's records (crates/server's view) and its Rust methods.
use crate::lifecycle::Props;
use crate::lifecycle::ServerCallback;
use crate::server::{fatal, no_payload, running, server};
use std::ffi::{CStr, CString, c_int};
use swoole_rs_clients::address::assign;
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::{DataHead, net_types::SocketAddress};
use swoole_rs_server::{callbacks::CallbackKind, port_config::PortConfig, server_methods, view};
use swoole_rs_zend::{Call, E_ERROR, E_WARNING, Owned, Value, bailout, message, sys::IS_TRUE};

/// `!serv->is_worker_thread() && serv->is_started()`: too late to configure.
pub(crate) fn closed(serv: view::Server<'_>) -> bool {
    let worker_thread = serv.is_worker_thread();
    !worker_thread && serv.is_started()
}

/// `server_event_map`: lower-case event name, callback type and property.
const EVENTS: [(&str, ServerCallback, &CStr); 14] = [
    ("start", ServerCallback::Start, c"onStart"),
    (
        "beforeshutdown",
        ServerCallback::BeforeShutdown,
        c"onBeforeShutdown",
    ),
    ("shutdown", ServerCallback::Shutdown, c"onShutdown"),
    ("workerstart", ServerCallback::WorkerStart, c"onWorkerStart"),
    ("workerstop", ServerCallback::WorkerStop, c"onWorkerStop"),
    (
        "beforereload",
        ServerCallback::BeforeReload,
        c"onBeforeReload",
    ),
    ("afterreload", ServerCallback::AfterReload, c"onAfterReload"),
    ("task", ServerCallback::Task, c"onTask"),
    ("finish", ServerCallback::Finish, c"onFinish"),
    ("workerexit", ServerCallback::WorkerExit, c"onWorkerExit"),
    ("workererror", ServerCallback::WorkerError, c"onWorkerError"),
    (
        "managerstart",
        ServerCallback::ManagerStart,
        c"onManagerStart",
    ),
    ("managerstop", ServerCallback::ManagerStop, c"onManagerStop"),
    ("pipemessage", ServerCallback::PipeMessage, c"onPipeMessage"),
];

/// The event `name` (`zend_string_tolower`, then an exact match) names.
fn event(name: &[u8]) -> Option<(ServerCallback, &'static CStr)> {
    EVENTS
        .iter()
        .find(|(key, ..)| name.eq_ignore_ascii_case(key.as_bytes()))
        .map(|&(_, kind, property)| (kind, property))
}

/// `zend::String(name)`, looked up as an event. A conversion that leaves a bailout
/// pending finds none; upstream's ended the call there, so callers check for it.
fn lookup(name: &Value) -> Option<(ServerCallback, &'static CStr)> {
    event(name.string().bytes())
}

/// Re-raise a bailout C++ trapped, from the handler, which owns nothing.
/// `method(args)` of the primary port (`Swoole\Server\Port`'s own), on the
/// port object, as `sw_zend_call_method_with_*_params` calls it; a bailout is
/// raised from the handler, which owns nothing.
fn port_call(call: &Call, method: &[u8], args: &[&Value]) -> Owned {
    let port = crate::lifecycle::ServerObject::this(call).port(0);
    match port.call_method(Some(&crate::PORT), method, args) {
        Ok(result) => result,
        Err(bailout) => {
            bailout.defer();
            Owned::default()
        }
    }
}

fn on(call: &Call) {
    let Some(serv) = server(call) else { return };
    if closed(serv) {
        fatal(
            E_WARNING,
            c"server is running, unable to register event callback function",
        );
        return call.set_bool(false);
    }
    if call.arity(2, 2).is_err() {
        return call.set_bool(false);
    }
    let Some((kind, property)) = call.value(1).and_then(lookup) else {
        if bailout::pending() {
            return;
        }
        let args: Vec<&Value> = [call.value(1), call.value(2)]
            .into_iter()
            .flatten()
            .collect();
        let retval = port_call(call, b"on", &args);
        // RETURN_BOOL(Z_BVAL_P(&retval))
        return call.set_bool(retval.kind() == IS_TRUE);
    };
    let object = crate::lifecycle::ServerObject::this(call);
    let set = call.value(2).is_some_and(|cb| {
        let Some((set, replaced)) = object.replace_callback(kind, cb) else {
            return false;
        };
        Props::server(object).set(property, cb);
        // Last: its destructor may call on() again, and finds this one complete.
        drop(replaced);
        set && !bailout::pending()
    });
    call.set_bool(set);
}

fn get_callback(call: &Call) {
    if call.arity(1, 1).is_err() {
        return call.set_bool(false);
    }
    if let Some((_, property)) = call.value(1).and_then(lookup) {
        // `$this`'s own class is the scope (subclasses).
        match call
            .this_value()
            .map(|this| this.read_property(None, property))
        {
            // `RETURN_ZVAL(property, 1, 0)`.
            Some(Ok(Some(value))) if !value.is_null() => return call.set_owned(value),
            Some(Err(bailout)) => return bailout.defer(),
            _ => {}
        }
    }
    if bailout::pending() {
        return;
    }
    let args: Vec<&Value> = call.value(1).into_iter().collect();
    call.set_owned(port_call(call, b"getcallback", &args));
}

fn listen(call: &Call) {
    let Some(serv) = server(call) else { return };
    if closed(serv) {
        fatal(E_WARNING, c"server is running, cannot add listener");
        return call.set_bool(false);
    }
    let parsed = call
        .arity(3, 3)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?, call.long(3, 0)?)));
    let Ok((address, port, kind)) = parsed else {
        return call.set_bool(false);
    };
    let (kind, port) = (kind.c_cast::<c_int>(), port.c_cast::<c_int>());
    let ls = if serv.is_worker_thread() {
        // `serv->get_port(type, host, port)`, compared as C strings.
        let host = address.split(|&byte| byte == 0).next().unwrap_or_default();
        let listening = |config: &PortConfig| {
            config.port.get() == port && config.r#type == kind && config.host_bytes() == host
        };
        serv.find_port(listening)
    } else {
        // The host as C reads it: up to its first NUL.
        let host = address.split(|&byte| byte == 0).next().unwrap_or_default();
        let host = CString::new(host).unwrap_or_default();
        server_methods::add_port(serv, kind, &host, port)
    };
    let Some(ls) = ls else {
        return call.set_bool(false);
    };
    let zport = crate::lifecycle::add_port(crate::lifecycle::ServerObject::this(call), ls);
    // `RETVAL_ZVAL(port_object, 1, 0)`.
    call.set_owned(zport);
}

/// `network::Socket::sendto(host, port, data, length)` on `socket`, its fd and
/// type: the bytes sent, or -1. `host` ends with a NUL, and C reads it up to its first.
fn socket_sendto(
    socket: Option<(c_int, c_int)>,
    host: &[u8],
    port: i64,
    data: &[u8],
) -> Option<usize> {
    let (fd, kind) = socket?;
    let mut address = SocketAddress::default();
    let port = port.c_cast::<c_int>();
    if let Err(error) = assign(&mut address.addr, &mut address.len, kind, host, port, true) {
        swoole_rs_corebase::log::set_last_error(error);
        return None;
    }
    address.sendto(fd, data, 0)
}

fn send(call: &Call) {
    let Some(serv) = running(call) else { return };
    let parsed = call
        .arity(2, 3)
        .and_then(|()| Ok((call.zstr(2)?, call.long(3, -1)?)));
    let (Ok((Some(data), server_socket)), Some(zfd)) = (parsed, call.value(1)) else {
        return call.set_bool(false);
    };
    if zfd.is_null() {
        fatal(E_WARNING, c"fd can not be null");
        return call.set_bool(false);
    }
    let payload = data.bytes();
    if payload.is_empty() {
        no_payload();
        return call.set_bool(false);
    }
    if let Some(path) = zfd.str() {
        let config = serv.config();
        if path.bytes().first() == Some(&b'/') && config.have_dgram_sock.get() {
            let socket = if server_socket == -1 {
                serv.dgram_socket(3)
            } else {
                serv.server_socket(server_socket)
            };
            let sent = socket_sendto(socket, path.bytes_with_nul(), 0, payload) > Some(0);
            return call.set_bool(sent);
        }
    }
    let fd = zfd.long();
    if fd <= 0 {
        fatal(E_WARNING, message!("invalid fd[{fd}]").as_cstr());
        return call.set_bool(false);
    }
    call.set_bool(crate::instance::send(serv, fd, payload));
}

fn sendto(call: &Call) {
    let Some(serv) = running(call) else { return };
    let parsed = call.arity(3, 4).and_then(|()| {
        Ok((
            call.zstr(1)?,
            call.long(2, 0)?,
            call.string(3, b"")?,
            call.long(4, -1)?,
        ))
    });
    let Ok((address, port, data, server_socket)) = parsed else {
        return call.set_bool(false);
    };
    let (host, address) = address.map_or((&[0][..], &[][..]), |a| (a.bytes_with_nul(), a.bytes()));
    if data.is_empty() {
        no_payload();
        return call.set_bool(false);
    }
    let (kind, missing) = if address.first() == Some(&b'/') {
        (
            3,
            c"UnixDgram listener has to be added before executing sendto",
        )
    } else if address.contains(&b':') {
        (2, c"UDP6 listener has to be added before executing sendto")
    } else {
        (1, c"UDP listener has to be added before executing sendto")
    };
    let Some(socket) = serv.dgram_socket(kind) else {
        fatal(E_WARNING, missing);
        return call.set_bool(false);
    };
    let socket = if server_socket < 0 {
        Some(socket)
    } else {
        serv.server_socket(server_socket)
    };
    call.set_bool(socket_sendto(socket, host, port, data).is_some());
}

fn sendfile(call: &Call) {
    let Some(serv) = running(call) else { return };
    if call.arity(2, 5).is_err() {
        return call.set_bool(false);
    }
    let Ok(fd) = call.long(1, 0) else {
        return call.set_bool(false);
    };
    let Some(options) = swoole_rs_phpswoole::SendFile::parse(call, 2) else {
        return call.set_bool(false);
    };
    let filename = options.filename.bytes();
    let (offset, length) = (options.offset, options.length);
    if crate::server::worker_type() == Some(crate::server::WorkerType::Master) {
        let text = message!(
            "can't sendfile[{}] to the connections in master process",
            String::from_utf8_lossy(filename)
        );
        fatal(E_WARNING, text.as_cstr());
        return call.set_bool(false);
    }
    if !swoole_rs_phpswoole::valid_sendfile_range(offset, length) {
        return call.set_bool(false);
    }
    if !options.acquire() {
        return call.set_bool(false);
    }
    let mut delete_file = options.delete;
    let sent = server_methods::sendfile_with_cleanup(
        serv,
        fd,
        filename,
        offset,
        length.c_cast::<usize>(),
        &mut delete_file,
    );
    if delete_file {
        options.release();
    }
    call.set_bool(sent);
}

fn send_message(call: &Call) {
    let Some(serv) = running(call) else { return };
    if !serv.has_callback(CallbackKind::PipeMessage) {
        fatal(E_WARNING, c"onPipeMessage is null, can't use sendMessage");
        return call.set_bool(false);
    }
    let Ok(worker_id) = call.arity(2, 2).and_then(|()| call.long(2, -1)) else {
        return call.set_bool(false);
    };
    if crate::server::in_worker() && worker_id == crate::server::worker_id() {
        fatal(E_WARNING, c"can't send messages to self");
        return call.set_bool(false);
    }
    let config = serv.config();
    let core_worker_num =
        i64::from(config.worker_num.get()) + i64::from(config.task_worker_num.get());
    if worker_id < 0 || worker_id >= core_worker_num {
        let shown = worker_id.c_cast::<i32>();
        fatal(
            E_WARNING,
            message!("worker_id[{shown}] is invalid").as_cstr(),
        );
        return call.set_bool(false);
    }
    let mut buf = swoole_rs_corebase::process::task_file::TaskBuffer::default();
    if call
        .value(1)
        .is_none_or(|data| crate::task::pack(data, &mut buf).is_none())
    {
        return call.set_bool(false);
    }
    let worker_id = u32::try_from(worker_id).unwrap_or(u32::MAX);
    call.set_bool(server_methods::send_pipe_message(serv, worker_id, &mut buf));
}

fn finish(call: &Call) {
    let Some(serv) = running(call) else { return };
    if serv.config().task_enable_coroutine.get() {
        // An `E_ERROR`: its bailout waits for the handler's last step.
        fatal(
            E_ERROR,
            c"please use Swoole\\Server\\Task->finish instead when task_enable_coroutine is enable",
        );
        return;
    }
    if call.arity(1, 1).is_err() {
        return call.set_bool(false);
    }
    finished(call, serv, None);
}

fn task_finish(call: &Call) {
    // `$this` is a Task; an `E_ERROR` when it has no server.
    let Some(serv) = crate::server::task_server(call) else {
        return;
    };
    if !serv.is_started() {
        fatal(E_WARNING, c"server is not running");
        return call.set_bool(false);
    }
    if call.arity(1, 1).is_err() {
        return call.set_bool(false);
    }
    let Some(info) = crate::server::task_info(call) else {
        return;
    };
    finished(call, serv, Some(&info));
}

/// `php_swoole_server_task_finish` of the data argument into the return slot.
fn finished(call: &Call, serv: view::Server<'_>, req: Option<&DataHead>) {
    let Some(data) = call.value(1) else {
        return call.set_bool(false);
    };
    match crate::task::finish_task(serv, data, req) {
        Ok(done) => call.set_bool(done),
        Err(bailout) => bailout.defer(),
    }
}

swoole_rs_zend::handlers! {
    zim_swoole_server_on => on;
    zim_swoole_server_getCallback => get_callback;
    zim_swoole_server_listen => listen;
    zim_swoole_server_send => send;
    zim_swoole_server_sendto => sendto;
    zim_swoole_server_sendfile => sendfile;
    zim_swoole_server_sendMessage => send_message;
    zim_swoole_server_finish => finish;
    zim_swoole_server_task_finish => task_finish;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_match_their_properties_case_insensitively() {
        for (key, kind, property) in EVENTS {
            assert_eq!(event(key.to_uppercase().as_bytes()), Some((kind, property)));
            assert!(property.to_bytes()[2..].eq_ignore_ascii_case(key.as_bytes()));
        }
        assert_eq!(event(b"receive"), None);
        assert_eq!(event(b"start\0"), None);
    }
}
