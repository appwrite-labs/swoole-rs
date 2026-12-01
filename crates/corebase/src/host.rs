// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/core/base.cc (Swoole contributors).
//! Whole host operations from base.cc, under their C++ symbols. Logs name the function as upstream's `__SW_FUNC__` did.

use crate::CCast;
use std::cell::Cell;
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
use std::ffi::c_void;
use std::ffi::{CStr, c_char, c_int, c_long};
use std::ptr;
use std::sync::atomic::{AtomicI32, Ordering};

/// `backtrace`'s frame count: the one value, the length of the array it fills.
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
#[repr(i32)]
#[derive(Clone, Copy)]
enum Frames {
    All = 16,
}

#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
unsafe extern "C" {
    /// Fills at most `size` entries of `frames`, which `Frames` fixes at its length.
    safe fn backtrace(frames: &mut [*mut c_void; Frames::All as usize], size: Frames) -> c_int;
    /// Symbolizes the first `size` of `frames`, which `Filled` keeps within the array,
    /// into one new `malloc` block (null on failure) that the caller frees.
    safe fn backtrace_symbols(
        frames: &[*mut c_void; Frames::All as usize],
        size: Filled,
    ) -> Option<Symbols>;
}

/// `backtrace_symbols`' block, freed on drop. Only `backtrace_symbols` makes one.
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
#[repr(transparent)]
struct Symbols(ptr::NonNull<Text<'static>>);

/// A `Symbols` block with the count it was made for.
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
struct Symbolized(Symbols, Filled);

#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
impl Symbolized {
    /// The first `filled` of `frames`, symbolized; none when that fails.
    fn of(frames: &[*mut c_void; Frames::All as usize], filled: Filled) -> Option<Self> {
        backtrace_symbols(frames, filled).map(|symbols| Self(symbols, filled))
    }

    /// One string per frame.
    fn lines(&self) -> &[Text<'_>] {
        let count = usize::try_from(self.1.0).unwrap_or(0);
        // SAFETY: backtrace_symbols made the block for `count` frames: `count`
        // NUL-terminated strings, each a `Text` until the block is freed, which
        // needs `self`.
        unsafe { std::slice::from_raw_parts(self.0.0.as_ptr(), count) }
    }
}

#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
impl Drop for Symbols {
    fn drop(&mut self) {
        /// The block a dropped `Symbols` held: only this drop makes one, once per
        /// block, so `free` releases each block once.
        #[repr(transparent)]
        struct Released(ptr::NonNull<Text<'static>>);
        #[expect(
            suspicious_runtime_symbol_definitions,
            reason = "`free`'s C signature; declared safe because it takes only a \
                      `Released`, the one malloc'd block a `Symbols` owned"
        )]
        unsafe extern "C" {
            #[expect(
                clashing_extern_declarations,
                reason = "Symbols and Stack each restrict free to a private transparent pointer owner; both have the same C pointer ABI"
            )]
            safe fn free(block: Released);
        }
        free(Released(self.0));
    }
}

/// How many frames `backtrace` filled: from 0 to the array's length. Only
/// [`Filled::of`] makes one.
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
#[repr(transparent)]
#[derive(Clone, Copy)]
struct Filled(c_int);

#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
impl Filled {
    /// `backtrace`'s result, kept within the array.
    fn of(count: c_int) -> Self {
        Self(count.clamp(0, Frames::All as c_int))
    }
}

#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
use crate::sys::Text;
use crate::sys::{close, dup2, errno, set_errno};

