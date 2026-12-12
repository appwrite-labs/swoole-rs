//! HPACK (RFC 7541) for the HTTP/2 server and client, coded as the nghttp2
//! `nghttp2_hd` subset upstream bundles: the same indexing choices, table-size
//! updates, limits and errors, so either peer sees the bytes it saw before.

use std::cell::Cell;
use swoole_rs_corebase::buffer::BoundedBytes;

/// Bytes an entry costs beyond its name and value (RFC 7541 4.1).
const ENTRY_OVERHEAD: usize = 32;
/// `SETTINGS_HEADER_TABLE_SIZE`'s default.
const DEFAULT_TABLE_SIZE: usize = 4096;
/// nghttp2's `NGHTTP2_HD_MAX_NV`: the longest encoded name or value.
const MAX_STRING: usize = 65536;
/// Largest decoded name or value the pinned wire limit permits. The shortest
/// RFC 7541 Huffman code is five bits.
pub const MAX_DECODED_STRING: usize = MAX_STRING * 8 / 5;

/// `NGHTTP2_ERR_HEADER_COMP`, the one error decoding reports. Once a decoder
/// fails, every later call fails too: its table is out of step with the peer's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error;

impl Error {
    /// nghttp2's code for it.
    pub const CODE: i32 = -523;
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Header compression/decompression error")
    }
}

/// RFC 7541 Appendix A.
static STATIC: [(&[u8], &[u8]); 61] = [
    (b":authority", b""),
    (b":method", b"GET"),
    (b":method", b"POST"),
    (b":path", b"/"),
    (b":path", b"/index.html"),
    (b":scheme", b"http"),
    (b":scheme", b"https"),
    (b":status", b"200"),
    (b":status", b"204"),
    (b":status", b"206"),
    (b":status", b"304"),
    (b":status", b"400"),
    (b":status", b"404"),
    (b":status", b"500"),
    (b"accept-charset", b""),
    (b"accept-encoding", b"gzip, deflate"),
    (b"accept-language", b""),
    (b"accept-ranges", b""),
    (b"accept", b""),
    (b"access-control-allow-origin", b""),
    (b"age", b""),
    (b"allow", b""),
    (b"authorization", b""),
    (b"cache-control", b""),
    (b"content-disposition", b""),
    (b"content-encoding", b""),
    (b"content-language", b""),
    (b"content-length", b""),
    (b"content-location", b""),
    (b"content-range", b""),
    (b"content-type", b""),
    (b"cookie", b""),
    (b"date", b""),
    (b"etag", b""),
    (b"expect", b""),
    (b"expires", b""),
    (b"from", b""),
    (b"host", b""),
    (b"if-match", b""),
    (b"if-modified-since", b""),
    (b"if-none-match", b""),
    (b"if-range", b""),
    (b"if-unmodified-since", b""),
    (b"last-modified", b""),
    (b"link", b""),
    (b"location", b""),
    (b"max-forwards", b""),
    (b"proxy-authenticate", b""),
    (b"proxy-authorization", b""),
    (b"range", b""),
    (b"referer", b""),
    (b"refresh", b""),
    (b"retry-after", b""),
    (b"server", b""),
    (b"set-cookie", b""),
    (b"strict-transport-security", b""),
    (b"transfer-encoding", b""),
    (b"user-agent", b""),
    (b"vary", b""),
    (b"via", b""),
    (b"www-authenticate", b""),
];

