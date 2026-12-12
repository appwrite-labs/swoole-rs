//! `Context::end`, `write`, `send_trailer` and `send_file`: the HTTP/1
//! response over the server's or the coroutine socket's send
//! (`context::send`). Chunked writes reuse their context's buffer; whole
//! responses lease the header buffer across IO. The HTTP/2 server's
//! own `end`, `write` and `send_file` stay the http2 module's.
//!
//! Host calls never run while Rust holds a reference into the context: a send
//! may yield to coroutines that reach the same context through its objects, so
//! each step re-borrows it.
use crate::{
    context::{self, Ctx},
    header,
    host::{self, CO_SOCKET, HTTP2, NO_PAYLOAD},
    response::RESPONSE,
    state::State,
};
use std::io::Write;
use swoole_rs_zend::{
    Owned, ZStr, Zvals,
    bailout::{self, Bailout},
};

/// `SW_HTTP_MAX_APPEND_DATA`: a larger body is sent on its own, uncopied.
const MAX_APPEND_DATA: usize = swoole_rs_corebase::constants::SW_HTTP_MAX_APPEND_DATA as usize;

/// An HTTP/2 server operation and its arguments.
#[derive(Clone, Copy)]
pub(crate) enum Http2<'a> {
    End(&'a [u8]),
    Write(&'a [u8]),
    SendFile(&'a [u8], i64, usize),
    Ping,
}

pub(crate) use context::{close, send};

/// The HTTP/2 server's `op`.
pub(crate) fn http2(ctx: Ctx, op: Http2<'_>) -> Result<bool, Bailout> {
    let done = match op {
        Http2::End(body) => crate::http2::respond(ctx, body),
        Http2::Write(body) => crate::http2::write(ctx, body),
        Http2::SendFile(file, offset, length) => crate::http2::send_file(ctx, file, offset, length),
        Http2::Ping => crate::http2::ping(ctx),
    };
    if bailout::pending() {
        return Err(Bailout);
    }
    Ok(done)
}

/// The file's `Content-Type` header, unless the response has one.
fn file_type(mut ctx: Ctx, file: &ZStr) {
    let response = ctx.state().response.zobject.get();
    let Some(props) = response.and_then(|response| response.props(Some(&RESPONSE))) else {
        return;
    };
    props.edit_array(c"header", |header| {
        let key = b"Content-Type";
        if header
            .array()
            .is_some_and(|header| header.find(key).is_some())
        {
            return;
        }
        let mime = swoole_rs_phpswoole::mime_type(file.bytes());
        header.insert_bytes(key, Some(&mime));
    });
}

/// Send a header without borrowing context state across the IO.
fn send_header(ctx: Ctx, length: usize) -> Result<bool, Bailout> {
    header::header(ctx, None, length, |head| send(ctx, head))
}

/// The bytes of an optional string argument.
fn of(data: Option<&ZStr>) -> &[u8] {
    data.map_or(&[], ZStr::bytes)
}

/// `Context::write`: a chunk of a chunked body, the header first.
pub(crate) fn write(mut ctx: Ctx, data: Option<&ZStr>) -> Result<bool, Bailout> {
    if ctx.flags() & HTTP2 != 0 {
        return http2(ctx, Http2::Write(of(data)));
    }
    if !ctx.state().send_header {
        ctx.state().send_chunked = true;
        if !send_header(ctx, 0)? {
            let state = ctx.state();
            state.send_chunked = false;
            state.send_header = false;
            return Ok(false);
        }
    }
    let data = of(data);
    if data.is_empty() {
        host::report(NO_PAYLOAD, false, "the data sent must not be empty");
        return Ok(false);
    }
    // `"%x\r\n" data "\r\n"` (swoole_dec2hex: lowercase).
    let mut out = ctx.state().write_buffer.take().unwrap_or_default();
    out.clear();
    out.reserve(data.len() + 2 * size_of::<usize>() + 4);
    write!(out, "{:x}\r\n", data.len()).unwrap_or_default();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\r\n");
    let sent = send(ctx, &out);
    ctx.state().write_buffer = Some(out);
    Ok(sent)
}

/// `Context::send_trailer`, after the last chunk: false if it could not be
/// sent (the context is then ended and closed).
fn send_trailer(mut ctx: Ctx) -> Result<bool, Bailout> {
    if header::trailer(ctx, |trailer| send(ctx, trailer))? {
        return Ok(true);
    }
    ctx.state().end = true;
    close(ctx);
    Ok(false)
}

/// `Context::end`: the rest of the response, then close unless kept alive.
pub(crate) fn end(mut ctx: Ctx, data: Option<&ZStr>) -> Result<bool, Bailout> {
    let flags = ctx.flags();
    if flags & HTTP2 != 0 {
        if flags & CO_SOCKET == 0
            && !swoole_rs_phpcoroutines::in_coroutine()
            && let Some(body) = data.filter(|body| !body.bytes().is_empty())
        {
            let body = Owned::string(body.to_owned());
            return crate::http2::schedule(ctx, c"sendhttp2response", Zvals::one(&body));
        }
        return http2(ctx, Http2::End(of(data)));
    }
    if ctx.state().send_chunked {
        if !of(data).is_empty() && !write(ctx, data)? {
            return Ok(false);
        }
        if ctx.state().send_trailer {
            if !send(ctx, b"0\r\n") {
                return Ok(false);
            }
            send_trailer(ctx)?;
            ctx.state().send_trailer = false;
            if ctx.state().end {
                return Ok(false);
            }
        } else if !send(ctx, b"0\r\n\r\n") {
            return Ok(false);
        }
        ctx.state().send_chunked = false;
    } else if !body(ctx, data)? {
        return Ok(false);
    }
    if ctx.state().upgrade && flags & CO_SOCKET == 0 {
        crate::websocket::handshaked(ctx);
    }
    if !ctx.state().keepalive {
        close(ctx);
    }
    ctx.state().end = true;
    Ok(true)
}

/// The header and a whole body: one send, or two for a large body.
fn body(mut ctx: Ctx, data: Option<&ZStr>) -> Result<bool, Bailout> {
    if ctx.state().upgrade {
        crate::websocket::accept(ctx);
    }
    let raw = of(data);
    let (large, sent) = header::header(ctx, data.map(ZStr::bytes), raw.len(), |out| {
        let body = sent_body(ctx.state(), raw);
        let large = body.len() > MAX_APPEND_DATA;
        if !large {
            out.extend_from_slice(body);
        }
        // Header conversion can yield into PHP. Only expose the connection
        // once all header values have been encoded.
        if ctx.state().upgrade && ctx.flags() & CO_SOCKET == 0 {
            crate::websocket::switching(ctx);
        }
        (large, send(ctx, out))
    })?;
    if !large {
        if sent {
            return Ok(true);
        }
        ctx.state().end = true;
        close(ctx);
        return Ok(false);
    }
    if !sent {
        ctx.state().send_header = false;
        return Ok(false);
    }
    // The compressed body leaves the state: the send may yield to a coroutine
    // that reaches the same context.
    let state = ctx.state();
    let compressed = (!raw.is_empty() && state.content_compressed)
        .then(|| state.compressed.take().unwrap_or_default());
    let body = compressed.as_deref().map_or(raw, Vec::as_slice);
    if send(ctx, body) {
        return Ok(true);
    }
    ctx.state().end = true;
    close(ctx);
    Ok(false)
}

/// The body as sent: the compressed bytes when the header compressed it.
fn sent_body<'a>(state: &'a State, raw: &'a [u8]) -> &'a [u8] {
    if raw.is_empty() || !state.content_compressed {
        return raw;
    }
    header::compressed(state)
}

/// `Context::send_file`: the header, then `length` bytes of `file` from
/// `offset`.
pub(crate) fn send_file(
    mut ctx: Ctx,
    file: &ZStr,
    offset: i64,
    length: usize,
    delete_file: &mut bool,
) -> Result<bool, Bailout> {
    if ctx.flags() & HTTP2 != 0 {
        if ctx.flags() & CO_SOCKET == 0 && !swoole_rs_phpcoroutines::in_coroutine() {
            let file = Owned::string(file.to_owned());
            return Zvals::with(
                [
                    &file,
                    &Owned::long(offset),
                    &Owned::long(i64::try_from(length).unwrap_or(i64::MAX)),
                ],
                |args| crate::http2::schedule(ctx, c"sendhttp2file", args),
            );
        }
        return http2(ctx, Http2::SendFile(file.bytes(), offset, length));
    }
    file_type(ctx, file);
    if !ctx.state().send_header {
        ctx.state().accept_compression = false;
        if !send_header(ctx, length)? {
            ctx.state().send_header = false;
            return Ok(false);
        }
    }
    if length > 0 && !context::sendfile(ctx, file, offset, length, delete_file) {
        close(ctx);
        return Ok(false);
    }
    ctx.state().end = true;
    if !ctx.state().keepalive {
        close(ctx);
    }
    Ok(true)
}
