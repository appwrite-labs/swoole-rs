//! RESP parsing preserves the pinned command parser's number conversion and
//! empty/null bulk behavior. Borrowed spans leave string ownership native.
#[derive(Clone, Copy, Debug)]
struct Number {
    value: i32,
    consumed: usize,
}

fn number(bytes: &[u8]) -> Option<Number> {
    let tail = bytes.get(1..)?;
    let negative = tail.first() == Some(&b'-');
    let digits = tail.strip_prefix(b"-").unwrap_or(tail);
    let mut value = 0_i32;
    let mut count = 0;
    for &digit in digits.iter().take_while(|b| b.is_ascii_digit()) {
        value = value
            .checked_mul(10)?
            .checked_add(i32::from(digit - b'0'))?;
        count += 1;
    }
    if count == 0 || !digits.get(count..)?.starts_with(b"\r\n") {
        return None;
    }
    Some(Number {
        value: if negative { -value } else { value },
        consumed: 3 + usize::from(negative) + count,
    })
}

/// What a RESP span holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RespKind {
    /// A string parameter.
    #[default]
    String,
    Integer,
    Null,
    /// The first string: the command.
    Command,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RespSpan {
    pub offset: usize,
    pub length: usize,
    pub integer: i32,
    pub kind: RespKind,
}

/// Capacity of the Redis command buffer, including its terminating NUL.
pub const REDIS_MAX_COMMAND_SIZE: usize = 64;

/// The PHP handler property name for a command, including all command bytes.
#[must_use]
pub fn resp_handler_key(command: &[u8]) -> Vec<u8> {
    let mut key = [b"_handler_".as_slice(), command].concat();
    key.make_ascii_lowercase();
    key
}

/// Where a RESP walk is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RespPhase {
    /// Before the array header.
    #[default]
    Start,
    /// Before an item.
    Item,
    /// After a bulk string's length, before its bytes.
    Bulk,
}

/// A RESP walk's state between events. The default starts a new walk.
#[derive(Clone, Copy, Debug, Default)]
pub struct RespCursor {
    pub position: usize,
    pub length: i32,
    pub phase: RespPhase,
}

impl RespCursor {
    #[inline]
    fn next(&mut self, bytes: &[u8], php: bool) -> Result<Option<RespSpan>, ()> {
        while let Some(rest) = bytes.get(self.position..)
            && let Some(&first) = rest.first()
        {
            let numeric = self.phase != RespPhase::Bulk
                && (matches!(first, b'$' | b':')
                    || self.phase == RespPhase::Start && first == b'*');
            if let Some(value) = numeric.then(|| number(rest)).flatten() {
                self.position += value.consumed;
                match first {
                    b'*' => self.phase = RespPhase::Item,
                    b':' => {
                        return Ok(Some(RespSpan {
                            integer: value.value,
                            kind: RespKind::Integer,
                            ..RespSpan::default()
                        }));
                    }
                    _ if value.value < 0 => {
                        if php && value.value < -1 {
                            return Err(());
                        }
                        return Ok(Some(RespSpan {
                            kind: RespKind::Null,
                            ..RespSpan::default()
                        }));
                    }
                    _ => {
                        self.length = value.value;
                        self.phase = RespPhase::Bulk;
                    }
                }
            } else {
                if numeric && php {
                    return Err(());
                }
                let length = usize::try_from(self.length).map_err(|_| ())?;
                let end = self.position.checked_add(length).ok_or(())?;
                if bytes.len().saturating_sub(self.position) < length + 2 {
                    return if php { Err(()) } else { Ok(None) };
                }
                let span = RespSpan {
                    offset: self.position,
                    length,
                    ..RespSpan::default()
                };
                self.position = end.checked_add(2).ok_or(())?;
                self.phase = RespPhase::Item;
                return Ok(Some(span));
            }
        }
        Ok(None)
    }
}

