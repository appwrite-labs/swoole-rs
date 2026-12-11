//! Request payload options and content-encoding policy; PHP effects remain native.
use crate::request::case_equal;
use core::ffi::CStr;

/// A negotiated HTTP content coding. Zero is a valid no-coding value because
/// the PHP HTTP context initializes its storage with zeroes.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compression {
    #[default]
    None = 0,
    Gzip = 1,
    Deflate = 2,
    Brotli = 3,
    Zstd = 4,
}

/// A `Request::create` option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestOption {
    ParseCookie,
    ParseBody,
    ParseFiles,
    EnableCompression,
    CompressionLevel,
    WebsocketCompression,
    UploadTmpDir,
    PackageMaxLength,
}

/// The option `key` names (case-insensitively), `None` for an unknown key or one the
/// build lacks. Native compiled capabilities: bit0 compression options, bit1 zlib
/// options.
#[must_use]
pub fn request_option(key: &[u8], capabilities: u32) -> Option<RequestOption> {
    const OPTIONS: [(&[u8], u32, RequestOption); 8] = [
        (b"parse_cookie", 0, RequestOption::ParseCookie),
        (b"parse_body", 0, RequestOption::ParseBody),
        (b"parse_files", 0, RequestOption::ParseFiles),
        (b"enable_compression", 1, RequestOption::EnableCompression),
        (b"compression_level", 1, RequestOption::CompressionLevel),
        (
            b"websocket_compression",
            2,
            RequestOption::WebsocketCompression,
        ),
        (b"package_max_length", 0, RequestOption::PackageMaxLength),
        (b"upload_tmp_dir", 0, RequestOption::UploadTmpDir),
    ];
    OPTIONS
        .iter()
        .find(|&&(name, required, _)| capabilities & required == required && case_equal(key, name))
        .map(|&(_, _, option)| option)
}

/// Strip HTTP optional whitespace (SP and HTAB).
fn ows(mut bytes: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = bytes {
        bytes = rest;
    }
    while let [rest @ .., b' ' | b'\t'] = bytes {
        bytes = rest;
    }
    bytes
}

/// Whether an emitted Vary field already covers Accept-Encoding.
#[must_use]
pub fn varies_by_encoding(value: &[u8]) -> bool {
    value
        .split(|&byte| byte == b',')
        .map(ows)
        .any(|token| token == b"*" || token.eq_ignore_ascii_case(b"accept-encoding"))
}

/// A qvalue in thousandths. An invalid weight excludes that coding.
fn quality(parameter: &[u8]) -> u16 {
    let [b'q' | b'Q', b'=', whole @ (b'0' | b'1'), rest @ ..] = ows(parameter) else {
        return 0;
    };
    let fraction = match rest {
        [] => &[][..],
        [b'.', digits @ ..] if digits.len() <= 3 => digits,
        _ => return 0,
    };
    let mut weight = u16::from(whole - b'0') * 1000;
    for (&digit, scale) in fraction.iter().zip([100, 10, 1]) {
        if !digit.is_ascii_digit() || (*whole == b'1' && digit != b'0') {
            return 0;
        }
        weight += u16::from(digit - b'0') * scale;
    }
    weight
}

/// Negotiate Accept-Encoding by weight, using server preference to break ties
/// between codecs. An explicit weight overrides the wildcard for that coding.
#[must_use]
pub fn compression(header: &[u8], capabilities: u32) -> Compression {
    use Compression::{Brotli, Deflate, Gzip, Zstd};
    if header.eq_ignore_ascii_case(b"identity") {
        return Compression::None;
    }
    let mut codings =
        [Brotli, Gzip, Deflate, Zstd].map(|method| (method, encoding(method, capabilities), None));
    let mut wildcard = 0;
    // Swoole v6.3.1 starts identity at zero. Only an explicit identity token
    // competes with a positive codec weight (tests/include/http_compression_negotiation.inc).
    let mut identity = 0;
    for item in header.split(|&b| b == b',') {
        let mut parts = item.splitn(2, |&b| b == b';');
        let token = ows(parts.next().unwrap_or_default());
        let weight = parts.next().map_or(1000, quality);
        if token == b"*" {
            wildcard = weight;
        } else if token.eq_ignore_ascii_case(b"identity") {
            identity = weight;
        } else if let Some((_, _, explicit)) = codings.iter_mut().find(|(_, name, _)| {
            name.is_some_and(|name| token.eq_ignore_ascii_case(name.to_bytes()))
        }) {
            *explicit = Some(weight);
        }
    }
    let mut best = Compression::None;
    let mut best_weight = identity;
    for (method, name, weight) in codings {
        let weight = weight.unwrap_or(wildcard);
        if name.is_some() && weight > best_weight {
            best = method;
            best_weight = weight;
        }
    }
    best
}

/// The encoding label, or `None` for no coding or an uncompiled method.
#[must_use]
pub fn encoding(method: Compression, capabilities: u32) -> Option<&'static CStr> {
    let (required, text) = match method {
        Compression::Gzip => (1, c"gzip"),
        Compression::Deflate => (1, c"deflate"),
        Compression::Brotli => (2, c"br"),
        Compression::Zstd => (4, c"zstd"),
        Compression::None => return None,
    };
    (capabilities & required != 0).then_some(text)
}

/// The body a completed urlencoded form is parsed from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormSource {
    /// The chunked body the parser buffered.
    Chunked,
    /// The request's own body span.
    Body,
}

/// Which body, if any, a completed request parses as a form. Flags are chunked buffer,
/// parse-body, form-urlencoded, receive-chunked and body pointer, respectively.
#[must_use]
pub const fn form_source(flags: u32) -> Option<FormSource> {
    if flags & 6 != 6 {
        None
    } else if flags & 1 != 0 {
        Some(FormSource::Chunked)
    } else if flags & 24 == 16 {
        Some(FormSource::Body)
    } else {
        None
    }
}

/// Leading CR/LF accepted only at the original first multipart-body fragment:
/// how many bytes of `body` to skip.
#[must_use]
pub fn body_prefix(body: &[u8], beginning: bool) -> usize {
    if beginning {
        body.iter()
            .take_while(|&&byte| matches!(byte, b'\r' | b'\n'))
            .count()
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::compression;

    #[test]
    fn compression_selects_the_highest_acceptable_weight() {
        use super::Compression::{Brotli, Deflate, Gzip, None, Zstd};
        let cases: &[(&[u8], u32, super::Compression)] = &[
            (b" GZIP ; Q=0.750 \t, deflate;q=0.8", 1, Deflate),
            (b"gzip;q=0, *", 1, Deflate),
            (b"gzip;q=1., br;q=1", 7, Brotli),
            (b"*", 4, Zstd),
            (b"*", 0, None),
            (b"gzip;q=0.5", 1, Gzip),
            (b"gzip;q=0.5, identity", 1, None),
            (b"gzip, identity", 1, None),
            (b"IDENTITY", 7, None),
            (b"identity;q=0, gzip", 1, Gzip),
            (b"gzip;q=1.001, deflate;q=0.0001, xbr", 7, None),
            (b"gzip, gzip;q=0", 7, None),
            (b"gzip;q=0.001", 1, Gzip),
        ];
        for &(header, caps, expected) in cases {
            assert_eq!(compression(header, caps), expected);
        }
    }
}