/// The Huffman code's bit length per symbol, 256 being EOS (RFC 7541
/// Appendix B). The code is canonical, so the lengths alone define it.
const HUFFMAN_LENGTHS: [u8; 257] = [
    13, 23, 28, 28, 28, 28, 28, 28, 28, 24, 30, 28, 28, 30, 28, 28, 28, 28, 28, 28, 28, 28, 30, 28,
    28, 28, 28, 28, 28, 28, 28, 28, 6, 10, 10, 12, 13, 6, 8, 11, 10, 10, 8, 11, 8, 6, 6, 6, 5, 5,
    5, 6, 6, 6, 6, 6, 6, 6, 7, 8, 15, 6, 12, 10, 13, 6, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
    7, 7, 7, 7, 7, 7, 7, 7, 8, 7, 8, 13, 19, 13, 14, 6, 15, 5, 6, 5, 6, 5, 6, 6, 6, 5, 7, 7, 6, 6,
    6, 5, 6, 7, 6, 5, 5, 6, 7, 7, 7, 7, 7, 15, 11, 14, 13, 28, 20, 22, 20, 20, 22, 22, 22, 23, 22,
    23, 23, 23, 23, 23, 24, 23, 24, 24, 22, 23, 24, 23, 23, 23, 23, 21, 22, 23, 22, 23, 23, 24, 22,
    21, 20, 22, 22, 23, 23, 21, 23, 22, 22, 24, 21, 22, 23, 23, 21, 21, 22, 21, 23, 22, 23, 23, 20,
    22, 22, 22, 23, 22, 22, 23, 26, 26, 20, 19, 22, 23, 22, 25, 26, 26, 26, 27, 27, 26, 24, 25, 19,
    21, 26, 27, 27, 26, 27, 24, 21, 21, 26, 26, 28, 27, 27, 27, 20, 24, 20, 21, 22, 21, 21, 23, 22,
    22, 25, 25, 24, 24, 26, 23, 26, 27, 26, 26, 27, 27, 27, 27, 27, 28, 27, 27, 27, 27, 27, 26, 30,
];
const MAX_CODE_LENGTH: usize = 30;

/// The canonical code: each symbol's code, and per length the first code,
/// how many codes have it and where they start in `symbols` (sorted by length,
/// then symbol).
struct Huffman {
    codes: [u32; 257],
    first: [u32; MAX_CODE_LENGTH + 1],
    count: [u32; MAX_CODE_LENGTH + 1],
    start: [u16; MAX_CODE_LENGTH + 1],
    symbols: [u16; 257],
}

#[expect(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "const evaluation: lengths are 5..=30 and symbols < 257, checked at compile time"
)]
const HUFFMAN: Huffman = {
    let mut table = Huffman {
        codes: [0; 257],
        first: [0; MAX_CODE_LENGTH + 1],
        count: [0; MAX_CODE_LENGTH + 1],
        start: [0; MAX_CODE_LENGTH + 1],
        symbols: [0; 257],
    };
    let (mut code, mut next) = (0_u32, 0_usize);
    let mut length = 1;
    while length <= MAX_CODE_LENGTH {
        code <<= 1;
        table.first[length] = code;
        table.start[length] = next as u16;
        let mut symbol = 0;
        while symbol < 257 {
            if HUFFMAN_LENGTHS[symbol] as usize == length {
                table.codes[symbol] = code;
                table.symbols[next] = symbol as u16;
                code += 1;
                next += 1;
                table.count[length] += 1;
            }
            symbol += 1;
        }
        length += 1;
    }
    table
};

fn huffman_length(text: &[u8]) -> usize {
    let bits: usize = text
        .iter()
        .map(|&byte| usize::from(HUFFMAN_LENGTHS.get(usize::from(byte)).copied().unwrap_or(0)))
        .sum();
    bits.div_ceil(8)
}

