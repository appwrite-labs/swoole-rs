//! Coroutine socket options, stream imports, socket pairs and client socket settings.
use crate::{
    multicast,
    native::{self, Co, ErrorKind},
    net::{self, warn_sys},
    socket::open,
};
use libc::{c_char, c_int};
use std::ffi::{CStr, CString};
use swoole_rs_clients::protocol::Protocol;
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::net_types::SocketAddress;
use swoole_rs_corebase::tls::{self as tls, Text};
use swoole_rs_phpswoole::{
    SocketSettings as Settings, Switch, built_with, invalid_setting, php_swoole_parse_to_size,
    setting_ok,
};
use swoole_rs_zend::{
    Array, Call, HeldArray, OwnedArray, StreamSocket, Value, bailout, report, sys::E_WARNING,
};

use swoole_rs_corebase::reactor::TimeoutKind;
pub(crate) fn invalid_length_type(kind: u8) {
    let message = [
        b"Unknown package_length_type name '".as_slice(),
        &[kind],
        b"', see pack(). Link: https://php.net/pack",
    ]
    .concat();
    invalid_setting(&text(&message));
}

/// `SW_DATA_EOF_MAXLEN`.
const EOF_MAXLEN: usize = swoole_rs_corebase::constants::SW_DATA_EOF_MAXLEN as usize;
/// `open_fastcgi_protocol`'s length: the record's content and padding lengths
/// plus its 8-byte header. A partial header needs more data.
fn fastcgi_record_length(bytes: &[u8]) -> usize {
    let Some(header) = bytes.first_chunk::<8>() else {
        return 0;
    };
    let content = u16::from_be_bytes([header[4], header[5]]);
    header.len() + usize::from(content) + usize::from(header[6])
}

/// `swoole_type_size`: the byte width of a `pack()` length type, or 0.
fn type_size(kind: u8) -> u8 {
    u8::try_from(swoole_rs_corebase::swoole_type_size(c_char::from_ne_bytes(
        [kind],
    )))
    .unwrap_or_default()
}

/// Validate the delimiter before either client writes it into the protocol.
pub(crate) fn eof_length(eof: &[u8]) -> Option<u8> {
    if !setting_ok() {
        return None;
    }
    if eof.is_empty() {
        invalid_setting(c"package_eof cannot be an empty string");
    } else if eof.len() > EOF_MAXLEN {
        invalid_setting(
            swoole_rs_zend::message!("package_eof max length is {EOF_MAXLEN}").as_cstr(),
        );
    } else {
        return u8::try_from(eof.len()).ok();
    }
    None
}

/// A PHP exception or bailout is pending: upstream never ran past it.
pub(crate) struct Stop;

pub(crate) fn checked() -> Result<(), Stop> {
    if setting_ok() { Ok(()) } else { Err(Stop) }
}

/// `bytes` as C text, cut at a NUL as `%s` reads it.
pub(crate) fn text(bytes: &[u8]) -> CString {
    CString::new(bytes.split(|&b| b == 0).next().unwrap_or_default()).unwrap_or_default()
}

/// `php_swoole_fatal_error(level, "%s", message)`.
fn fatal(level: u32, message: &[u8]) -> Result<(), Stop> {
    let message = text(message);
    net::report(
        ErrorKind::Fatal,
        level.c_cast::<c_int>(),
        &message.to_string_lossy(),
    );
    checked()
}

pub(crate) fn long(value: &Value) -> Result<i64, Stop> {
    value.applied_long().filter(|_| setting_ok()).ok_or(Stop)
}

fn double(value: &Value) -> Result<f64, Stop> {
    value.applied_double().filter(|_| setting_ok()).ok_or(Stop)
}

/// `zend::String(value)`'s bytes.
pub(crate) fn string(value: &Value) -> Result<Vec<u8>, Stop> {
    let copy = value.string().bytes().to_vec();
    checked().map(|()| copy)
}

/// The shared size parser preserves a pending PHP exception.
fn size(value: &Value) -> Result<i64, Stop> {
    php_swoole_parse_to_size(value).ok_or(Stop)
}