/// `int swoole_shell_exec(const char *command, pid_t *pid, bool get_error_stream)`:
/// run `command` under `/bin/sh -c` with its stdout (and stderr when
/// `get_error_stream`) on a pipe. Returns the read end and the child's pid, or none
/// when `pipe` or `fork` fails (the latter warns).
#[must_use]
pub fn swoole_shell_exec(command: &CStr, get_error_stream: bool) -> Option<(c_int, libc::pid_t)> {
    let [read, write] = crate::sys::pipe()?;
    // The child only makes async-signal-safe calls before exec, as upstream's did.
    let child = crate::sys::fork();
    if child == -1 {
        let error = errno();
        _ = close(read);
        _ = close(write);
        set_errno(error);
        crate::log::sys_warning(c"swoole_shell_exec", format_args!("fork() failed"));
        return None;
    }
    if child == 0 {
        _ = close(read);
        if get_error_stream {
            if write == libc::STDOUT_FILENO {
                _ = dup2(write, libc::STDERR_FILENO);
            } else if write == libc::STDERR_FILENO {
                _ = dup2(write, libc::STDOUT_FILENO);
            } else {
                _ = dup2(write, libc::STDOUT_FILENO);
                _ = dup2(write, libc::STDERR_FILENO);
                _ = close(write);
            }
        } else if write != libc::STDOUT_FILENO {
            _ = dup2(write, libc::STDOUT_FILENO);
            _ = close(write);
        }
        let argv = [
            Some(c"sh".into()),
            Some(c"-c".into()),
            Some(command.into()),
            None,
        ];
        crate::sys::execv(c"/bin/sh", &argv);
        // exit(3), which runs the process's exit handlers, as upstream's child did.
        std::process::exit(127);
    }
    _ = close(write);
    Some((read, child))
}

/// `printf` of text that holds no conversion, to C's stdout.
fn put(text: &str) {
    crate::sys::print(text.as_bytes());
}

/// `swoole_dump_ascii`: each byte as its native `(unsigned) char` value.
pub fn swoole_dump_ascii(data: &[u8]) {
    for &byte in data {
        // `%u` of the promoted char.
        let byte = c_char::from_ne_bytes([byte]);
        put(&format!("{} ", c_int::from(byte).cast_unsigned()));
    }
    put("\n");
}

/// `swoole_dump_hex`: sixteen bytes per row, each row led by its offset.
pub fn swoole_dump_hex(data: &[u8]) {
    for (index, byte) in data.iter().enumerate() {
        if index % 16 == 0 {
            put(&format!("{index:08X}: "));
        }
        put(&format!("{byte:02X} "));
        if (index + 1) % 16 == 0 {
            put("\n");
        }
    }
    put("\n");
}

/// `swoole_dump_bin`: each whole `kind`-sized value, unpacked as `swoole_unpack`
/// does, printed as `%ld,`, then a newline; nothing for a type without a size.
pub fn swoole_dump_bin(data: &[u8], kind: c_char) {
    let Ok(width) = usize::try_from(crate::swoole_type_size(kind)) else {
        return;
    };
    if width == 0 {
        return;
    }
    let [format] = kind.to_ne_bytes();
    for field in data.chunks_exact(width) {
        let value = swoole_rs_framing::unpack(format, field).unwrap_or(-1);
        put(&format!("{value},"));
    }
    put("\n");
}

/// `void swoole_print_backtrace()`: up to 16 frames, one symbol per line (upstream's
/// build without Boost.Stacktrace).
pub extern "C" fn swoole_print_backtrace() {
    #[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple"))]
    {
        let mut frames = [ptr::null_mut::<c_void>(); 16];
        let filled = Filled::of(backtrace(&mut frames, Frames::All));
        let Some(symbols) = Symbolized::of(&frames, filled) else {
            return;
        };
        for line in symbols.lines() {
            crate::sys::print(line.get().to_bytes());
            put("\n");
        }
    }
}

/// `swoole::microtime`: wall-clock seconds, as libstdc++'s
/// `duration<double>` of the nanosecond `system_clock` count.
#[must_use]
pub extern "C" fn microtime() -> f64 {
    // One clock_gettime, as libstdc++'s system_clock::now(); std's SystemTime adds
    // a checked subtraction on every request (#853).
    // CLOCK_REALTIME cannot fail.
    let now = crate::sys::clock_gettime(libc::CLOCK_REALTIME).unwrap_or(libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    });
    // system_clock's signed nanosecond count, converted as libstdc++ does.
    #[expect(
        clippy::useless_conversion,
        reason = "time_t and c_long are i64 on the 64-bit targets only on some hosts"
    )]
    let nanos = i64::from(now.tv_sec)
        .wrapping_mul(1_000_000_000)
        .wrapping_add(i64::from(now.tv_nsec))
        .c_cast::<f64>();
    nanos / 1e9
}