#[cfg_attr(
    protocol_buffer_lint,
    expect(
        clippy::disallowed_methods,
        reason = "the encoded byte count is huffman_length(text), checked to be shorter than the literal"
    )
)]
fn huffman_encode(text: &[u8], out: &mut Vec<u8>) {
    let (mut bits, mut pending) = (0_u64, 0_u32);
    for &byte in text {
        let symbol = usize::from(byte);
        let length = u32::from(HUFFMAN_LENGTHS.get(symbol).copied().unwrap_or(0));
        bits = (bits << length) | u64::from(HUFFMAN.codes.get(symbol).copied().unwrap_or(0));
        pending += length;
        while pending >= 8 {
            pending -= 8;
            // The low eight bits of the shifted code.
            out.push((bits >> pending).to_le_bytes()[0]);
        }
    }
    if pending > 0 {
        // EOS's prefix: ones.
        out.push((bits << (8 - pending)).to_le_bytes()[0] | (0xff >> pending));
    }
}

/// Canonical decoding one bit at a time, resumable across fragments: the bits
/// of the symbol read so far.
#[derive(Clone, Copy, Default)]
struct Bits {
    code: u32,
    length: usize,
}

impl Bits {
    /// EOS fails as soon as its bytes arrive, as nghttp2's failure state does.
    fn decode(&mut self, input: &[u8], out: &mut BoundedBytes) -> Result<(), Error> {
        for &byte in input {
            for shift in (0..8).rev() {
                self.code = (self.code << 1) | u32::from((byte >> shift) & 1);
                self.length += 1;
                let first = HUFFMAN.first.get(self.length).copied().ok_or(Error)?;
                let count = HUFFMAN.count.get(self.length).copied().ok_or(Error)?;
                let offset = self.code.wrapping_sub(first);
                if offset < count {
                    let at = usize::from(HUFFMAN.start.get(self.length).copied().ok_or(Error)?);
                    let symbol = HUFFMAN
                        .symbols
                        .get(at + offset as usize)
                        .copied()
                        .ok_or(Error)?;
                    // EOS (256) is no byte.
                    out.append(&[u8::try_from(symbol).map_err(|_| Error)?])
                        .map_err(|_| Error)?;
                    *self = Self::default();
                }
            }
        }
        Ok(())
    }

    /// The string ended: padding longer than seven bits or not all ones fails.
    fn finish(self) -> Result<(), Error> {
        if self.length > 7 || self.code != (1 << self.length) - 1 {
            return Err(Error);
        }
        Ok(())
    }
}

/// Static indexes grouped by name length, in wire order. Appendix A
/// has 61 entries, so each candidate set fits in one word.
#[expect(
    clippy::indexing_slicing,
    reason = "the RFC table and its name lengths are checked at compile time"
)]
const NAMES_BY_LENGTH: [u64; 32] = {
    let mut masks = [0; 32];
    let mut i = 0;
    while i < STATIC.len() {
        masks[STATIC[i].0.len()] |= 1_u64 << i;
        i += 1;
    }
    masks
};

fn static_name_index(name: &[u8]) -> Option<usize> {
    let mut candidates = *NAMES_BY_LENGTH.get(name.len())?;
    while candidates != 0 {
        let index = candidates.trailing_zeros() as usize;
        if STATIC.get(index)?.0 == name {
            return Some(index);
        }
        candidates &= candidates - 1;
    }
    None
}

/// Search the contiguous entries for this name in RFC 7541 Appendix A.
fn static_value_index(first: usize, name: &[u8], value: &[u8]) -> Option<usize> {
    STATIC
        .get(first..)?
        .iter()
        .take_while(|&&(candidate, _)| candidate == name)
        .position(|&(_, candidate)| candidate == value)
        .map(|offset| first + offset + 1)
}

/// A dynamic table entry's name and value.
type Entry = (Box<[u8]>, Box<[u8]>);

/// The dynamic table, oldest entry first.
#[derive(Default)]
struct Table {
    entries: Vec<Entry>,
    size: usize,
    max: usize,
}

impl Table {
    fn new(max: usize) -> Self {
        Self {
            entries: Vec::new(),
            size: 0,
            max,
        }
    }

