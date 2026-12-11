//! The HTTP/1 response header and trailer, and body compression, as
//! `swoole::http::Context::build_header`, `build_trailer` and `compress` did
//! them. Each send leases reusable storage until its IO completes.
use crate::host::{self, Property};
use crate::parse::enabled_codecs;
use crate::state::{Slot, State};
use std::borrow::Cow;
use std::cell::Cell;
use std::ffi::{CStr, c_int};
use swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING as LOG_WARNING;
use swoole_rs_deflate::{DEFLATE, Failure, GZIP, bound, compress as deflate};
use swoole_rs_http::llhttp::HEAD;
use swoole_rs_httpbindings::{
    CONNECTION, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, Compression, DATE, SERVER,
    TRANSFER_ENCODING, codec, codec_level, encoding, header_warning, response_header,
    trim_header_end,
};
use swoole_rs_inflate::brotli::{self, MAX_QUALITY, MIN_QUALITY};
use swoole_rs_inflate::zstd;
use swoole_rs_zend::{
    Array, ArrayMut, Class, Declared, HeldArray, Key, Value, ZStr, ZString, bailout,
};

/// `SW_LOG_WARNING`, `SW_ERROR_HTTP_CONFLICT_HEADER`.
const CONFLICT_HEADER: c_int = swoole_rs_error::ErrorCode::SW_ERROR_HTTP_CONFLICT_HEADER as c_int;
/// `sw_tg_buffer()`'s size, which bounds one trailer line.
const TRAILER_LINE: usize = swoole_rs_corebase::constants::SW_STACK_BUFFER_SIZE as usize;

/// `Swoole\Http\Response`'s `header`, `cookie` and `trailer` slots.
static PROPERTIES: [Declared; 3] = [const { Declared::new() }; 3];

php_local! {
    static OUT: Cell<Vec<u8>> = Cell::new(Vec::new());
}

/// Each send owns its bytes across yields and reentry; only an idle buffer is
/// cached, and the larger of the two goes back.
pub(crate) fn buffer<R>(f: impl FnOnce(&mut Vec<u8>) -> R) -> R {
    let mut out = OUT.take();
    out.clear();
    let result = f(&mut out);
    let idle = OUT.take();
    if out.capacity() <= TRAILER_LINE && out.capacity() > idle.capacity() {
        OUT.set(out);
    } else {
        OUT.set(idle);
    }
    result
}

/// MINIT (from the response class's): find the array properties' slots.
pub(crate) fn minit(class: &Class) {
    for (property, name) in PROPERTIES.iter().zip([c"header", c"cookie", c"trailer"]) {
        property.resolve(class, name);
    }
}

/// `swoole_http_init_and_read_property`: the response object's `header`,
/// `cookie` or `trailer` property slot, its array made on first use; none
/// without a response object.
#[inline]
fn response_owner(state: &mut State, which: Property) -> Option<(&Declared, &Value)> {
    let response = &mut state.response;
    let property = PROPERTIES.get(which as usize)?;
    let object = response
        .zobject
        .array_owner(&mut response.arrays, which as usize, property, 8)?;
    Some((property, object))
}

pub(crate) fn response_property(state: &mut State, which: Property) -> Option<()> {
    response_owner(state, which).map(|_| ())
}

pub(crate) fn edit_response_property<R>(
    state: &mut State,
    which: Property,
    edit: impl FnOnce(&mut ArrayMut) -> R,
) -> Option<R> {
    let (property, object) = response_owner(state, which)?;
    property.edit_array(object, edit)
}

/// `sw_zend_read_property_ex(swoole_http_response_ce, response.zobject, name)`, when it
/// is an array.
/// A header, cookie or trailer array of the response object, with a reference
/// of its own (`GC_TRY_ADDREF`). A value's `__toString` may reach the same
/// context, or replace the property, while the array is walked: the hold keeps
/// it live and borrows nothing from the context's state.
pub(crate) fn property(response: &Slot, which: usize) -> Option<HeldArray> {
    PROPERTIES.get(which)?.hold(response.get()?)
}

/// `zend::String(value)`: a string zval's own string, or `zval_get_string`'s new one.
enum Text<'a> {
    Borrowed(&'a ZStr),
    Owned(ZString),
}

impl std::ops::Deref for Text<'_> {
    type Target = ZStr;

    fn deref(&self) -> &ZStr {
        match self {
            Self::Borrowed(text) => text,
            Self::Owned(text) => text,
        }
    }
}