/// The socket's `Protocol`, edited by `f`.
fn edit(socket: Co, f: impl FnOnce(&mut Protocol)) {
    socket.handle().edit_protocol(f);
}

/// The settings `which` names applied to `socket`: whether they all applied. Stops
/// at a pending bailout, for the caller's handler to raise.
pub(crate) fn apply(socket: Co, settings: &Array, which: Settings) -> bool {
    let applied = match which {
        Settings::All => set(settings, socket),
        Settings::Protocol => set_protocol(settings, socket),
        Settings::Ssl => set_ssl(settings, socket),
    };
    applied.unwrap_or(false) && setting_ok()
}

/// `php_swoole_socket_set(socket, settings)`: every setting, as [`socket_settings`].
pub fn socket_set(socket: swoole_rs_hooks::co_socket::Co, settings: &Array) -> bool {
    apply(socket.into(), settings, Settings::All)
}

/// `apply` for crates/phpruntime (through crates/phpswoole's families) and the
/// coroutine HTTP server. Settings that are no array apply nothing.
/// # Errors
/// A setting's warning bailed out: the bailout stays pending, for the caller's
/// handler to raise.
pub fn socket_settings(
    socket: swoole_rs_hooks::co_socket::Co,
    settings: &Value,
    which: Settings,
) -> Result<bool, bailout::Bailout> {
    let settings = settings.array();
    let applied = settings.is_some_and(|settings| apply(socket.into(), settings, which));
    bailout::outcome(applied)
}

/// `php_swoole_socket_set_protocol`.
fn set_protocol(s: &Array, socket: Co) -> Result<bool, Stop> {
    if let Some(v) = s.get(b"open_ssl")
        && v.truthy()
        && socket.ssl_context().is_null()
        && !enable_ssl(socket)
    {
        return Ok(false);
    }
    if let Some(v) = s.get(b"open_http2_protocol") {
        socket.set_http2(v.truthy());
    }
    if !socket.ssl_context().is_null() && !set_ssl(s, socket)? {
        return Ok(false);
    }
    if let Some(v) = s.get(b"open_eof_check") {
        socket.set_eof_check(v.truthy());
    }
    if let Some(v) = s.get(b"open_eof_split") {
        let split = v.truthy();
        edit(socket, |p| p.split_by_eof = split);
        if split {
            socket.set_eof_check(true);
        }
    }
    if let Some(v) = s.get(b"package_eof") {
        let eof = string(v)?;
        let length = eof_length(&eof).ok_or(Stop)?;
        edit(socket, |p| {
            p.package_eof_len = length;
            for (slot, byte) in p.package_eof.iter_mut().zip(eof.iter()) {
                *slot = *byte;
            }
        });
    }
    if let Some(v) = s.get(b"open_fastcgi_protocol") {
        socket.set_length_check(v.truthy());
        edit(socket, |p| {
            p.package_length_size = 8;
            p.package_length_offset = 0;
            p.package_body_offset = 0;
            p.get_package_length =
                Some(|_, _, _, packet| Some(fastcgi_record_length(packet.bytes())));
        });
    }
    if let Some(v) = s.get(b"open_mqtt_protocol") {
        let mqtt = v.truthy();
        socket.set_length_check(mqtt);
        if mqtt {
            socket.mqtt_protocol();
        }
    }
    if let Some(v) = s.get(b"open_length_check") {
        socket.set_length_check(v.truthy());
        socket.length_protocol();
    }
    if let Some(v) = s.get(b"package_length_type") {
        let kind = string(v)?.first().copied().unwrap_or(0);
        let width = type_size(kind);
        edit(socket, |p| {
            p.package_length_type = kind;
            p.package_length_size = width;
        });
        if width == 0 {
            invalid_length_type(kind);
            return Ok(false);
        }
    }
    if let Some(v) = s.get(b"package_length_offset") {
        let offset = clamp_u16(long(v)?);
        edit(socket, |p| p.package_length_offset = offset);
    }
    if let Some(v) = s.get(b"package_body_offset") {
        let offset = clamp_u16(long(v)?);
        edit(socket, |p| p.package_body_offset = offset);
    }
    if let Some(v) = s.get(b"package_length_func") {
        let callback = swoole_rs_phpswoole::setting_callable(v).ok_or(Stop)?;
        native::length_callable(socket, callback);
        checked()?;
    }
    if let Some(v) = s.get(b"package_max_length") {
        let max = u32::try_from(size(v)?.clamp(0, i64::from(u32::MAX))).unwrap_or(u32::MAX);
        edit(socket, |p| p.package_max_length = max);
    }
    Ok(true)
}