    /// Index `index` (from 1) of the static then the dynamic table.
    fn get(&self, index: usize) -> Option<(&[u8], &[u8])> {
        let index = index.checked_sub(1)?;
        if let Some(&entry) = STATIC.get(index) {
            return Some(entry);
        }
        let newest = self.entries.len().checked_sub(1)?;
        let (name, value) = self
            .entries
            .get(newest.checked_sub(index - STATIC.len())?)?;
        Some((name, value))
    }

    fn len(&self) -> usize {
        STATIC.len() + self.entries.len()
    }

    /// Evict the oldest entries until `room` more bytes fit.
    fn evict(&mut self, room: usize) {
        let mut evicted = 0;
        for (name, value) in &self.entries {
            if self.size + room <= self.max {
                break;
            }
            self.size -= ENTRY_OVERHEAD + name.len() + value.len();
            evicted += 1;
        }
        self.entries.drain(..evicted);
    }

    fn resize(&mut self, max: usize) {
        self.max = max;
        self.evict(0);
    }

    /// An entry larger than the whole table empties it and is not kept.
    fn insert(&mut self, name: &[u8], value: &[u8]) {
        let room = ENTRY_OVERHEAD + name.len() + value.len();
        self.evict(room);
        if room <= self.max {
            #[cfg_attr(
                protocol_buffer_lint,
                expect(
                    clippy::disallowed_methods,
                    reason = "eviction keeps total entry sizes within the HPACK table limit, including 32 bytes per entry"
                )
            )]
            self.entries.push((name.into(), value.into()));
            self.size += room;
        }
    }

    /// The newest dynamic entry named `name` (its value too if `exact`).
    fn find(&self, name: &[u8], value: Option<&[u8]>) -> Option<usize> {
        let newest = self
            .entries
            .iter()
            .rev()
            .position(|(n, v)| **n == *name && value.is_none_or(|value| **v == *value))?;
        Some(STATIC.len() + 1 + newest)
    }
}

/// An integer's continuation byte (RFC 7541 5.1) added in, with nghttp2's
/// bounds: 32 bits, at most five continuation bytes' worth of shift.
fn continue_integer(value: u32, shift: u32, byte: u8) -> Result<u32, Error> {
    let add = u32::from(byte & 0x7f);
    if shift >= 32 || u32::MAX >> shift < add {
        return Err(Error);
    }
    value.checked_add(add << shift).ok_or(Error)
}

#[cfg_attr(
    protocol_buffer_lint,
    expect(
        clippy::disallowed_methods,
        reason = "one prefix byte and at most usize::BITS.div_ceil(7) continuation bytes"
    )
)]
fn encode_integer(out: &mut Vec<u8>, bits: u8, prefix: u32, value: usize) {
    // Each byte pushed holds at most eight bits of `value`: its low byte.
    let low = |value: usize| value.to_le_bytes()[0];
    let limit = (1_usize << prefix) - 1;
    if value < limit {
        out.push(bits | low(value));
        return;
    }
    out.push(bits | low(limit));
    let mut rest = value - limit;
    while rest >= 128 {
        out.push(0x80 | low(rest & 0x7f));
        rest >>= 7;
    }
    out.push(low(rest));
}

/// Huffman-coded when that is shorter.
fn encode_string(out: &mut Vec<u8>, text: &[u8]) {
    let length = huffman_length(text);
    if length < text.len() {
        encode_integer(out, 0x80, 7, length);
        huffman_encode(text, out);
    } else {
        encode_integer(out, 0, 7, text.len());
        #[cfg_attr(
            protocol_buffer_lint,
            expect(
                clippy::disallowed_methods,
                reason = "the literal copies exactly the input string length written in its prefix"
            )
        )]
        out.extend_from_slice(text);
    }
}

/// The buffers `Decoder::decode` decodes a header field into. The caller owns
/// them, so a field a step returns borrows them and not the decoder, and the
/// decoder reuses their capacity field after field.
#[derive(Debug)]
pub struct Field {
    name: BoundedBytes,
    value: BoundedBytes,
}