/// `DataHead`'s layout (include/swoole.h), checked by a native static assertion.
// `repr(C)`: the pipe and task code read an event's head as bytes at fixed offsets (`EVENT_TYPE`, `TaskBuffer`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DataHead {
    pub fd: c_long,
    pub msg_id: u64,
    pub len: u32,
    pub reactor_id: i16,
    /// `type`.
    pub kind: u8,
    pub flags: u8,
    pub server_fd: u16,
    pub ext_flags: u16,
    /// The C header aliases this field as `task_source_pid` for task routing.
    pub reserved: u32,
    pub time: f64,
}

/// `swoole::websocket::Status`: how far a connection is through the WebSocket
/// upgrade, as a connection record stores it. Routing reads it once, as
/// `swoole_rs_server::WebSocket`'s typed states, and never compares it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WebSocketStatus {
    #[default]
    None = 0,
    Connection = 1,
    Handshake = 2,
    Active = 3,
    Closing = 4,
    HandshakeFailed = 5,
}

impl WebSocketStatus {
    /// Every status, in order.
    pub const ALL: [Self; 6] = [
        Self::None,
        Self::Connection,
        Self::Handshake,
        Self::Active,
        Self::Closing,
        Self::HandshakeFailed,
    ];

    /// The status's upstream number.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The status a stored [`Self::code`] names; only those are stored.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Connection,
            2 => Self::Handshake,
            3 => Self::Active,
            4 => Self::Closing,
            5 => Self::HandshakeFailed,
            _ => Self::None,
        }
    }
}

/// `swoole::ServerEventType`: what a [`DataHead`] carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ServerEvent {
    RecvData = 0,
    RecvDgram = 1,
    SendData = 2,
    SendFile = 3,
    Close = 4,
    Connect = 5,
    CloseForce = 6,
    CloseForward = 7,
    Task = 8,
    Finish = 9,
    PipeMessage = 10,
    PauseRecv = 11,
    ResumeRecv = 12,
    BufferFull = 13,
    BufferEmpty = 14,
    Incoming = 15,
    Shutdown = 16,
    CommandRequest = 17,
    CommandResponse = 18,
    ShutdownSignal = 19,
}

impl ServerEvent {
    /// The event of a `DataHead::type` byte.
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::RecvData,
            1 => Self::RecvDgram,
            2 => Self::SendData,
            3 => Self::SendFile,
            4 => Self::Close,
            5 => Self::Connect,
            6 => Self::CloseForce,
            7 => Self::CloseForward,
            8 => Self::Task,
            9 => Self::Finish,
            10 => Self::PipeMessage,
            11 => Self::PauseRecv,
            12 => Self::ResumeRecv,
            13 => Self::BufferFull,
            14 => Self::BufferEmpty,
            15 => Self::Incoming,
            16 => Self::Shutdown,
            17 => Self::CommandRequest,
            18 => Self::CommandResponse,
            19 => Self::ShutdownSignal,
            _ => return None,
        })
    }

    /// The `DataHead::type` byte.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// `Server::is_stream_event`: the event belongs to a stream connection's session.
    #[must_use]
    pub const fn is_stream(self) -> bool {
        matches!(
            self,
            Self::RecvData
                | Self::SendData
                | Self::SendFile
                | Self::Close
                | Self::Connect
                | Self::PauseRecv
                | Self::ResumeRecv
                | Self::BufferFull
                | Self::BufferEmpty
        )
    }
}

impl DataHead {
    /// The event this head carries, if `kind` names one.
    #[must_use]
    pub const fn event(&self) -> Option<ServerEvent> {
        ServerEvent::from_code(self.kind)
    }

    /// The head's bytes as native code lays them out (padding zeroed).
    #[must_use]
    #[inline]
    pub fn to_bytes(&self) -> [u8; size_of::<Self>()] {
        use std::mem::offset_of;
        let mut bytes = [0; size_of::<Self>()];
        let fields: [(usize, &[u8]); 9] = [
            (offset_of!(Self, fd), &self.fd.to_ne_bytes()),
            (offset_of!(Self, msg_id), &self.msg_id.to_ne_bytes()),
            (offset_of!(Self, len), &self.len.to_ne_bytes()),
            (offset_of!(Self, reactor_id), &self.reactor_id.to_ne_bytes()),
            (offset_of!(Self, kind), &[self.kind, self.flags]),
            (offset_of!(Self, server_fd), &self.server_fd.to_ne_bytes()),
            (offset_of!(Self, ext_flags), &self.ext_flags.to_ne_bytes()),
            (offset_of!(Self, reserved), &self.reserved.to_ne_bytes()),
            (offset_of!(Self, time), &self.time.to_ne_bytes()),
        ];
        for (at, field) in fields {
            if let Some(to) = bytes.get_mut(at..at + field.len()) {
                to.copy_from_slice(field);
            }
        }
        bytes
    }