fn clamp_u16(value: i64) -> u16 {
    u16::try_from(value.clamp(0, i64::from(u16::MAX))).unwrap_or(u16::MAX)
}

fn clamp_u8(value: i64) -> u8 {
    u8::try_from(value.clamp(0, i64::from(u8::MAX))).unwrap_or(u8::MAX)
}

/// `php_swoole_socket_set`.
fn set(s: &Array, socket: Co) -> Result<bool, Stop> {
    let mut ret = true;
    for (key, kind) in [
        (b"timeout".as_slice(), TimeoutKind::ALL),
        (b"connect_timeout", TimeoutKind::CONNECT),
        (b"read_timeout", TimeoutKind::READ),
        (b"write_timeout", TimeoutKind::WRITE),
    ] {
        if let Some(v) = s.get(key) {
            socket.set_timeout(double(v)?, kind);
        }
    }
    let mut bind_port = 0;
    if let Some(v) = s.get(b"bind_port") {
        bind_port = i64::from(clamp_u16(long(v)?));
    }
    let mut bind_address = Vec::new();
    if let Some(v) = s.get(b"bind_address") {
        bind_address = string(v)?;
    }
    if !bind_address.is_empty() && !socket.bind(&bind_address, bind_port) {
        let message =
            socket.with_error(|_, error| [b"failed to bind socket: ", error.to_bytes()].concat());
        invalid_setting(&text(&message));
        return Ok(false);
    }
    if let Some(v) = s.get(b"socket_buffer_size") {
        let size = size(v)?;
        if size <= 0 {
            let message = format!("socket buffer size must be greater than 0, got {size}");
            fatal(E_WARNING, message.as_bytes())?;
            ret = false;
        } else {
            let size = size.c_cast::<c_int>();
            let _ = socket.set_option(libc::SOL_SOCKET, libc::SO_RCVBUF, size)
                && socket.set_option(libc::SOL_SOCKET, libc::SO_SNDBUF, size);
        }
    }
    let kind = socket.kind();
    if let Some(v) = s.get(b"open_tcp_nodelay")
        // Upstream's test: every type but TCP6.
        && (kind == swoole_rs_corebase::constants::SocketType::SW_SOCK_TCP.raw() || kind != swoole_rs_corebase::constants::SocketType::SW_SOCK_TCP6.raw())
    {
        let nodelay = c_int::from(v.truthy());
        socket.with_net(|net| net.edit(|record| record.set_tcp_nodelay(nodelay)));
    }
    if !set_protocol(s, socket)? {
        return Ok(false);
    }
    let inet = swoole_rs_corebase::constants::SocketType::from_raw(kind)
        .is_some_and(|kind| kind.is_tcp() || kind.is_udp());
    if let Some(host) = s.get(b"socks5_host") {
        if !inet {
            invalid_setting(c"Only tcp socket supports socks5 proxy settings");
            return Ok(false);
        }
        let host = string(host)?;
        let Some(port) = s.get(b"socks5_port") else {
            invalid_setting(c"socks5_port should not be null");
            return Ok(false);
        };
        let port = long(port)?;
        let (mut user, mut password) = (Vec::new(), Vec::new());
        if let Some(v) = s.get(b"socks5_username") {
            user = string(v)?;
            match s.get(b"socks5_password") {
                Some(v) if !user.is_empty() => password = string(v)?,
                _ => {
                    invalid_setting(c"proxy password should not be null");
                    return Ok(false);
                }
            }
        }
        socket.proxy(false, &host, port, &user, &password);
    } else if let Some(host) = s.get(b"http_proxy_host") {
        if !inet {
            invalid_setting(c"Only tcp socket supports http proxy settings");
            return Ok(false);
        }
        let host = string(host)?;
        let Some(port) = s.get(b"http_proxy_port") else {
            invalid_setting(c"http_proxy_port should not be null");
            return Ok(false);
        };
        let port = long(port)?;
        let (mut user, mut password) = (Vec::new(), Vec::new());
        if let Some(v) = s
            .get(b"http_proxy_username")
            .or_else(|| s.get(b"http_proxy_user"))
        {
            user = string(v)?;
            match s.get(b"http_proxy_password") {
                Some(v) if !user.is_empty() => password = string(v)?,
                _ => {
                    invalid_setting(c"proxy password should not be null");
                    return Ok(false);
                }
            }
        }
        socket.proxy(true, &host, port, &user, &password);
    }
    Ok(ret)
}