impl Field {
    fn new(limit: usize) -> Self {
        Self {
            name: BoundedBytes::new(limit, 0),
            value: BoundedBytes::new(limit, 0),
        }
    }
}

impl Default for Field {
    fn default() -> Self {
        Self::new(MAX_DECODED_STRING)
    }
}

/// One `decode` call's outcome.
#[derive(Debug, PartialEq, Eq)]
pub struct Step<'a> {
    /// Input bytes consumed.
    pub read: usize,
    /// The header field decoded, in the `Field` passed.
    pub header: Option<(&'a [u8], &'a [u8])>,
    /// The header block ended: the input was its last and is all consumed.
    pub done: bool,
}

impl Step<'_> {
    /// `nghttp2_hd_inflate_hd`'s flags: `FINAL` (1) and `EMIT` (2).
    #[must_use]
    pub fn flags(&self) -> u32 {
        u32::from(self.done) | (u32::from(self.header.is_some()) << 1)
    }
}

/// What an integer being read (RFC 7541 5.1) counts.
#[derive(Clone, Copy)]
enum Integer {
    TableSize,
    /// An indexed field (6.1).
    Index,
    /// A literal's name index, 0 for a new name (6.2).
    Name,
    /// A string's length (5.2): the value's or the name's.
    Length {
        value: bool,
        huffman: bool,
    },
}

/// Where the decoder stands inside a representation, which fragments may
/// split anywhere, as `nghttp2_hd_inflate_hd`'s states do.
#[derive(Clone, Copy)]
enum State {
    Opcode,
    Integer {
        integer: Integer,
        value: u32,
        shift: u32,
    },
    /// A string's first byte is next: the value's or the name's.
    Length {
        value: bool,
    },
    /// `left` bytes of a string remain.
    Text {
        value: bool,
        huffman: bool,
        left: usize,
    },
}

/// The header block decoder (`nghttp2_hd_inflater`), whose table limit is
/// negotiated with SETTINGS. Its state is in cells, so it
/// decodes through a shared reference: a holder never takes it out or borrows
/// it between steps, and the field a step emits is in the caller's `Field`.
pub struct Decoder {
    string_limit: usize,
    /// Taken out only past the static table: a dynamic lookup, an insertion or
    /// a resize.
    table: Cell<Table>,
    table_limit: Cell<usize>,
    state: Cell<State>,
    /// A representation opened this block, so no table size update may follow.
    in_block: Cell<bool>,
    /// The literal being read is added to the table.
    indexing: Cell<bool>,
    huffman: Cell<Bits>,
    bad: Cell<bool>,
}

impl Decoder {
    /// Decode header names and values of at most `string_limit` bytes each.
    #[must_use]
    pub fn new(string_limit: usize) -> Self {
        Self {
            string_limit,
            table: Cell::new(Table::new(DEFAULT_TABLE_SIZE)),
            table_limit: Cell::new(DEFAULT_TABLE_SIZE),
            state: Cell::new(State::Opcode),
            in_block: Cell::new(false),
            indexing: Cell::new(false),
            huffman: Cell::default(),
            bad: Cell::new(false),
        }
    }

    /// Change the allowed capacity without expanding the peer's current table.
    /// A smaller bound takes effect when the peer acknowledges SETTINGS.
    pub fn set_table_size(&self, size: u32) {
        let limit = size as usize;
        self.table_limit.set(limit);
        self.with_table(|table| table.resize(table.max.min(limit)));
    }