impl Text<'_> {
    /// A reference of its own (`zval_get_string`'s result keeps the one it has).
    fn into_owned(self) -> ZString {
        match self {
            Self::Borrowed(text) => text.to_owned(),
            Self::Owned(text) => text,
        }
    }
}

/// `zend::String(value)`, with `zval_get_string` run in `zend_try` because it may call
/// `__toString`.
fn to_string(value_: &Value) -> Result<Text<'_>, bailout::Bailout> {
    if let Some(text) = value_.str() {
        return Ok(Text::Borrowed(text));
    }
    bailout::outcome(Text::Owned(value_.string()))
}

/// Each element of an array (`ZEND_HASH_FOREACH_KEY_VAL`): `Ok(key)` for a string
/// key, `Err(index)` for an integer key. Stops at the first `Err`.
fn each<'a, E>(
    array: &'a Array,
    mut body: impl FnMut(Result<&'a [u8], i64>, &'a Value) -> Result<(), E>,
) -> Result<(), E> {
    let mut entries = array.entries();
    while let Some((key, data)) = entries.next_keyed() {
        let key = match key {
            Key::Name(name) => Ok(name),
            Key::Index(index) => Err(i64::from_ne_bytes(index.to_ne_bytes())),
        };
        body(key, data)?;
    }
    Ok(())
}

/// Cache the default HTTP/1 wire fields alongside the date used by HTTP/2.
struct DateHeaders {
    time: swoole_rs_corebase::sys::UnixSeconds,
    value: ZString,
    fields: Vec<u8>,
}

fn append_server(out: &mut Vec<u8>) {
    out.extend_from_slice(b"Server: ");
    out.extend_from_slice(swoole_rs_corebase::constants::SW_HTTP_SERVER_SOFTWARE.as_bytes());
    out.extend_from_slice(b"\r\n");
}

php_local! {
    static DATE_CACHE: Cell<Option<DateHeaders>> = Cell::new(None);
}

fn with_date<R>(f: impl FnOnce(&DateHeaders) -> R) -> R {
    let now = swoole_rs_corebase::time_now();
    let date = DATE_CACHE
        .take()
        .filter(|date| date.time == now)
        .unwrap_or_else(|| {
            let value = ZString::format_date(c"D, d M Y H:i:s T", now, false);
            let mut fields = Vec::with_capacity(64);
            append_server(&mut fields);
            fields.extend_from_slice(b"Date: ");
            fields.extend_from_slice(value.bytes());
            fields.extend_from_slice(b"\r\n");
            DateHeaders {
                time: now,
                value,
                fields,
            }
        });
    let result = f(&date);
    DATE_CACHE.set(Some(date));
    result
}

/// The value of the Date header, formatted at most once a second.
pub(crate) fn date<R>(f: impl FnOnce(&[u8]) -> R) -> R {
    with_date(|date| f(date.value.bytes()))
}

/// `php_swoole_http_response_rshutdown`: drop the cached date.
pub extern "C" fn response_rshutdown() {
    drop(DATE_CACHE.take());
}

/// `swoole_http_has_crlf`, warning as upstream does.
pub(crate) fn has_crlf(bytes: &[u8]) -> bool {
    if let Some(message) = header_warning(bytes) {
        host::notice(message);
        return true;
    }
    false
}

/// `http_response_add_custom_header`: the value without its trailing whitespace.
/// The caller's string is read, never written.
fn add_custom_header(
    out: &mut Vec<u8>,
    key: &[u8],
    value_: &Value,
    vary_covered: &mut bool,
) -> Result<(), bailout::Bailout> {
    if value_.is_null() {
        return Ok(());
    }
    append_header(out, key, to_string(value_)?.bytes(), vary_covered);
    Ok(())
}

fn append_header(out: &mut Vec<u8>, key: &[u8], value: &[u8], vary_covered: &mut bool) {
    let bytes = trim_header_end(value);
    if !has_crlf(bytes) {
        if !*vary_covered
            && key.eq_ignore_ascii_case(b"vary")
            && swoole_rs_httpbindings::varies_by_encoding(bytes)
        {
            *vary_covered = true;
        }
        out.extend_from_slice(key);
        out.extend_from_slice(b": ");
        out.extend_from_slice(bytes);
        out.extend_from_slice(b"\r\n");
    }
}

fn log_conflict(message: &str) {
    host::log(
        LOG_WARNING,
        CONFLICT_HEADER,
        c"Context::build_header",
        message,
    );
}