/// `php_swoole_socket_set_ssl`.
fn set_ssl(s: &Array, socket: Co) -> Result<bool, Stop> {
    // A reference of this call's own: the context outlives whatever the settings run.
    let Some(context) = socket.handle().tls_context() else {
        return Ok(true);
    };
    let mut owner = context.borrow_configuration();
    let text = |owner: &mut tls::Lent<'_>, which, v: &Value| -> Result<bool, Stop> {
        Ok(owner.set_text(which, &string(v)?))
    };
    if let Some(v) = s.get(b"ssl_protocols") {
        owner.set_value(tls::Value::Protocols(long(v)?));
    }
    if let Some(v) = s
        .get(b"ssl_compress")
        .or_else(|| s.get(b"ssl_disable_compression"))
    {
        owner.set_value(tls::Value::DisableCompress(!v.truthy()));
    }
    let file_setting =
        |owner: &mut tls::Lent<'_>, key: &[u8], which, what: &str| -> Result<(), Stop> {
            if let Some(v) = s.get(key) {
                let file = string(v)?;
                if !owner.set_text(which, &file) {
                    let message = [
                        format!("ssl {what} file[").as_bytes(),
                        &self::text(&file).into_bytes(),
                        b"] not found",
                    ]
                    .concat();
                    invalid_setting(&self::text(&message));
                    return Err(Stop);
                }
            }
            Ok(())
        };
    file_setting(&mut owner, b"ssl_cert_file", Text::CertFile, "cert")?;
    file_setting(&mut owner, b"ssl_key_file", Text::KeyFile, "key")?;
    let missing = match tls::has_files(&context) {
        (true, false) => Some(c"ssl require key file"),
        (false, true) => Some(c"ssl require cert file"),
        _ => None,
    };
    if let Some(message) = missing {
        invalid_setting(message);
        return Ok(false);
    }
    if let Some(v) = s.get(b"ssl_passphrase") {
        text(&mut owner, Text::Passphrase, v)?;
    }
    if built_with(Switch::TlsHostName)
        && let Some(v) = s.get(b"ssl_host_name")
    {
        text(&mut owner, Text::HostName, v)?;
    }
    if let Some(v) = s.get(b"ssl_verify_host") {
        owner.set_value(tls::Value::VerifyHost(v.truthy()));
    }
    if let Some(v) = s.get(b"ssl_verify_peer") {
        owner.set_value(tls::Value::VerifyPeer(v.truthy()));
    }
    if let Some(v) = s.get(b"ssl_allow_self_signed") {
        owner.set_value(tls::Value::AllowSelfSigned(v.truthy()));
    }
    file_setting(
        &mut owner,
        b"ssl_client_cert_file",
        Text::ClientCertFile,
        "client cert",
    )?;
    if let Some(v) = s.get(b"ssl_cafile") {
        text(&mut owner, Text::Cafile, v)?;
    }
    if let Some(v) = s.get(b"ssl_capath") {
        text(&mut owner, Text::Capath, v)?;
    }
    if let Some(v) = s.get(b"ssl_verify_depth") {
        owner.set_value(tls::Value::VerifyDepth(clamp_u8(long(v)?)));
    }
    if let Some(v) = s.get(b"ssl_ciphers") {
        text(&mut owner, Text::Ciphers, v)?;
    }
    if let Some(v) = s.get(b"ssl_ecdh_curve") {
        text(&mut owner, Text::EcdhCurve, v)?;
    }
    if built_with(Switch::BoringSsl)
        && let Some(v) = s.get(b"ssl_grease")
    {
        owner.set_value(tls::Value::Grease(clamp_u8(long(v)?)));
    }
    Ok(true)
}