    /// Decode up to the next header field of a block (`nghttp2_hd_inflate_hd`):
    /// call again with the rest of the input until it is consumed, and with
    /// `last` on the block's final fragment. A representation cut short by a
    /// fragment's end is consumed and finished by the next call, so pass the
    /// same `field` until a step emits it; after that step the decoder keeps
    /// nothing in it.
    ///
    /// # Errors
    /// Malformed input, or any call after one that failed.
    pub fn decode<'a>(
        &self,
        input: &[u8],
        last: bool,
        field: &'a mut Field,
    ) -> Result<Step<'a>, Error> {
        if self.bad.get() {
            return Err(Error);
        }
        if field.name.limit() != self.string_limit {
            *field = Field::new(self.string_limit);
        }
        match self.step(input, last, field) {
            Ok((read, emitted)) => Ok(Step {
                read,
                header: emitted.then_some((field.name.as_ref(), field.value.as_ref())),
                done: last && !emitted && read == input.len(),
            }),
            Err(error) => {
                self.bad.set(true);
                Err(error)
            }
        }
    }

    /// The bytes the dynamic table holds (RFC 7541 4.1).
    #[must_use]
    pub fn table_size(&self) -> usize {
        self.with_table(|table| table.size)
    }

    /// The block ended (`nghttp2_hd_inflate_end_headers`): the next may open
    /// with table size updates.
    pub fn end_headers(&self) {
        self.state.set(State::Opcode);
        self.in_block.set(false);
    }

    /// `f` over the dynamic table, taken out and put back. Out of line, so
    /// the static table's fields, which never touch it, don't pay for it.
    #[inline(never)]
    fn with_table<R>(&self, f: impl FnOnce(&mut Table) -> R) -> R {
        let mut table = self.table.take();
        let result = f(&mut table);
        self.table.set(table);
        result
    }

    /// The bytes read, and whether they ended in a field.
    fn step(&self, input: &[u8], last: bool, field: &mut Field) -> Result<(usize, bool), Error> {
        let mut rest = input;
        loop {
            if let State::Text {
                value,
                huffman,
                left,
            } = self.state.get()
            {
                let (text, after) = rest.split_at(left.min(rest.len()));
                rest = after;
                let out = if value {
                    &mut field.value
                } else {
                    &mut field.name
                };
                let mut bits = self.huffman.get();
                if huffman {
                    bits.decode(text, out)?;
                    self.huffman.set(bits);
                } else {
                    out.append(text).map_err(|_| Error)?;
                }
                let left = left - text.len();
                self.state.set(State::Text {
                    value,
                    huffman,
                    left,
                });
                if left > 0 {
                    break;
                }
                if huffman {
                    bits.finish()?;
                }
                if value {
                    return Ok((input.len() - rest.len(), self.emit(field)));
                }
                self.state.set(State::Length { value: true });
                continue;
            }
            let Some((&byte, after)) = rest.split_first() else {
                break;
            };
            rest = after;
            let (integer, value, shift, last_byte) = match self.state.get() {
                State::Opcode => {
                    let (integer, prefix) = match byte {
                        0x80.. => (Integer::Index, 7),
                        0x40.. => (Integer::Name, 6),
                        0x20.. if self.in_block.get() => return Err(Error),
                        0x20.. => (Integer::TableSize, 5),
                        _ => (Integer::Name, 4),
                    };
                    if !matches!(integer, Integer::TableSize) {
                        self.in_block.set(true);
                    }
                    self.indexing.set(byte & 0xc0 == 0x40);
                    let limit = (1 << prefix) - 1;
                    (integer, u32::from(byte & limit), 0, byte & limit < limit)
                }
                State::Length { value } => {
                    let huffman = byte & 0x80 != 0;
                    let integer = Integer::Length { value, huffman };
                    (integer, u32::from(byte & 0x7f), 0, byte & 0x7f < 0x7f)
                }
                State::Integer {
                    integer,
                    value,
                    shift,
                } => (
                    integer,
                    continue_integer(value, shift, byte)?,
                    shift + 7,
                    byte & 0x80 == 0,
                ),
                State::Text { .. } => unreachable!("read above"),
            };
            // nghttp2 bounds a partial integer too.
            let checked = usize::try_from(value)
                .ok()
                .filter(|&checked| match integer {
                    Integer::TableSize => checked <= self.table_limit.get(),
                    Integer::Index | Integer::Name => {
                        checked <= STATIC.len() || checked <= self.with_table(|table| table.len())
                    }
                    Integer::Length { .. } => checked <= MAX_STRING,
                })
                .ok_or(Error)?;
            if !last_byte {
                self.state.set(State::Integer {
                    integer,
                    value,
                    shift,
                });
                continue;
            }
            if self.integer(integer, checked, field)? {
                return Ok((input.len() - rest.len(), true));
            }
        }
        if last && !matches!(self.state.get(), State::Opcode) {
            return Err(Error);
        }
        Ok((input.len(), false))
    }

    /// Act on a complete integer: whether that emitted a field.
    fn integer(&self, integer: Integer, value: usize, field: &mut Field) -> Result<bool, Error> {
        self.state.set(State::Opcode);
        match integer {
            Integer::TableSize => self.with_table(|table| table.resize(value)),
            Integer::Index => {
                let Some(&(name, text)) = STATIC.get(value.wrapping_sub(1)) else {
                    self.dynamic(value, field, true)?;
                    return Ok(true);
                };
                field.name.clear();
                field.name.append(name).map_err(|_| Error)?;
                field.value.clear();
                field.value.append(text).map_err(|_| Error)?;
                return Ok(true);
            }
            Integer::Name if value == 0 => self.state.set(State::Length { value: false }),
            Integer::Name => {
                if let Some(&(name, _)) = STATIC.get(value - 1) {
                    field.name.clear();
                    field.name.append(name).map_err(|_| Error)?;
                } else {
                    self.dynamic(value, field, false)?;
                }
                self.state.set(State::Length { value: true });
            }
            Integer::Length { value: true, .. } if value == 0 => {
                field.value.clear();
                return Ok(self.emit(field));
            }
            Integer::Length {
                value: is_value,
                huffman,
            } => {
                if is_value {
                    &mut field.value
                } else {
                    &mut field.name
                }
                .clear();
                self.huffman.set(Bits::default());
                self.state.set(State::Text {
                    value: is_value,
                    huffman,
                    left: value,
                });
            }
        }
        Ok(false)
    }

    /// Entry `index` (from 1), past the static table: its name into `field`,
    /// and its value too if `value`.
    fn dynamic(&self, index: usize, field: &mut Field, value: bool) -> Result<(), Error> {
        self.with_table(|table| {
            let (name, text) = table.get(index).ok_or(Error)?;
            field.name.clear();
            field.name.append(name).map_err(|_| Error)?;
            if value {
                field.value.clear();
                field.value.append(text).map_err(|_| Error)?;
            }
            Ok(())
        })
    }

    /// A literal is complete: index it if asked.
    fn emit(&self, field: &Field) -> bool {
        self.state.set(State::Opcode);
        if self.indexing.get() {
            self.with_table(|table| table.insert(field.name.as_ref(), field.value.as_ref()));
        }
        true
    }
}