/// Emit the completed spans of the vector parser, which skips nulls and stops
/// at an incomplete payload. The v6.3 decimal decoder leaves errno unchanged.
pub fn resp_spans(
    bytes: &[u8],
    mut emit: impl FnMut(RespSpan),
    _range: &mut bool,
) -> Option<usize> {
    let mut cursor = RespCursor::default();
    let mut count = 0;
    while let Some(span) = cursor.next(bytes, false).ok()? {
        // The native vector parser omits nulls; PHP keeps them as parameters.
        if span.kind != RespKind::Null {
            emit(span);
            count += 1;
        }
    }
    Some(count)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RespPhpState {
    pub cursor: RespCursor,
    pub command_seen: bool,
}

/// A RESP command that doesn't parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

/// One PHP request event, or `None` at the end. The first string is the
/// [`RespKind::Command`]; integers and nulls preceding it remain parameters. The v6.3 decimal decoder leaves errno unchanged.
/// Invalid input leaves `state` unchanged.
///
/// # Errors
/// [`Malformed`] when the command doesn't parse.
pub fn resp_php_next(
    bytes: &[u8],
    state: &mut RespPhpState,
    _range: &mut bool,
) -> Result<Option<RespSpan>, Malformed> {
    let mut current = *state;
    let event = current.cursor.next(bytes, true).map_err(|()| Malformed)?;
    let event = event.map(|mut event| {
        if event.kind == RespKind::String && !current.command_seen {
            event.kind = RespKind::Command;
            current.command_seen = true;
        }
        event
    });
    *state = current;
    Ok(event)
}

/// One RESP array's byte length, including the trailing CRLF of each bulk.
/// A partial frame needs more input. Invalid or oversized frames close the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RespFrame {
    Incomplete,
    Invalid,
    Complete(usize),
}

#[must_use]
pub fn resp_frame(bytes: &[u8], maximum: usize) -> RespFrame {
    let incomplete = if bytes.len() >= maximum {
        RespFrame::Invalid
    } else {
        RespFrame::Incomplete
    };
    let mut position = 0;
    let mut remaining = None;
    while let Some(rest) = bytes.get(position..)
        && let Some(&kind) = rest.first()
    {
        if !rest.contains(&b'\n') {
            return incomplete;
        }
        let Some(field) = number(rest) else {
            return RespFrame::Invalid;
        };
        position += field.consumed;
        if position > maximum {
            return RespFrame::Invalid;
        }
        if let Some(count) = remaining {
            match (kind, field.value) {
                (b':', _) | (b'$', -1) => {}
                (b'$', length) if length >= 0 => {
                    let Some(end) = position.checked_add(length.unsigned_abs() as usize + 2) else {
                        return RespFrame::Invalid;
                    };
                    if end > maximum {
                        return RespFrame::Invalid;
                    }
                    let Some(body) = bytes.get(position..end) else {
                        return RespFrame::Incomplete;
                    };
                    if !body.ends_with(b"\r\n") {
                        return RespFrame::Invalid;
                    }
                    position = end;
                }
                _ => return RespFrame::Invalid,
            }
            remaining = Some(count - 1);
        } else if kind == b'*' && field.value >= 0 {
            remaining = Some(field.value);
        } else {
            return RespFrame::Invalid;
        }
        if remaining == Some(0) {
            return RespFrame::Complete(position);
        }
    }
    incomplete
}