/// The header's key and the header flag it sets (0 for a custom header); an integer
/// key as Zend formats it.
fn header_key(key: Result<&[u8], i64>) -> (Cow<'_, [u8]>, i32) {
    let key = key.map_or_else(
        |index| Cow::Owned(index.to_string().into_bytes()),
        Cow::Borrowed,
    );
    let flag = response_header(&key);
    (key, flag)
}

/// `value` in decimal, written into the end of `buffer` (`swoole_itoa`);
/// twenty bytes hold any i64. Not `write!`: `core::fmt` costs four times as much
/// on every response header.
#[must_use]
pub fn decimal(buffer: &mut [u8; 20], value: i64) -> &[u8] {
    let mut rest = value.unsigned_abs();
    let mut start = buffer.len();
    for slot in buffer.iter_mut().rev() {
        *slot = b'0' + (rest % 10) as u8;
        start -= 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    if value < 0
        && let Some(sign) = start.checked_sub(1)
        && let Some(slot) = buffer.get_mut(sign)
    {
        *slot = b'-';
        start = sign;
    }
    buffer.get(start..).unwrap_or_default()
}

/// A cache must distinguish compressed and identity representations even when
/// the request omitted Accept-Encoding. HEAD and 304 describe a representation.
pub(crate) fn vary_on_encoding(state: &State, body_length: Option<usize>) -> bool {
    enabled_codecs() != 0
        && state.enable_compression
        && !state.send_chunked
        && !state.upgrade
        && (state.parser.method == HEAD
            || state.response.status == swoole_rs_http::status::NOT_MODIFIED
            || body_length.is_some_and(|len| len >= state.compression_min_length as usize))
}

/// The state is borrowed per step through `ctx`, never across a header
/// value's `__toString`, which may reach the same context.
fn build(
    mut ctx: crate::context::Ctx,
    body: Option<&[u8]>,
    mut length: usize,
    out: &mut Vec<u8>,
) -> Result<(), bailout::Bailout> {
    let compression = enabled_codecs() != 0;
    let state = ctx.state();
    let mut vary = vary_on_encoding(state, body.map(<[u8]>::len));
    let mut vary_covered = !vary;
    // http status line
    out.extend_from_slice(b"HTTP/1.1 ");
    if let Some(reason) = &state.response.reason {
        out.extend_from_slice(decimal(&mut [0; 20], state.response.status.into()));
        out.push(b' ');
        out.extend_from_slice(reason.bytes());
    } else {
        out.extend_from_slice(&swoole_rs_http::status_message(state.response.status));
    }
    out.extend_from_slice(b"\r\n");

    // http headers
    let mut flags = 0;
    if let Some(header) = property(&state.response.zobject, 0)
        && let Some(header) = header.array()
    {
        // Asked once, like upstream's `compression_types` test.
        let typed = compression && crate::context::compression_type(state, None);
        let mut content_type: Option<ZString> = None;
        let walked = each(header, |key, value_| {
            let (key, flag) = header_key(key);
            let mut captured = None;
            if flag > 0 {
                if compression {
                    if flag == CONTENT_TYPE && (ctx.state().accept_compression || vary) && typed {
                        captured =
                            Some(content_type.insert(to_string(value_)?.into_owned()).bytes());
                    }
                    if flag == CONTENT_ENCODING && value_.str().is_some() {
                        ctx.state().accept_compression = false;
                        vary = false;
                    }
                    // https://github.com/swoole/swoole-src/issues/4857
                    // https://github.com/swoole/swoole-src/issues/5026
                    if flag == CONTENT_LENGTH
                        && ctx.state().accept_compression
                        && (length > 0 || ctx.state().parser.method != HEAD)
                    {
                        log_conflict(
                            "The client has set 'Accept-Encoding', 'Content-Length' will be ignored",
                        );
                        return Ok(());
                    }
                }
                if flag == CONTENT_LENGTH && ctx.state().send_chunked {
                    log_conflict(
                        "You have set 'Transfer-Encoding', 'Content-Length' will be ignored",
                    );
                    return Ok(());
                }
                flags |= flag;
                if value_.bytes().is_some_and(<[u8]>::is_empty) {
                    return Ok(());
                }
            }
            if let Some(items) = value_.array() {
                each(items, |_, item| {
                    add_custom_header(out, &key, item, &mut vary_covered)
                })
            } else if let Some(bytes) = captured {
                if !value_.is_null() {
                    append_header(out, &key, bytes, &mut vary_covered);
                }
                Ok(())
            } else {
                add_custom_header(out, &key, value_, &mut vary_covered)
            }
        });
        let state = ctx.state();
        if walked.is_ok() && compression && (state.accept_compression || vary) && typed {
            let kind = content_type
                .as_ref()
                .map_or(&b"text/html"[..], |text| text.bytes());
            let compressible = crate::context::compression_type(state, Some(kind));
            state.accept_compression &= compressible;
            vary &= compressible;
        }
        walked?;
    }
    let state = ctx.state();

    // http cookies
    if let Some(cookie) = property(&state.response.zobject, 1)
        && let Some(cookie) = cookie.array()
    {
        each::<()>(cookie, |_, value_| {
            if let Some(line) = value_.bytes()
                && !has_crlf(line)
            {
                out.extend_from_slice(b"Set-Cookie: ");
                out.extend_from_slice(line);
                out.extend_from_slice(b"\r\n");
            }
            Ok(())
        })
        .unwrap_or_default();
    }

    if flags & (SERVER | DATE) == 0 {
        with_date(|date| out.extend_from_slice(&date.fields));
    } else if flags & SERVER == 0 {
        append_server(out);
    } else if flags & DATE == 0 {
        date(|date| {
            out.extend_from_slice(b"Date: ");
            out.extend_from_slice(date);
            out.extend_from_slice(b"\r\n");
        });
    }
    // websocket protocol (subsequent header info is unnecessary)
    if state.upgrade {
        out.extend_from_slice(b"\r\n");
        state.send_header = true;
        return Ok(());
    }
    if flags & CONNECTION == 0 {
        out.extend_from_slice(if state.keepalive {
            b"Connection: keep-alive\r\n"
        } else {
            b"Connection: close\r\n"
        });
    }
    if flags & CONTENT_TYPE == 0 {
        out.extend_from_slice(b"Content-Type: text/html\r\n");
    }
    if state.send_chunked {
        if flags & TRANSFER_ENCODING == 0 {
            out.extend_from_slice(b"Transfer-Encoding: chunked\r\n");
        }
    } else if length > 0 || state.parser.method != HEAD {
        if compression && compress(state, body.unwrap_or_default()) {
            length = compressed(state).len();
            let codecs = enabled_codecs();
            let label = encoding(state.compression_method, codecs);
            out.extend_from_slice(b"Content-Encoding: ");
            out.extend_from_slice(label.map_or(b"".as_slice(), CStr::to_bytes));
            out.extend_from_slice(b"\r\n");
        }
        if flags & CONTENT_LENGTH == 0 {
            out.extend_from_slice(b"Content-Length: ");
            let length = i64::try_from(length).unwrap_or(i64::MAX);
            out.extend_from_slice(decimal(&mut [0; 20], length));
            out.extend_from_slice(b"\r\n");
        }
    }
    if vary && !vary_covered {
        out.extend_from_slice(b"Vary: Accept-Encoding\r\n");
    }
    out.extend_from_slice(b"\r\n");
    state.send_header = true;
    Ok(())
}

/// `Context::build_header` of a `length`-byte body (compressing `body`, all
/// of it or nothing, when the response asks to), then `f(header)`. The buffer
/// stays owned until `f` returns, including when sending yields to another
/// request.
/// # Errors
/// A header value's `__toString` bailed out.
pub(crate) fn header<R>(
    ctx: crate::context::Ctx,
    body: Option<&[u8]>,
    length: usize,
    f: impl FnOnce(&mut Vec<u8>) -> R,
) -> Result<R, bailout::Bailout> {
    buffer(|out| {
        build(ctx, body, length, out)?;
        Ok(f(out))
    })
}

/// `Context::build_trailer`: `name: value` lines and the closing CRLF, then
/// `f(trailer)`, as [`header`].
/// # Errors
/// A trailer value's `__toString` bailed out.
pub(crate) fn trailer<R>(
    mut ctx: crate::context::Ctx,
    f: impl FnOnce(&[u8]) -> R,
) -> Result<R, bailout::Bailout> {
    buffer(|out| {
        if let Some(trailer) = property(&ctx.state().response.zobject, 2)
            && let Some(trailer) = trailer.array()
        {
            each(trailer, |key, value_| {
                let Ok(name) = key else { return Ok(()) };
                if value_.is_null() {
                    return Ok(());
                }
                let text = to_string(value_)?;
                let value_ = text.bytes();
                let mut line = Vec::with_capacity(name.len() + value_.len() + 4);
                // `%.*s` stops at a NUL, and sw_snprintf at its buffer.
                line.extend_from_slice(name.split(|&b| b == 0).next().unwrap_or_default());
                line.extend_from_slice(b": ");
                line.extend_from_slice(value_.split(|&b| b == 0).next().unwrap_or_default());
                line.extend_from_slice(b"\r\n");
                line.truncate(TRAILER_LINE - 1);
                out.extend_from_slice(&line);
                Ok(())
            })?;
        }
        out.extend_from_slice(b"\r\n");
        Ok(f(out))
    })
}

fn compress_warning(message: &str) {
    host::log(
        swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING,
        0,
        c"Context::compress",
        message,
    );
}

/// `Context::compress`.
fn compress(state: &mut State, input: &[u8]) -> bool {
    let method = match codec(
        state.compression_method,
        enabled_codecs(),
        state.accept_compression,
        input.len(),
        state.compression_min_length,
    ) {
        Ok(Some(method)) => method,
        Ok(None) => return false,
        Err(_) => {
            compress_warning("Unknown compression method");
            return false;
        }
    };
    let level = i32::from(state.compression_level);
    let compressed = match method {
        Compression::Brotli => {
            let quality = codec_level(method, level, MIN_QUALITY, MAX_QUALITY);
            // The Brotli quality is stored back, as upstream's clamp does; it fits int8_t.
            state.compression_level = i8::try_from(quality).unwrap_or(0);
            brotli::compress(input, quality)
                .ok_or_else(|| "BrotliEncoderCompress() failed".to_owned())
        }
        Compression::Zstd => {
            let (minimum, maximum) = zstd::levels();
            zstd::compress(input, codec_level(method, level, minimum, maximum))
        }
        Compression::Gzip | Compression::Deflate => zlib(state, input, method, level),
        Compression::None => return false,
    };
    match compressed {
        Ok(out) => {
            state.compressed = Some(Box::new(out));
            state.content_compressed = true;
            true
        }
        Err(message) => {
            compress_warning(&message);
            false
        }
    }
}

/// `Context::compress`'s gzip and deflate: one `deflate(Z_FINISH)` into a
/// buffer of `bound(length)`, at the clamped level stored back.
fn zlib(
    state: &mut State,
    input: &[u8],
    method: Compression,
    level: i32,
) -> Result<Vec<u8>, String> {
    let window_bits = if method == Compression::Gzip {
        GZIP
    } else {
        DEFLATE
    };
    let level = codec_level(method, level, 0, 0);
    // zlib's clamp lands in -1..=9, which fits int8_t.
    state.compression_level = i8::try_from(level).unwrap_or(-1);
    match deflate(input, bound(input.len()), window_bits, level) {
        Ok(out) => Ok(out),
        Err(Failure::Init(status)) => Err(format!("deflateInit2() failed, Error: [{status}]")),
        Err(Failure::Deflate(status)) => Err(format!("deflate() failed, Error: [{status}]")),
    }
}

/// The body the last `compress` made.
pub(crate) fn compressed(state: &State) -> &[u8] {
    state.compressed.as_deref().map_or(&[], Vec::as_slice)
}

/// `Context::compress` for the HTTP/2 server: the encoding's name and the
/// compressed body, or `None` when the body goes as it is.
pub(crate) fn compress_body<'a>(
    state: &'a mut State,
    data: &[u8],
) -> Option<(&'static CStr, &'a [u8])> {
    if !compress(state, data) {
        return None;
    }
    let codecs = enabled_codecs();
    let label = encoding(state.compression_method, codecs).unwrap_or_default();
    Some((label, compressed(state)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_matches_display() {
        for value in [0, 7, 200, 404, 1_048_576, -1, -503, i64::MAX, i64::MIN] {
            assert_eq!(decimal(&mut [0; 20], value), value.to_string().as_bytes());
        }
    }

    #[test]
    fn output_survives_reentry_and_returns_on_error() {
        let result: Result<(), ()> = buffer(|outer| {
            outer.extend_from_slice(b"pending response");
            buffer(|inner| inner.extend_from_slice(b"another coroutine"));
            assert_eq!(outer, b"pending response");
            Err(())
        });
        assert!(result.is_err());
        buffer(|out| assert!(out.is_empty() && out.capacity() >= b"pending response".len()));
        buffer(|out| out.resize(TRAILER_LINE + 1, 0));
        let idle = OUT.take();
        assert!(idle.capacity() <= TRAILER_LINE);
        OUT.set(idle);
    }
}