/// The header block encoder (`nghttp2_hd_deflater`).
pub struct Encoder {
    table: Table,
    /// The most the table may use, whatever the peer allows.
    limit: usize,
    /// The smallest size since the last block, which a shrink-then-grow must
    /// signal too.
    smallest: usize,
    /// A table size update opens the next block.
    notify: bool,
}

impl Encoder {
    /// An encoder whose table never exceeds `limit` (nor the 4096-byte default
    /// until the peer allows more).
    #[must_use]
    pub fn new(limit: u32) -> Self {
        let limit = limit as usize;
        Self {
            table: Table::new(limit.min(DEFAULT_TABLE_SIZE)),
            limit,
            smallest: usize::MAX,
            notify: limit < DEFAULT_TABLE_SIZE,
        }
    }

    /// The bytes the dynamic table holds (RFC 7541 4.1).
    #[must_use]
    pub fn table_size(&self) -> usize {
        self.table.size
    }

    /// The peer's `SETTINGS_HEADER_TABLE_SIZE` changed.
    pub fn set_table_size(&mut self, size: u32) {
        let size = (size as usize).min(self.limit);
        self.table.resize(size);
        self.smallest = self.smallest.min(size);
        self.notify = true;
    }

    /// Append the block coding `headers` to `out`.
    pub fn encode<'a>(
        &mut self,
        headers: impl IntoIterator<Item = (&'a [u8], &'a [u8])>,
        out: &mut Vec<u8>,
    ) {
        if std::mem::take(&mut self.notify) {
            let smallest = std::mem::replace(&mut self.smallest, usize::MAX);
            if self.table.max > smallest {
                encode_integer(out, 0x20, 5, smallest);
            }
            encode_integer(out, 0x20, 5, self.table.max);
        }
        for (name, value) in headers {
            self.field(name, value, out);
        }
    }

    /// nghttp2's choices: never index credentials or short cookies, don't
    /// index fields unlikely to repeat or too big for the table, and prefer an
    /// exact dynamic match, then the static table, then a dynamic name.
    fn field(&mut self, name: &[u8], value: &[u8], out: &mut Vec<u8>) {
        let never = name == b"authorization" || name == b"cookie" && value.len() < 20;
        let indexable_name = !never
            && !matches!(
                name,
                b":path"
                    | b"age"
                    | b"content-length"
                    | b"etag"
                    | b"if-modified-since"
                    | b"if-none-match"
                    | b"location"
                    | b"set-cookie"
            );
        if let Some(index) = indexable_name
            .then(|| self.table.find(name, Some(value)))
            .flatten()
        {
            encode_integer(out, 0x80, 7, index);
            return;
        }
        let first = static_name_index(name);
        if let Some(index) = first
            .filter(|_| !never)
            .and_then(|i| static_value_index(i, name, value))
        {
            encode_integer(out, 0x80, 7, index);
            return;
        }
        let index = first.map(|i| i + 1).or_else(|| self.table.find(name, None));
        let indexing =
            indexable_name && ENTRY_OVERHEAD + name.len() + value.len() <= self.table.max * 3 / 4;
        if indexing {
            self.table.insert(name, value);
        }
        let (bits, prefix) = match (indexing, never) {
            (true, _) => (0x40, 6),
            (false, true) => (0x10, 4),
            (false, false) => (0, 4),
        };
        // A zero name index introduces a literal name.
        encode_integer(out, bits, prefix, index.unwrap_or(0));
        if index.is_none() {
            encode_string(out, name);
        }
        encode_string(out, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_applies_the_negotiated_receive_capacity() {
        let mut block = Vec::new();
        encode_integer(&mut block, 0x20, 5, 8192);
        block.extend_from_slice(b"\x40\x01x");
        let value = [b'a'; 5000];
        encode_integer(&mut block, 0, 7, value.len());
        block.extend_from_slice(&value);
        let mut field = Field::default();
        let decoder = Decoder::new(MAX_DECODED_STRING);
        assert!(decoder.decode(&block, true, &mut field).is_err());

        let decoder = Decoder::new(MAX_DECODED_STRING);
        decoder.set_table_size(8192);
        assert_eq!(
            decoder
                .decode(&block, true, &mut field)
                .map(|step| step.read),
            Ok(block.len())
        );
        decoder.end_headers();
        decoder.set_table_size(8192);
        let expected = Some((b"x".as_slice(), value.as_slice()));
        assert_eq!(
            decoder
                .decode(&[0xbe], true, &mut field)
                .map(|step| step.header),
            Ok(expected)
        );
        decoder.end_headers();
        decoder.set_table_size(0);
        assert_eq!(decoder.table_size(), 0);
        assert!(decoder.decode(&block, true, &mut field).is_err());
    }
}
