//! CONNECT request formatting and the pinned proxy response state machine.
use crate::{OVERFLOW, c_text, tail};
use std::io::Write;

/// A CONNECT request's texts; each is read as `%.*s`, up to its first NUL.
pub struct HttpProxyRequest<'a> {
    pub target: &'a [u8],
    pub host: &'a [u8],
    pub version: &'a [u8],
    pub authorization: &'a [u8],
    pub port: i32,
    pub authenticated: bool,
}
/// Encode the complete byte strings, including embedded NULs.
#[must_use]
pub fn proxy_authorization(user: &[u8], password: &[u8]) -> Vec<u8> {
    let plain = [user, b":", password].concat();
    let mut encoded = vec![0; plain.len().div_ceil(3) * 4 + 1];
    let length = swoole_rs_base64::encode(&plain, &mut encoded);
    encoded.truncate(length);
    encoded
}

/// The CONNECT request, as upstream's `snprintf` formats it before cutting it to
/// the caller's buffer.
///
/// # Errors
/// `OVERFLOW` for a request beyond libc's `int`.
pub fn proxy_pack(request: &HttpProxyRequest<'_>) -> Result<Vec<u8>, i32> {
    let [target, host, version, authorization] = [
        request.target,
        request.host,
        request.version,
        request.authorization,
    ]
    .map(c_text);
    // libc's formatted-result type is int. Reject larger results before writing,
    // rather than reproducing signed narrowing.
    let digits = request.port.unsigned_abs().checked_ilog10().unwrap_or(0) as usize
        + 1
        + usize::from(request.port < 0);
    let fixed = b"CONNECT : HTTP/1.1\r\nHost: :\r\nUser-Agent: Swoole/\r\nProxy-Connection: Keep-Alive\r\n\r\n".len() + 2 * digits;
    let lengths = [
        target.len(),
        host.len(),
        version.len(),
        if request.authenticated {
            b"Proxy-Authorization: Basic ".len() + authorization.len() + 2
        } else {
            0
        },
    ];
    let Some(total) = lengths
        .into_iter()
        .try_fold(fixed, usize::checked_add)
        .filter(|&n| i32::try_from(n).is_ok())
    else {
        return Err(OVERFLOW);
    };
    let mut out = Vec::with_capacity(total);
    let written = (|| {
        out.write_all(b"CONNECT ")?;
        out.write_all(target)?;
        write!(out, ":{} HTTP/1.1\r\nHost: ", request.port)?;
        out.write_all(host)?;
        write!(out, ":{}\r\nUser-Agent: Swoole/", request.port)?;
        out.write_all(version)?;
        out.write_all(b"\r\nProxy-Connection: Keep-Alive\r\n")?;
        if request.authenticated {
            out.write_all(b"Proxy-Authorization: Basic ")?;
            out.write_all(authorization)?;
            out.write_all(b"\r\n")?;
        }
        out.write_all(b"\r\n")
    })();
    written.map_err(|_| OVERFLOW)?;
    Ok(out)
}
/// Parse a v6.3 CONNECT response. A complete head ends before any tunnel data.
///
/// # Errors
/// An invalid HTTP version or a status other than 200.
pub(crate) fn proxy_response_length(input: &[u8]) -> Result<Option<usize>, crate::MalformedHead> {
    let Some(rest) = input.get(8..) else {
        return Ok(None);
    };
    if !crate::case_prefix(input, b"HTTP/1.1") && !crate::case_prefix(input, b"HTTP/1.0") {
        return Err(crate::MalformedHead);
    }
    let Some(end) = swoole_rs_corebase::buffer::string::find_bytes(rest, b"\r\n") else {
        return Ok(None);
    };
    // C isspace also recognizes vertical tab.
    let space = |b: &u8| b.is_ascii_whitespace() || *b == 0x0b;
    let line = rest.get(..end).unwrap_or_default();
    let line = tail(
        line,
        line.iter().position(|b| !space(b)).unwrap_or(line.len()),
    );
    let Some(reason) = line.strip_prefix(b"200") else {
        return Err(crate::MalformedHead);
    };
    if reason.first().is_some_and(|b| !space(b)) {
        return Err(crate::MalformedHead);
    }
    Ok(crate::header_delimiter(input).map(|position| position + 4))
}

/// A proxy's response to CONNECT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handshake {
    /// Status 200 with more than four bytes after it.
    Accepted,
    /// Another status (native sets last-error).
    Rejected,
    /// Not HTTP/1.x, or incomplete.
    Incomplete,
}