/// Turn a client socket's TLS on (`enable_ssl_encrypt`): false if it had it.
pub(crate) fn enable_ssl(socket: Co) -> bool {
    socket.enable_ssl()
}

/// The coroutine socket's descriptor, from its `network::Socket` record.
pub(crate) fn fd(socket: Co) -> c_int {
    socket.with_net(|net| net.fd()).unwrap_or(-1)
}

pub(crate) use swoole_rs_corebase::sys::errno;

pub(crate) use swoole_rs_corebase::sys::getsockopt;
use swoole_rs_corebase::sys::{setsockopt, setsockopt_bytes};

/// `getOption(int $level, int $opt_name): mixed`.
fn get_option(call: &Call) {
    let parsed = call
        .arity(2, 2)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, 0)?)));
    let Ok((level, name)) = parsed else {
        return call.set_bool(false);
    };
    let Some(socket) = open(call) else { return };
    let fd = fd(socket);
    let (level_int, name_int) = (level.c_cast::<c_int>(), name.c_cast::<c_int>());
    let failed = || {
        warn_sys(&format!("getsockopt({fd}, {level}, {name})"), errno());
        call.set_bool(false);
    };
    if level == i64::from(libc::IPPROTO_IP) && name == i64::from(libc::IP_MULTICAST_IF) {
        let mut address = libc::in_addr { s_addr: 0 };
        if getsockopt(fd, level_int, name_int, &mut address).is_err() {
            return failed();
        }
        return match multicast::interface_index(address) {
            Ok(Some(index)) => call.set_long(i64::from(index)),
            Ok(None) => call.set_bool(false),
            Err(Stop) => {}
        };
    } else if level == i64::from(libc::IPPROTO_IPV6) {
        match multicast::get_ipv6(call, socket, level_int, name_int) {
            Ok(Some(true)) | Err(Stop) => return,
            Ok(Some(false)) => return call.set_bool(false),
            Ok(None) => {}
        }
    }
    let socket_level = level == i64::from(libc::SOL_SOCKET);
    if socket_level && name == i64::from(libc::SO_LINGER) {
        let mut linger = libc::linger {
            l_onoff: 0,
            l_linger: 0,
        };
        if getsockopt(fd, level_int, name_int, &mut linger).is_err() {
            return failed();
        }
        call.set_array();
        call.add_assoc_long(c"l_onoff", i64::from(linger.l_onoff));
        call.add_assoc_long(c"l_linger", i64::from(linger.l_linger));
        return;
    }
    if socket_level
        && (name == i64::from(libc::SO_RCVTIMEO) || name == i64::from(libc::SO_SNDTIMEO))
    {
        let kind = if name == i64::from(libc::SO_RCVTIMEO) {
            TimeoutKind::READ
        } else {
            TimeoutKind::WRITE
        };
        let timeout = socket.get_timeout(kind);
        let sec = timeout.c_cast::<i32>();
        call.set_array();
        call.add_assoc_long(c"sec", i64::from(sec));
        call.add_assoc_long(
            c"usec",
            ((timeout - f64::from(sec)) * 1_000_000.0).c_cast::<i64>(),
        );
        return;
    }
    #[cfg(target_os = "linux")]
    if level == i64::from(libc::IPPROTO_TCP) && name == i64::from(libc::TCP_INFO) {
        let mut info: libc::tcp_info = swoole_rs_corebase::sys::zeroed();
        if getsockopt(fd, libc::SOL_TCP, libc::TCP_INFO, &mut info).is_err() {
            warn_sys(&format!("getsockopt({fd}, SOL_TCP, TCP_INFO)"), errno());
            return call.set_bool(false);
        }
        call.set_array();
        for (key, value) in swoole_rs_server::tcp_fields(&info) {
            call.add_assoc_long(key, value.c_cast::<i64>());
        }
        return;
    }
    let mut other: c_int = 0;
    let Ok(length) = getsockopt(fd, level_int, name_int, &mut other) else {
        return failed();
    };
    if length == 1 {
        call.set_long(i64::from(other.to_ne_bytes()[0]));
    } else {
        call.set_long(i64::from(other));
    }
}