    /// The head native code laid out in `bytes` ([`Self::to_bytes`]'s inverse).
    #[must_use]
    #[inline]
    pub fn from_bytes(bytes: &[u8; size_of::<Self>()]) -> Self {
        use std::mem::offset_of;
        fn at<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
            bytes
                .get(offset..)
                .and_then(<[u8]>::first_chunk)
                .copied()
                .unwrap_or([0; N])
        }
        let [kind, flags] = at(bytes, offset_of!(Self, kind));
        Self {
            fd: c_long::from_ne_bytes(at(bytes, offset_of!(Self, fd))),
            msg_id: u64::from_ne_bytes(at(bytes, offset_of!(Self, msg_id))),
            len: u32::from_ne_bytes(at(bytes, offset_of!(Self, len))),
            reactor_id: i16::from_ne_bytes(at(bytes, offset_of!(Self, reactor_id))),
            kind,
            flags,
            server_fd: u16::from_ne_bytes(at(bytes, offset_of!(Self, server_fd))),
            ext_flags: u16::from_ne_bytes(at(bytes, offset_of!(Self, ext_flags))),
            reserved: u32::from_ne_bytes(at(bytes, offset_of!(Self, reserved))),
            time: f64::from_ne_bytes(at(bytes, offset_of!(Self, time))),
        }
    }
}

/// `DataHead::dump`: the fields in upstream's format, with `sw_snprintf`'s
/// result: at most `buffer.len() - 1` bytes written, always NUL-terminated.
pub fn datahead_dump(h: &DataHead, buffer: &mut [u8]) -> usize {
    let text = format!(
        "DataHead[{:p}]\n{{\n    long fd = {};\n    uint64_t msg_id = {};\n    uint32_t len = {};\n    int16_t reactor_id = {};\n    uint8_t type = {};\n    uint8_t flags = {};\n    uint16_t server_fd = {};\n    uint16_t ext_flags = {};\n    double time = {};\n}}\n",
        ptr::from_ref(h),
        h.fd,
        h.msg_id,
        // `%d` of the `uint32_t`, as upstream passes it.
        h.len.cast_signed(),
        h.reactor_id,
        h.kind,
        h.flags,
        h.server_fd,
        h.ext_flags,
        fixed(h.time),
    );
    let Some(room) = buffer.len().checked_sub(1) else {
        return text.len();
    };
    let written = text.len().min(room);
    if let Some((to, rest)) = buffer.split_at_mut_checked(written) {
        to.copy_from_slice(text.as_bytes().get(..written).unwrap_or_default());
        if let Some(end) = rest.first_mut() {
            *end = 0;
        }
    }
    written
}

/// `%f` of `value`: six decimals, or C's `inf` and `nan` (signed as the libc signs
/// them: BSD-derived ones print a negative NaN unsigned).
fn fixed(value: f64) -> String {
    if value.is_nan() {
        let signed = value.is_sign_negative() && !cfg!(target_vendor = "apple");
        return if signed { "-nan" } else { "nan" }.to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_owned();
    }
    format!("{value:.6}")
}

thread_local! {
    static GENERATOR: Cell<Option<[u64; 4]>> = const { Cell::new(None) };
}

/// `std::random_device`'s seed: upstream's constructor throws when the OS has no
/// entropy to give, and nothing catches it, so the process ends rather than seed
/// predictably.
fn seed() -> [u64; 4] {
    let mut state = [0u64; 4];
    let mut entropy = [0u8; 32];
    if crate::random_bytes(&mut entropy) != entropy.len() {
        crate::fatal("std::random_device: the OS gave no entropy");
    }
    for (word, bytes) in state.iter_mut().zip(entropy.as_chunks::<8>().0) {
        *word = u64::from_ne_bytes(*bytes);
    }
    if state == [0; 4] {
        state[0] = 0x9e37_79b9_7f4a_7c15;
    }
    state
}