/// Pinned handshake; minimum length and cursor skips are intentional.
#[must_use]
pub fn proxy_handshake(input: &[u8]) -> Handshake {
    if input.len() < b"HTTP/1.1 200 Connection established\r\n".len() {
        return Handshake::Incomplete;
    }
    if !crate::case_prefix(input, b"HTTP/1.1") && !crate::case_prefix(input, b"HTTP/1.0") {
        return Handshake::Incomplete;
    }
    // The original loop skips index 8 after recognizing HTTP/1.x.
    let Some(cursor) = tail(input, 9)
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c))
    else {
        return Handshake::Incomplete;
    };
    let cursor = cursor + 9;
    if !tail(input, cursor).starts_with(b"200") {
        return Handshake::Rejected;
    }
    if input.len() - cursor > 4 {
        Handshake::Accepted
    } else {
        Handshake::Incomplete
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_response() {
        let parse = proxy_response_length;
        assert_eq!(parse(b"HTTP/1."), Ok(None));
        assert_eq!(parse(b"not-http"), Err(crate::MalformedHead));
        assert_eq!(parse(b"HTTP/1.1 200 Connection established\r\n"), Ok(None));
        for response in [
            b"HTTP/1.1 407 Proxy Authentication Required\r\n".as_slice(),
            b"HTTP/1.1 2000 OK\r\n\r\n",
            b"HTTP/2 200 OK\r\n\r\n",
        ] {
            assert_eq!(parse(response), Err(crate::MalformedHead));
        }
        for response in [b"HTTP/1.0 200\r\n\r\n", b"HTTP/1.1 200\r\n\r\n"] {
            assert_eq!(parse(response), Ok(Some(response.len())));
        }
        let head = b"HTTP/1.1 200 OK\r\nProxy-Agent: test\r\n\r\n";
        assert_eq!(
            parse(&[head.as_slice(), b"TUNNEL DATA"].concat()),
            Ok(Some(head.len()))
        );
    }

    #[test]
    fn credentials_keep_long_and_binary_values() {
        for size in [0, 1, 253, 254, 255, 256, 1024] {
            let username = vec![b'u'; size];
            let mut expected = username.clone();
            expected.extend_from_slice(b":password\0suffix");
            let encoded = proxy_authorization(&username, b"password\0suffix");
            let mut actual = vec![0; expected.len() + 4];
            let written = swoole_rs_base64::decode(&encoded, &mut actual);
            assert_eq!(&actual[..written], expected);
        }
    }
    #[test]
    fn authorization_reuses_codec_and_keeps_output_bounds() {
        assert_eq!(
            proxy_authorization(b"user", b"password"),
            b"dXNlcjpwYXNzd29yZA=="
        );
        assert_eq!(proxy_authorization(b"", b""), b"Og==");
    }
    #[test]
    fn pack_prefix_and_query() {
        let request = HttpProxyRequest {
            target: b"t\0ignored",
            host: b"h",
            version: b"6.2.2",
            authorization: b"YWJj",
            port: i32::MIN,
            authenticated: true,
        };
        let expected=b"CONNECT t:-2147483648 HTTP/1.1\r\nHost: h:-2147483648\r\nUser-Agent: Swoole/6.2.2\r\nProxy-Connection: Keep-Alive\r\nProxy-Authorization: Basic YWJj\r\n\r\n";
        assert_eq!(proxy_pack(&request).unwrap(), expected);
        let plain = HttpProxyRequest {
            authenticated: false,
            port: 80,
            ..request
        };
        assert_eq!(
            proxy_pack(&plain).unwrap(),
            b"CONNECT t:80 HTTP/1.1\r\nHost: h:80\r\nUser-Agent: Swoole/6.2.2\r\nProxy-Connection: Keep-Alive\r\n\r\n"
        );
    }
    #[test]
    fn handshake_cursor_and_error_policy() {
        let check = proxy_handshake;
        assert_eq!(check(b""), Handshake::Incomplete);
        assert_eq!(
            check(b"HTTP/1.1 200 Connection established\r\n"),
            Handshake::Accepted
        );
        assert_eq!(
            check(b"http/1.0X200 Connection established\r\n"),
            Handshake::Accepted
        );
        assert_eq!(
            check(b"HTTP/1.1 407 Proxy authorization needed\r\n"),
            Handshake::Rejected
        );
        assert_eq!(check(b"HTTP/1.1 200"), Handshake::Incomplete);
        assert_eq!(
            check(b"NOT HTTP 200 Connection established\r\n"),
            Handshake::Incomplete
        );
        let mut input = b"HTTP/1.1 ".to_vec();
        input.resize(36, b' ');
        assert_eq!(check(&input), Handshake::Incomplete);
        input.extend_from_slice(b"200");
        assert_eq!(check(&input), Handshake::Incomplete);
        input.push(b'!');
        assert_eq!(check(&input), Handshake::Incomplete);
        input.push(b'!');
        assert_eq!(check(&input), Handshake::Accepted);
    }
}