/// The array (or object properties) of a `setOption` value, or `None` after
/// the type error upstream throws.
fn option_table(call: &Call, value: &Value, name: &str) -> Option<HeldArray> {
    let table = value.hold().or_else(|| value.properties());
    if table.is_none() && !bailout::pending() {
        let message = format!(
            "must be of type array|object when argument $opt_name is {name}, {} given",
            value.value_name().to_string_lossy()
        );
        call.argument_type_error(3, &CString::new(message).unwrap_or_default());
    }
    table
}

/// The two longs a `setOption` array holds under `keys`; `None` after the
/// missing-key warning.
fn option_pair(table: &HeldArray, keys: [&CStr; 2]) -> Result<Option<[i64; 2]>, Stop> {
    let table = table.array().ok_or(Stop)?;
    let mut found = [None, None];
    for (slot, key) in found.iter_mut().zip(keys) {
        *slot = table.find(key.to_bytes()).map(Value::copy);
        if slot.is_none() {
            let message = format!("no key \"{}\" passed in optval", key.to_string_lossy());
            let message = CString::new(message).unwrap_or_default();
            bailout::defer(report(E_WARNING.c_cast::<i32>(), &message));
            return checked().map(|()| None);
        }
    }
    let mut values = [0; 2];
    for (value, item) in values.iter_mut().zip(found.into_iter().flatten()) {
        *value = long(&item)?;
    }
    Ok(Some(values))
}

/// `setOption(int $level, int $opt_name, mixed $opt_value): bool`.
fn set_option(call: &Call) {
    let parsed = call
        .arity(3, 3)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, 0)?)));
    let (Ok((level, name)), Some(value)) = (parsed, call.value(3)) else {
        return call.set_bool(false);
    };
    let Some(socket) = open(call) else { return };
    let (level_int, name_int) = (level.c_cast::<c_int>(), name.c_cast::<c_int>());
    if level == i64::from(libc::IPPROTO_IP) || level == i64::from(libc::IPPROTO_IPV6) {
        let result = if level == i64::from(libc::IPPROTO_IPV6) {
            multicast::set_ipv6(socket, level_int, name_int, value)
        } else {
            multicast::set_ip(socket, level_int, name_int, value)
        };
        let Ok(result) = result else { return };
        if let Some(ok) = result {
            return call.set_bool(ok);
        }
    }
    let socket_level = level == i64::from(libc::SOL_SOCKET);
    let linger = socket_level && name == i64::from(libc::SO_LINGER);
    // The option, set once every argument is read.
    let set: &dyn Fn(c_int) -> std::io::Result<()> = if linger {
        let Some(table) = option_table(call, value, "SO_LINGER") else {
            return;
        };
        let [on, wait] = match option_pair(&table, [c"l_onoff", c"l_linger"]) {
            Ok(Some(pair)) => pair,
            Ok(None) => return call.set_bool(false),
            Err(Stop) => return,
        };
        for (value, key) in [(on, "l_onoff"), (wait, "l_linger")] {
            if !(0..=i64::from(u16::MAX)).contains(&value) {
                let message = format!("\"{key}\" must be between 0 and {}", u16::MAX);
                call.argument_value_error(3, &CString::new(message).unwrap_or_default());
                return;
            }
        }
        let linger = libc::linger {
            l_onoff: c_int::from(clamp_u16(on)),
            l_linger: c_int::from(clamp_u16(wait)),
        };
        &move |fd| setsockopt(fd, level_int, name_int, &linger)
    } else if socket_level
        && (name == i64::from(libc::SO_RCVTIMEO) || name == i64::from(libc::SO_SNDTIMEO))
    {
        let read = name == i64::from(libc::SO_RCVTIMEO);
        let label = if read { "SO_RCVTIMEO" } else { "SO_SNDTIMEO" };
        let Some(table) = option_table(call, value, label) else {
            return;
        };
        let [sec, usec] = match option_pair(&table, [c"sec", c"usec"]) {
            Ok(Some(pair)) => pair,
            Ok(None) => return call.set_bool(false),
            Err(Stop) => return,
        };
        // `struct timeval`'s fields, as upstream assigns them.
        let seconds = sec.c_cast::<f64>();
        let timeout = seconds + tv_usec(usec).c_cast::<f64>() / 1000.0 / 1000.0;
        let kind = if read {
            TimeoutKind::READ
        } else {
            TimeoutKind::CONNECT | TimeoutKind::WRITE
        };
        socket.set_timeout(timeout, kind);
        return call.set_bool(true);
    } else if socket_level && bind_to_device(name) {
        let device = value.bytes().unwrap_or_default();
        &move |fd| setsockopt_bytes(fd, level_int, name_int, device)
    } else {
        let Ok(number) = long(value) else { return };
        let int = number.c_cast::<c_int>();
        &move |fd| setsockopt(fd, level_int, name_int, &int)
    };
    let fd = fd(socket);
    if set(fd).is_err() {
        warn_sys(&format!("setsockopt({fd}) failed"), errno());
        return call.set_bool(false);
    }
    call.set_bool(true);
}