/// One xoshiro256** step on this thread's generator, seeded from the OS.
fn next() -> u64 {
    GENERATOR.with(|cell| {
        let mut s = cell.get().unwrap_or_else(seed);
        let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        cell.set(Some(s));
        result
    })
}

/// `uint64_t swoole_random_int()`: a uniform 64-bit value.
#[must_use]
pub fn swoole_random_int() -> u64 {
    next()
}

/// `int swoole_rand()`: `swoole_rand(0, INT_MAX)`.
#[must_use]
pub fn swoole_rand_any() -> c_int {
    swoole_rand(0, c_int::MAX)
}

/// `swoole_rand(min, max)`: uniform over the closed range; `min` when it is empty.
#[must_use]
pub fn swoole_rand(min: c_int, max: c_int) -> c_int {
    let Some(span) = u64::try_from(i64::from(max) - i64::from(min) + 1)
        .ok()
        .filter(|span| *span > 0)
    else {
        return min;
    };
    let limit = u64::MAX - u64::MAX % span;
    loop {
        let value = next();
        if value < limit {
            let offset = i64::try_from(value % span).unwrap_or_default();
            // min + offset lies in min..=max.
            return c_int::try_from(i64::from(min) + offset).unwrap_or(max);
        }
    }
}

static DEV_RANDOM: AtomicI32 = AtomicI32::new(-1);

/// `int swoole_system_random(int min, int max)`: four bytes from a cached
/// `/dev/urandom` descriptor mapped onto `min..=max`; [`swoole_rand`] when it can't
/// be opened. A short read emits a warning.
///
/// # Errors
/// Reading the descriptor failed or returned fewer than four bytes.
///
/// # Panics
/// Unless `max > min`, as upstream asserts.
#[expect(
    clippy::panic_in_result_fn,
    reason = "invalid ranges violate the upstream precondition; I/O failures are recoverable"
)]
pub fn swoole_system_random(min: c_int, max: c_int) -> std::io::Result<c_int> {
    assert!(max > min, "swoole_system_random: max > min");
    let mut fd = DEV_RANDOM.load(Ordering::Relaxed);
    if fd == -1 {
        fd = crate::sys::open(c"/dev/urandom", libc::O_RDONLY, 0).unwrap_or(-1);
        DEV_RANDOM.store(fd, Ordering::Relaxed);
        if fd < 0 {
            return Ok(swoole_rand(min, max));
        }
    }
    system_random_with(min, max, || {
        let mut value = [0u8; 4];
        if let Err(error) = match crate::sys::read(fd, &mut value) {
            Some(4) => Ok(()),
            Some(_) => Err(std::io::ErrorKind::UnexpectedEof.into()),
            None => Err(std::io::Error::last_os_error()),
        } {
            crate::log::sys_warning(
                c"swoole_system_random",
                format_args!("read() from /dev/urandom failed"),
            );
            return Err(error);
        }
        Ok(u32::from_ne_bytes(value))
    })
}