/// Size to extend a RESP receive buffer to before a read (upstream 0c954199e):
/// 0 unless it is full and below the maximum; the maximum once it is half way;
/// otherwise double, then `swoole_size_align` (which always adds up to a whole
/// page, even to an aligned value) and cap.
#[must_use]
pub fn resp_extend_size(length: usize, size: usize, maximum: usize, page: usize) -> usize {
    if length != size || size >= maximum {
        0
    } else if size >= maximum / 2 {
        maximum
    } else {
        let doubled = size.saturating_mul(2);
        let aligned = if page == 0 {
            doubled
        } else {
            doubled.saturating_add(page - doubled % page)
        };
        aligned.min(maximum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extend_size_follows_upstream_growth() {
        assert_eq!(resp_extend_size(10, 64, 1 << 20, 4096), 0);
        assert_eq!(resp_extend_size(1 << 20, 1 << 20, 1 << 20, 4096), 0);
        assert_eq!(resp_extend_size(4096, 4096, 1 << 20, 4096), 12288);
        // Upstream's growth sequence from 8192 with an 8 MiB maximum.
        let mut size = 8192;
        let mut sizes = vec![size];
        while size < 8 << 20 {
            size = resp_extend_size(size, size, 8 << 20, 4096);
            sizes.push(size);
        }
        assert_eq!(
            sizes,
            [
                8192, 20480, 45056, 94208, 192_512, 389_120, 782_336, 1_568_768, 3_141_632,
                6_287_360, 8_388_608
            ]
        );
        assert_eq!(resp_extend_size(5000, 5000, 1 << 20, 4096), 12288);
        assert_eq!(resp_extend_size(600_000, 600_000, 1 << 20, 4096), 1 << 20);
        assert_eq!(resp_extend_size(300_000, 300_000, 500_000, 4096), 500_000);
    }
    #[test]
    fn handler_keys_preserve_command_bytes() {
        assert_eq!(resp_handler_key(b"EcHo\0A"), b"_handler_echo\0a");
        assert_ne!(resp_handler_key(&[b'A'; 63]), resp_handler_key(&[b'A'; 62]));
    }
    #[test]
    fn php_cursor_preserves_typed_order_and_transactional_errors() {
        let wire = b"*2\r\n$-1\r\n:-17\r\n$4\r\nECHO\r\n$0\r\n\r\n";
        let mut state = RespPhpState::default();
        let mut kinds = Vec::new();
        let mut ranges = Vec::new();
        loop {
            let mut range = false;
            let Ok(Some(event)) = resp_php_next(wire, &mut state, &mut range) else {
                break;
            };
            kinds.push(event.kind);
            ranges.push(range);
            if event.kind == RespKind::Integer {
                assert_eq!(event.integer, -17);
            }
            if event.kind == RespKind::Command {
                assert_eq!(&wire[event.offset..event.offset + event.length], b"ECHO");
            }
        }
        assert_eq!(
            kinds,
            [
                RespKind::Null,
                RespKind::Integer,
                RespKind::Command,
                RespKind::String
            ]
        );
        assert_eq!(ranges, [false; 4]);
        let malformed = b"$9223372036854775808x\r\n";
        state = RespPhpState::default();
        let mut range = false;
        assert!(resp_php_next(malformed, &mut state, &mut range).is_err());
        assert!(!range);
        assert_eq!(state.cursor.position, 0);
        assert_eq!(state.cursor.phase, RespPhase::Start);
        assert!(!state.command_seen);
    }
    fn scan(bytes: &[u8], emit: impl FnMut(RespSpan)) -> Option<usize> {
        resp_spans(bytes, emit, &mut false)
    }
    #[test]
    fn number_grammar_requires_decimal_digits_within_i32_max() {
        for (wire, expected) in [
            ("*0\r\n", 0),
            ("*-12\r\n", -12),
            ("*2147483647\r\n", i32::MAX),
        ] {
            assert_eq!(number(wire.as_bytes()).unwrap().value, expected);
        }
        for wire in ["*\r\n", "* +12\r\n", "*4294967295\r\n", "*-2147483648\r\n"] {
            assert!(number(wire.as_bytes()).is_none());
        }
    }
    #[test]
    fn null_empty_binary_and_integer_commands() {
        let mut spans = Vec::new();
        let wire = b"*4\r\n$3\r\nGET\r\n$-1\r\n$0\r\n\r\n:-1\r\n";
        assert_eq!(scan(wire, |span| spans.push(span)), Some(3));
        assert_eq!(
            &wire[spans[0].offset..spans[0].offset + spans[0].length],
            b"GET"
        );
        assert_eq!(spans[1].length, 0);
        assert_eq!(spans[2].integer, -1);
        assert_eq!(scan(b"$99\r\nx\r\n", |_| {}), Some(0));
    }
    #[test]
    fn frame_boundaries_and_partial_receive() {
        let command = b"*3\r\n$3\r\nGET\r\n$-1\r\n:7\r\n";
        for split in 0..command.len() {
            assert_eq!(
                resp_frame(&command[..split], command.len()),
                RespFrame::Incomplete
            );
        }
        assert_eq!(
            resp_frame(&command.repeat(2), command.len()),
            RespFrame::Complete(command.len())
        );
        assert_eq!(resp_frame(command, command.len() - 1), RespFrame::Invalid);
        assert_eq!(
            resp_frame(b"*1\r\n$3\r\nGET\r\n", 64),
            RespFrame::Complete(13)
        );
        assert_eq!(
            resp_frame(b"*1\r\n$10\r\nabc\r\n", 64),
            RespFrame::Incomplete
        );
        assert_eq!(resp_frame(b"abcd", 4), RespFrame::Invalid);
        assert_eq!(resp_frame(b"*0\r\n", 4), RespFrame::Complete(4));
    }

    #[test]
    fn malformed_argument_or_bulk_terminator_closes() {
        for wire in [
            "*2\r\n\n\r\n",
            "*3\r\n\n\r\n",
            "*1\r\n$-2\r\n",
            "*1\r\n$1\r\nx!!",
        ] {
            assert_eq!(resp_frame(wire.as_bytes(), 64), RespFrame::Invalid);
        }
    }
}