/// `timeval.tv_usec = value`: `suseconds_t` is 64 bits on Linux.
#[cfg(target_os = "linux")]
fn tv_usec(value: i64) -> i64 {
    value
}

/// `timeval.tv_usec = value`: `suseconds_t` is 32 bits here.
#[cfg(not(target_os = "linux"))]
fn tv_usec(value: i64) -> i64 {
    i64::from(value.c_cast::<i32>())
}

#[cfg(target_os = "linux")]
fn bind_to_device(name: i64) -> bool {
    name == i64::from(libc::SO_BINDTODEVICE)
}

#[cfg(not(target_os = "linux"))]
fn bind_to_device(_name: i64) -> bool {
    false
}

/// The domain of an imported descriptor: `SO_DOMAIN` where it exists, else the
/// family of its name.
fn domain(fd: c_int) -> Option<c_int> {
    #[cfg(target_os = "linux")]
    {
        let mut domain: c_int = libc::AF_INET;
        if getsockopt(fd, libc::SOL_SOCKET, libc::SO_DOMAIN, &mut domain).is_ok() {
            return Some(domain);
        }
    }
    let mut address = SocketAddress::default();
    address
        .local_name(fd)
        .is_ok()
        .then(|| c_int::from(address.addr.family()))
}

/// `swoole_coroutine_socketpair(int $domain, int $type, int $protocol): array|false`.
fn socketpair(call: &Call) {
    let parsed = call
        .arity(3, 3)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, 0)?, call.long(3, 0)?)));
    let Ok((domain, kind, protocol)) = parsed else {
        return call.set_bool(false);
    };
    let (domain, kind, protocol) = (
        domain.c_cast::<c_int>(),
        kind.c_cast::<c_int>(),
        protocol.c_cast::<c_int>(),
    );
    let Some(pair) = swoole_rs_corebase::sys::socketpair(domain, kind, protocol) else {
        warn_sys("failed to create socket", errno());
        return call.set_bool(false);
    };
    swoole_rs_phpruntime::check_reactor();
    let kind = swoole_rs_corebase::reactor::socket_type(domain, kind).raw();
    let mut sockets = OwnedArray::default();
    for fd in pair {
        // The new descriptor, which the object takes over.
        match crate::socket::owner::from_fd(fd, kind) {
            Ok(Some(object)) => sockets.push(object),
            // The first socket, if made, goes with the array.
            Ok(None) => return call.set_bool(false),
            Err(bailout) => return bailout.defer(),
        }
    }
    call.set_owned(sockets.into_owned());
}