/// Accept whole sets of residues, including the full signed-int range.
fn system_random_with(
    min: c_int,
    max: c_int,
    mut draw: impl FnMut() -> std::io::Result<u32>,
) -> std::io::Result<c_int> {
    let width = (i64::from(max) - i64::from(min) + 1).cast_unsigned();
    let draws = u64::from(u32::MAX) + 1;
    let limit = draws - draws % width;
    loop {
        let value = u64::from(draw()?);
        if value < limit {
            // The accepted offset lies in 0..width, so the sum is in min..=max.
            return Ok(
                c_int::try_from(i64::from(min) + (value % width).cast_signed()).unwrap_or(max),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/modules/corebase/system_random.rs"]
mod system_random_tests;

/// `dup2` onto stdout, then stderr: each call's errno, 0 when it succeeded.
fn redirect(new_fd: c_int) -> [c_int; 2] {
    [libc::STDOUT_FILENO, libc::STDERR_FILENO].map(|target| {
        dup2(new_fd, target).map_or_else(|error| error.raw_os_error().unwrap_or(0), |_| 0)
    })
}

/// `void swoole_redirect_stdout(int new_fd)`: `dup2` onto stdout, then stderr.
pub extern "C" fn swoole_redirect_stdout(new_fd: c_int) {
    let failed = redirect(new_fd);
    let origin = c"swoole_redirect_stdout";
    if failed[0] != 0 {
        crate::log::sys_warning_errno(
            failed[0],
            origin,
            format_args!("dup2(STDOUT_FILENO) failed"),
        );
    }
    if failed[1] != 0 {
        crate::log::sys_warning_errno(
            failed[1],
            origin,
            format_args!("dup2(STDERR_FILENO) failed"),
        );
    }
}

/// `void swoole_redirect_stdout(const char *file)`: append to `file`, created 0644.
pub fn swoole_redirect_stdout_file(file: &CStr) {
    let opened = crate::sys::open(file, libc::O_WRONLY | libc::O_APPEND | libc::O_CREAT, 0o644);
    if let Ok(fd) = opened {
        swoole_redirect_stdout(fd);
        _ = close(fd);
    } else {
        let file = file.to_string_lossy();
        crate::log::sys_warning(
            c"swoole_redirect_stdout",
            format_args!("open('{file}') failed"),
        );
    }
}

/// `void swoole_print_backtrace_on_error()`: the backtrace and the host's own,
/// when `print_backtrace_on_error` is set.
pub extern "C" fn swoole_print_backtrace_on_error() {
    if !crate::swr_v1_core_print_backtrace_on_error() {
        return;
    }
    swoole_print_backtrace();
    if let Some(host) = crate::swr_v1_core_print_backtrace() {
        host();
    }
}

thread_local! {
    static EXITING: Cell<bool> = const { Cell::new(false) };
}

/// `void swoole_exit(int status)`. Concurrent exits from several threads can
/// crash, so callers queue on a lock that the exiting thread keeps; an exit
/// handler on that thread that exits again goes straight through.
#[unsafe(export_name = "swr_v1_ffi_exit")]
pub extern "C" fn swoole_exit(status: c_int) -> ! {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if !EXITING.replace(true) {
        #[expect(
            clippy::mem_forget,
            reason = "the exit lock stays held until the process ends"
        )]
        std::mem::forget(LOCK.lock());
    }
    // exit(3); std's own guard against a concurrent exit never engages, as the lock
    // above already queues other threads.
    std::process::exit(status)
}

/// `sw_snprintf`'s and `sw_vsnprintf`'s bound on what `vsnprintf` returned: a
/// query of size 0 gets the count as is, an error 0 with the output emptied through
/// `first` (the buffer's first byte, none for size 0), and a truncation `size - 1`.
/// C's `vsnprintf` already ended truncated output at `size - 1`, which upstream
/// writes again.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_core_format_result(
    first: Option<&mut c_char>,
    size: usize,
    formatted: c_int,
    zero_query: bool,
) -> usize {
    if zero_query && size == 0 {
        return formatted.c_cast::<usize>();
    }
    let Ok(formatted) = usize::try_from(formatted) else {
        if let Some(first) = first {
            *first = 0;
        }
        return 0;
    };
    formatted.min(size.saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn formatting_result_keeps_query_error_and_termination_boundaries() {
        assert_eq!(swr_v1_core_format_result(None, 0, -1, true), usize::MAX);
        assert_eq!(swr_v1_core_format_result(None, 0, 17, true), 17);
        for size in [1usize, 2, 8, 16] {
            for formatted in [-7, -1, 0, 1, 7, 8, 16, 99] {
                let mut first: c_char = 0x55;
                let length = usize::try_from(formatted).map_or(0, |count| count.min(size - 1));
                assert_eq!(
                    swr_v1_core_format_result(Some(&mut first), size, formatted, false),
                    length
                );
                assert_eq!(first, if formatted < 0 { 0 } else { 0x55 });
            }
        }
    }

    /// libc ends truncated output at `size - 1` itself, so the bound writes nothing.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no snprintf")]
    fn formatting_result_keeps_libc_truncation() {
        let mut bytes = [c_char::from_ne_bytes([0x55]); 8];
        let formatted =
            unsafe { libc::snprintf(bytes.as_mut_ptr(), 4, c"%s".as_ptr(), c"abcdef".as_ptr()) };
        let [first, ..] = &mut bytes;
        assert_eq!(
            swr_v1_core_format_result(Some(first), 4, formatted, false),
            3
        );
        assert_eq!(
            bytes.map(|byte| byte.to_ne_bytes()[0]),
            *b"abc\0\x55\x55\x55\x55"
        );
    }
    #[test]
    fn dump_bin_skips_types_without_a_size() {
        swoole_dump_bin(&[], c_char::from_ne_bytes(*b"x"));
    }

    #[test]
    fn rand_covers_the_closed_range_only() {
        let mut seen = [false; 7];
        for _ in 0..2000 {
            let value = swoole_rand(-3, 3);
            assert!((-3..=3).contains(&value), "{value} out of range");
            seen[usize::try_from(value + 3).unwrap()] = true;
        }
        assert!(seen.iter().all(|hit| *hit), "every value drawn");
        assert_eq!(swoole_rand(5, 5), 5);
        assert_eq!(swoole_rand(5, 4), 5, "empty range");
        let full = swoole_rand(c_int::MIN, c_int::MAX);
        assert!((c_int::MIN..=c_int::MAX).contains(&full), "full range");
        assert_ne!(swoole_random_int(), swoole_random_int());
    }

    #[test]
    fn system_random_reads_urandom_into_the_range() {
        for _ in 0..100 {
            let value = swoole_system_random(10, 20).unwrap();
            assert!((10..=20).contains(&value), "{value} out of range");
        }
    }

    #[test]
    fn microtime_is_wall_clock_seconds() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        assert!((microtime() - now).abs() < 1.0, "within a second");
    }

    #[test]
    fn datahead_dump_formats_and_truncates_like_sw_snprintf() {
        let head = DataHead {
            fd: -7,
            msg_id: u64::MAX,
            len: 12,
            reactor_id: -1,
            kind: 3,
            flags: 255,
            server_fd: 9,
            ext_flags: 65535,
            reserved: 0,
            time: 1.5,
        };
        let mut buffer = [0; 512];
        let n = datahead_dump(&head, &mut buffer);
        let text = CStr::from_bytes_until_nul(&buffer)
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(text.len(), n);
        let body = &text[text.find(']').unwrap() + 1..];
        assert_eq!(
            body,
            "\n{\n    long fd = -7;\n    uint64_t msg_id = 18446744073709551615;\n    uint32_t len = 12;\n    int16_t reactor_id = -1;\n    uint8_t type = 3;\n    uint8_t flags = 255;\n    uint16_t server_fd = 9;\n    uint16_t ext_flags = 65535;\n    double time = 1.500000;\n}\n"
        );
        let mut short = [0x55; 8];
        let n = datahead_dump(&head, &mut short);
        assert_eq!((n, short[7]), (7, 0));
    }

    /// Upstream `TEST(base, datahead_dump)`, its inputs and its assertion as written:
    /// `std::string::find` returns `npos` (greater than 1) when the text is absent.
    #[test]
    fn base_datahead_dump() {
        let head = DataHead {
            fd: 123,
            msg_id: 0,
            len: 0,
            reactor_id: 0,
            kind: 0,
            flags: 0,
            server_fd: 0,
            ext_flags: 0,
            reserved: 0,
            time: 0.0,
        };
        let mut buffer = [0; 128];
        let n = datahead_dump(&head, &mut buffer);
        let text = String::from_utf8_lossy(&buffer[..n]);
        assert!(text.find("int fd = 123;").unwrap_or(usize::MAX) > 1);
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri can't spawn a process")]
    fn shell_exec_pipes_the_command_output() {
        let (fd, pid) = swoole_shell_exec(c"echo out; echo err >&2", true).expect("spawned");
        assert!(pid > 0, "spawned");
        let mut output = Vec::new();
        let mut chunk = [0u8; 64];
        loop {
            let n = unsafe { libc::read(fd, chunk.as_mut_ptr().cast(), chunk.len()) };
            if n <= 0 {
                break;
            }
            output.extend_from_slice(&chunk[..usize::try_from(n).unwrap()]);
        }
        _ = close(fd);
        let mut status = 0;
        unsafe { libc::waitpid(pid, &raw mut status, 0) };
        assert_eq!(output, b"out\nerr\n");
    }

    #[test]
    fn redirect_reports_each_dup2_errno() {
        assert_eq!(redirect(-1), [libc::EBADF, libc::EBADF]);
    }
}