/// `static import($stream): Socket|false`.
fn import(call: &Call) {
    let Ok(stream_value) = call.arity(1, 1).and_then(|()| call.resource(1)) else {
        return;
    };
    // Casting first may discard bytes that belong to the PHP reader.
    if stream_value.stream_buffered() {
        swoole_rs_corebase::log::set_last_error(libc::EBUSY);
        net::warn(
            ErrorKind::Core,
            "cannot import a stream with unread buffered data",
        );
        return call.set_bool(false);
    }
    let fd = match stream_value.stream_socket() {
        Ok(StreamSocket::Descriptor(fd)) => fd,
        Ok(StreamSocket::InvalidResource) => return,
        Ok(StreamSocket::CastFailed) => return call.set_bool(false),
        Err(error) => return error.defer(),
    };
    let Some(domain) = domain(fd) else {
        warn_sys("getsockname() failed", errno());
        return call.set_bool(false);
    };
    let mut kind: c_int = libc::SOCK_STREAM;
    if getsockopt(fd, libc::SOL_SOCKET, libc::SO_TYPE, &mut kind).is_err() {
        warn_sys("getsockopt(SOL_SOCKET, SO_TYPE) failed", errno());
        return call.set_bool(false);
    }
    let kind = swoole_rs_corebase::reactor::socket_type(domain, kind).raw();
    let flags = match swoole_rs_corebase::sys::fcntl(fd, libc::F_GETFL, 0) {
        Ok(flags) => flags,
        Err(error) => {
            warn_sys("fcntl(F_GETFL) failed", error.raw_os_error().unwrap_or(0));
            return call.set_bool(false);
        }
    };
    // The stream's own descriptor, which the object takes over with the stream.
    let object =
        match crate::socket::owner::import_stream(fd, kind, flags & libc::O_NONBLOCK, stream_value)
        {
            Ok(Some(object)) => object,
            Ok(None) => return call.set_bool(false),
            Err(error) => return error.defer(),
        };
    bailout::defer(stream_value.unbuffer_stream());
    call.set_owned(object);
}

swoole_rs_zend::handlers! {
    zif_swoole_coroutine_socketpair => socketpair;
    zim_swoole_socket_coro_getOption => get_option;
    zim_swoole_socket_coro_setOption => set_option;
    zim_swoole_socket_coro_import => import;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_type_sizes() {
        for (kinds, width) in [
            (&b"cC"[..], 1),
            (b"sSnv", 2),
            (b"lLNV", 4),
            (b"qQJP", 8),
            (b"x\0a", 0),
        ] {
            for kind in kinds {
                assert_eq!(type_size(*kind), width, "type {}", char::from(*kind));
            }
        }
    }

    #[test]
    fn fastcgi_lengths() {
        assert_eq!(fastcgi_record_length(&[0; 7]), 0);
        assert_eq!(fastcgi_record_length(&[1, 6, 0, 1, 1, 2, 3, 0]), 269);
        for padding in [0, 1, 255] {
            assert_eq!(
                fastcgi_record_length(&[1, 6, 0, 1, 0xff, 0xff, padding, 0]),
                8 + 65535 + usize::from(padding)
            );
        }
    }

    #[test]
    fn protocol_matches_native_layout() {
        assert_eq!(size_of::<Protocol>(), 64, "C++ asserts sizeof(Protocol)");
        assert_eq!(std::mem::offset_of!(Protocol, get_package_length), 48);
        assert_eq!(std::mem::offset_of!(Protocol, package_max_length), 16);
    }

    #[test]
    fn text_stops_at_nul() {
        assert_eq!(text(b"ab\0cd").as_bytes(), b"ab");
        assert_eq!(text(b"abc").as_bytes(), b"abc");
    }
}
