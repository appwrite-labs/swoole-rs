// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/protocol/base.cc (Swoole contributors).
//! `Protocol::recv_with_length_protocol`, `recv_with_eof_protocol` and
//! `recv_split_by_eof`: [`swoole_rs_framing::recv::recv`] with each effect on the socket,
//! the buffer and the protocol's callbacks; `default_length_func`; and `swoole_hton64`/`swoole_ntoh64`. Logs name the
//! upstream function that wrote them.
use core::ffi::{CStr, c_int};

use crate::protocol::{GetPackageLength, Package, Protocol};
use swoole_rs_corebase::buffer::string::StringBuffer;
use swoole_rs_corebase::log::LogLevel::{SW_LOG_ERROR as LOG_ERROR, SW_LOG_WARNING as LOG_WARNING};
use swoole_rs_corebase::net_types::{PacketLength, SocketAddress};
use swoole_rs_corebase::reactor::{Caught, Socket, SocketFields, swr_v1_socket_reset_on_close};
use swoole_rs_corebase::{log, swr_v1_core_pagesize};
use swoole_rs_error::ErrorCode;
use swoole_rs_framing::recv::{self, Buffer, Effects, Length, Received, Split, Status, recv};
use swoole_rs_framing::recv::{FLAG_DYNAMIC, FLAG_PAUSED, FLAG_REMOVED, FLAG_WAIT, Mode, Op};
use swoole_rs_framing::{DefaultLength, default_length};

/// One receive: the protocol and socket each effect acts on, live for the receive.
#[derive(Clone, Copy)]
pub struct Recv<'a, S> {
    mode: Mode,
    socket: Socket<'a>,
    /// Supplies the current protocol and its optional PHP length callable.
    owner: S,
}

/// Live protocol settings read again after callbacks that may reconfigure the socket.
pub trait Source: Copy {
    fn protocol(self) -> Protocol;
    fn address(self) -> *const Protocol;
    fn length_owner(self) -> Option<std::rc::Rc<dyn core::any::Any>>;
    /// Whether this receive still names an open transport after a user callback.
    /// Clients use the socket's removal flag; server sources also pin their session.
    fn is_live(self, _socket: Socket<'_>) -> bool {
        true
    }
    /// Whether the receive buffer of `socket` may grow to `size` bytes: a server
    /// connection's memory budget, which logs a refusal. A client's has none.
    fn admits_growth(self, _socket: Socket<'_>, _size: usize) -> bool {
        true
    }
}

/// How a length receive measures and hands on each package.
pub trait Packages {
    /// The fixed length header size, or `None` to ask the protocol's callbacks.
    const HEAD: Option<u32>;
    fn dynamic_header(&self, _: &Protocol) -> Option<u8> {
        None
    }
    /// Measures the buffered bytes. After a user callback, `after_callback` refreshes
    /// the socket state and reports whether it closed; that overrides its length.
    #[inline(always)]
    fn length(
        &self,
        r: &Recv<'_, impl Source>,
        bytes: &[u8],
        after_callback: impl FnOnce() -> bool,
    ) -> Length {
        let mut pl = PacketLength::new(bytes);
        // A copy: the callback may run PHP that rewrites the protocol.
        let protocol = r.owner.protocol();
        let Some(get) = protocol.get_package_length else {
            return Length::Malformed;
        };
        let header = self.dynamic_header(&protocol);
        let default: GetPackageLength = default_length_func;
        if std::ptr::fn_addr_eq(get, default) {
            return measure_default(&protocol, header, &mut pl).into();
        }
        let length = get(&protocol, header, r.owner.length_owner(), &mut pl);
        if after_callback() {
            Length::Closed
        } else {
            length.into()
        }
    }
    /// `onPackage` over a whole package; whether it succeeded. No reference to the
    /// protocol is held across it: the callback may run PHP that rewrites it.
    fn dispatch(&self, r: &Recv<'_, impl Source>, package: Package<'_>) -> bool;
    /// Whether the live session paused receiving, possibly while still watching writes.
    fn paused(&self) -> bool;
}

/// The protocol's own callbacks, as upstream calls them, over a client's socket: never
/// a server session's, so never a paused one.
struct Callbacks;

impl Packages for Callbacks {
    const HEAD: Option<u32> = None;
    #[inline(always)]
    fn dispatch(&self, r: &Recv<'_, impl Source>, package: Package<'_>) -> bool {
        // Read before the call, which may rewrite the protocol.
        let Some(on_package) = r.owner.protocol().on_package else {
            return false;
        };
        on_package(r.owner.address(), r.socket, package)
    }
    fn paused(&self) -> bool {
        false
    }
}

/// A [`Recv`] and its buffer, whose packages `K` measures and hands on, and the
/// `recv_wait` the socket holds: only this receive writes it, so a flag that didn't
/// change costs no edit.
struct With<'a, S, K>(Recv<'a, S>, bool, K, &'a mut StringBuffer);

impl<S: Source, K: Packages> With<'_, S, K> {
    /// `socket->recv_wait = flags & FLAG_WAIT`, when it differs.
    #[inline(always)]
    fn apply_wait(&mut self, flags: u32) {
        let wait = flags & FLAG_WAIT != 0;
        if wait != self.1 {
            self.1 = wait;
            self.0.socket.edit(|s| s.apply_framing_wait(flags));
        }
    }

    /// `flags` from the socket, after an effect that may have removed, paused or
    /// closed it.
    #[inline(always)]
    fn refresh(&mut self, flags: &mut u32) {
        *flags = self
            .0
            .socket
            .read(|s| s.framing_flags(|| self.0.owner.is_live(self.0.socket) && self.2.paused()));
        self.1 = *flags & FLAG_WAIT != 0;
    }

    /// Runs `f` between applying `flags`' wait and refreshing them.
    #[inline(always)]
    fn around<T>(&mut self, flags: &mut u32, f: impl FnOnce(&mut Self) -> T) -> T {
        self.apply_wait(*flags);
        let result = f(self);
        self.refresh(flags);
        result
    }
}

/// `proto_error`: the warning, with the peer's address (or the socket's own when
/// `getpeername` fails) appended as `<host:port>`.
fn proto_error(socket: Socket<'_>, code: ErrorCode, origin: &CStr, message: &str) {
    let (host, port) = socket.read(|socket| {
        // Over a copy of the socket's own address; `get_peer_name` types it.
        let (addr, len) = socket.address_storage();
        let mut peer = SocketAddress { addr, len, kind: 0 };
        // Miri's socketpairs have no getpeername. Use the local address fallback.
        if !cfg!(miri) && socket.get_peer_name(&mut peer) {
            crate::address::host_port(&peer)
        } else {
            let host = socket.with_host(|host| host.to_string_lossy().into_owned());
            (host, socket.port().into())
        }
    });
    log::error_log(
        LOG_WARNING,
        code as c_int,
        origin,
        format_args!("{message}<{host}:{port}>"),
    );
}

impl<S: Source, K: Packages> Effects for With<'_, S, K> {
    #[inline(always)]
    fn admits(&mut self, size: usize) -> bool {
        self.0.owner.admits_growth(self.0.socket, size)
    }
    #[inline(always)]
    fn effect(&mut self, op: Op, arg: usize, flags: &mut u32) {
        self.around(flags, |r| rare(r.0, r.3, op, arg));
    }
    /// A read leaves the socket as it was; only a failed one refreshes `flags`.
    #[inline(always)]
    fn recv(&mut self, size: usize, flags: &mut u32) -> Received {
        self.apply_wait(*flags);
        let socket = self.0.socket;
        // The loop asks for at most the buffer's free tail.
        let read = self.3.fill_within(size, |tail| {
            swoole_rs_corebase::tls::upstream::recv_spare(socket, tail, 0)
        });
        if let Some(n) = read {
            return Received::Bytes(n);
        }
        let received = failed_recv(&self.0, size);
        self.refresh(flags);
        received
    }
    /// Custom length callbacks refresh the socket state; built-in lengths cannot close it.
    #[inline(always)]
    fn length(&mut self, from: usize, flags: &mut u32) -> Length {
        self.apply_wait(*flags);
        self.2.length(
            &self.0,
            self.3.view().get(from..).unwrap_or_default(),
            || {
                let live = self.0.owner.is_live(self.0.socket);
                *flags = self
                    .0
                    .socket
                    .read(|s| s.framing_flags(|| live && self.2.paused()));
                self.1 = *flags & FLAG_WAIT != 0;
                !live || *flags & (FLAG_REMOVED | FLAG_PAUSED) == FLAG_REMOVED
            },
        )
    }
    #[inline(always)]
    fn dispatch(&mut self, from: usize, flags: &mut u32) -> bool {
        self.apply_wait(*flags);
        let b = &mut *self.3;
        let length = usize::try_from(b.offset().unsigned_abs()).unwrap_or(usize::MAX);
        let handled = self.2.dispatch(&self.0, Package::of(b, from, length));
        self.refresh(flags);
        handled
    }
    fn split(&mut self, flags: &mut u32) -> Split {
        self.around(flags, split)
    }
    fn ssl_pending(&mut self, flags: &mut u32) -> bool {
        self.around(flags, |r| {
            swoole_rs_corebase::tls::Ssl::of(r.0.socket).is_some_and(|ssl| ssl.get().pending() > 0)
        })
    }
    fn page(&mut self, flags: &mut u32) -> usize {
        self.around(flags, |_| swr_v1_core_pagesize() as usize)
    }
    #[inline(always)]
    fn buffer(&mut self) -> Buffer {
        Buffer {
            length: self.3.len(),
            size: self.3.size(),
            offset: self.3.offset(),
        }
    }
    #[inline(always)]
    fn set_buffer(&mut self, length: usize, offset: i64) {
        self.3.truncate(length);
        self.3.set_offset(offset);
    }
    #[inline(always)]
    fn data(&mut self) -> &[u8] {
        self.3.view()
    }
    #[inline(always)]
    fn protocol(&self) -> recv::Protocol {
        let p = self.0.owner.protocol();
        recv::Protocol {
            split_by_eof: p.split_by_eof,
            package_eof: p.package_eof,
            package_eof_len: p.package_eof_len,
            package_length_offset: p.package_length_offset,
            package_max_length: p.package_max_length,
        }
    }
}

/// The function a log names.
fn origin(r: &Recv<'_, impl Source>) -> &'static CStr {
    if r.mode == Mode::Length {
        c"Protocol::recv_with_length_protocol"
    } else {
        c"Protocol::recv_with_eof_protocol"
    }
}

/// A failed read of at most `size` bytes: `catch_read_error` decides.
#[cold]
#[inline(never)]
fn failed_recv(r: &Recv<'_, impl Source>, size: usize) -> Received {
    let s = r.socket;
    let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    match s.catch_error(errno) {
        Caught::Error => {
            let origin = origin(r);
            if r.mode == Mode::Length {
                log::sys_warning_errno(
                    errno,
                    origin,
                    format_args!("recv({}, {size}) failed", s.fd()),
                );
            } else {
                log::sys_warning_errno(
                    errno,
                    origin,
                    format_args!("recv from socket#{} failed", s.fd()),
                );
            }
            Received::Done
        }
        Caught::Close => Received::Close,
        Caught::Wait | Caught::Invalid | Caught::ReduceSize => Received::Done,
    }
}

/// `buffer->split` on the EOF, each part to `onPackage` while the socket stays.
#[cold]
#[inline(never)]
fn split<S: Source, K: Packages>(with: &mut With<'_, S, K>) -> Split {
    let With(r, _, packages, buffer) = with;
    // A copy: `onPackage` may run PHP whose `set()` rewrites the protocol.
    let (eof, eof_len) = {
        let p = r.owner.protocol();
        (p.package_eof, p.package_eof_len)
    };
    // The protocol's settings bound the length by the array.
    let Some(eof) = eof.get(..usize::from(eof_len)) else {
        return Split::Failed;
    };
    let mut stopped_at = Split::Failed;
    let delivered = buffer.split_with(eof, |b, start, length| {
        if length > r.owner.protocol().package_max_length as usize {
            rare(*r, b, Op::LogTooLarge, length);
            return false;
        }
        if !packages.dispatch(r, Package::of(b, start, length)) {
            return false;
        }
        let (closing, paused_or_removed, stopped) = r.socket.read(|s| {
            (
                s.close_deferred(),
                s.recv_paused || s.has_left_reactor(),
                s.reads_stopped(),
            )
        });
        if closing {
            return false;
        }
        if stopped {
            if !r.owner.is_live(r.socket) {
                // A server can queue its close behind a TLS reply. Stop
                // dispatching input and leave the write handler to drain it.
                if !paused_or_removed
                    && r.socket
                        .read(|s| s.registered_for(swoole_rs_corebase::reactor::Events::WRITE))
                {
                    stopped_at = Split::Draining;
                }
                return false;
            }
            if paused_or_removed || packages.paused() {
                let end = start + length;
                stopped_at = Split::Delivered(end);
                if end < b.len() {
                    r.socket.edit(SocketFields::skip_next_recv);
                }
                return false;
            }
        }
        true
    });
    delivered.map_or(stopped_at, Split::Delivered)
}

/// The effects a frame rarely needs.
#[cold]
#[inline(never)]
fn rare(r: Recv<'_, impl Source>, b: &mut StringBuffer, op: Op, arg: usize) {
    let s = r.socket;
    let length_mode = r.mode == Mode::Length;
    let origin = origin(&r);
    match op {
        Op::Extend => b.extend(arg),
        Op::Reduce => b.reduce(i64::try_from(arg).unwrap_or(i64::MAX)),
        Op::ClearSkip => s.edit(SocketFields::clear_recv_skip),
        Op::LogMalformed => {
            let message = format!("received {} bytes of malformed data, remote_addr=", b.len());
            proto_error(
                s,
                ErrorCode::SW_ERROR_PACKAGE_MALFORMED_DATA,
                origin,
                &message,
            );
        }
        Op::LogNoLength => {
            log::error_log(
                LOG_WARNING,
                ErrorCode::SW_ERROR_PACKAGE_LENGTH_NOT_FOUND as c_int,
                origin,
                format_args!(
                    "bad request, no length found in {} bytes, remote_addr=",
                    b.len()
                ),
            );
        }
        Op::LogTooLarge => {
            let message = if length_mode {
                format!("the received packet length {arg} is too large, remote_addr=")
            } else {
                format!("The received data packet is too large, length={arg}")
            };
            proto_error(
                s,
                ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE,
                origin,
                &message,
            );
        }
        Op::Reset => _ = swr_v1_socket_reset_on_close(s.fd()),
    }
}

/// One receive of `mode` from `socket` into `buffer`.
#[inline(always)]
pub fn receive<'a, S: Source, K: Packages>(
    socket: Socket<'a>,
    owner: S,
    buffer: &'a mut StringBuffer,
    mode: Mode,
    packages: K,
    initial: Option<u32>,
) -> Status {
    let mut r = With::<S, K>(
        Recv {
            mode,
            socket,
            owner,
        },
        false,
        packages,
        buffer,
    );
    let mut flags = initial.unwrap_or_else(|| {
        socket.read(|s| s.framing_entry_flags(|| owner.is_live(socket) && r.2.paused()))
    });
    r.1 = flags & FLAG_WAIT != 0;
    let mut head = 0;
    if let Some(fixed) = K::HEAD {
        head = fixed;
    } else if mode == Mode::Length {
        let p = r.0.owner.protocol();
        let size = p.get_package_length_size;
        head = u32::from(r.2.dynamic_header(&p).unwrap_or(p.package_length_size));
        if size.is_some() {
            flags |= FLAG_DYNAMIC;
        }
    }
    let status = recv(mode, head, &mut flags, &mut r);
    r.apply_wait(flags);
    if flags & swoole_rs_framing::recv::FLAG_SKIP != 0 {
        socket.edit(SocketFields::skip_next_recv);
    }
    status
}

pub(crate) fn client_receive(
    source: impl Source,
    socket: Socket<'_>,
    buffer: &mut StringBuffer,
    eof: bool,
) -> bool {
    let mode = if eof { Mode::Eof } else { Mode::Length };
    receive(socket, source, buffer, mode, Callbacks, None) != Status::Err
}

/// `static ssize_t Protocol::default_length_func(const Protocol *, Socket *, PacketLength *)`.
// Callback tables compare this address; the direct path inlines only the parser below.
#[inline(never)]
pub fn default_length_func(
    p: &Protocol,
    header: Option<u8>,
    _owner: Option<std::rc::Rc<dyn core::any::Any>>,
    pl: &mut PacketLength,
) -> Option<usize> {
    measure_default(p, header, pl)
}

#[inline(always)]
fn measure_default(p: &Protocol, header: Option<u8>, pl: &mut PacketLength) -> Option<usize> {
    let size = header.unwrap_or(p.package_length_size);
    let bytes = pl.bytes();
    match default_length(
        p.package_length_type,
        bytes,
        u32::from(p.package_length_offset),
        u32::from(size),
        u32::from(p.package_body_offset),
    ) {
        DefaultLength::Need(need) => {
            pl.header_len = u32::try_from(need).unwrap_or(u32::MAX);
            Some(0)
        }
        DefaultLength::Total(total) => {
            pl.header_len = u32::from(p.package_length_size);
            // A total past `ssize_t` is upstream's negative length.
            isize::try_from(total)
                .ok()
                .and_then(|total| usize::try_from(total).ok())
        }
        DefaultLength::Format => {
            invalid_format(p.package_length_type);
            None
        }
        DefaultLength::Invalid => None,
    }
}

fn invalid_format(format: u8) {
    log::error_log(
        LOG_ERROR,
        ErrorCode::SW_ERROR_INVALID_PARAMS as c_int,
        c"swoole_unpack",
        format_args!("Invalid format specifier '{}'", char::from(format)),
    );
}

/// `uint64_t swoole_hton64(uint64_t)`.
#[must_use]
pub const fn swoole_hton64(value: u64) -> u64 {
    value.to_be()
}

/// `uint64_t swoole_ntoh64(uint64_t)`.
#[must_use]
pub const fn swoole_ntoh64(value: u64) -> u64 {
    value.to_be()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    use swoole_rs_corebase::CCast;
    use swoole_rs_corebase::reactor::SocketRecord;

    impl Source for &std::cell::Cell<Protocol> {
        fn protocol(self) -> Protocol {
            self.get()
        }
        fn address(self) -> *const Protocol {
            self.as_ptr()
        }
        fn length_owner(self) -> Option<std::rc::Rc<dyn core::any::Any>> {
            None
        }
    }

    /// Upstream's `int64_t swoole_unpack(char, const void *)`: -1 for too few bytes or
    /// an unknown format.
    fn swoole_unpack(format: u8, data: &[u8]) -> i64 {
        swoole_rs_framing::unpack(format, data).unwrap_or(-1)
    }

    thread_local! {
        static PACKAGES: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    }

    fn record(_: *const Protocol, _: Socket<'_>, mut packet: Package<'_>) -> bool {
        PACKAGES.with_borrow_mut(|p| p.push(packet.bytes().to_vec()));
        true
    }

    /// The framed receive of `LENGTH` a client's read makes, over these records.
    fn client_recv<const LENGTH: bool>(
        protocol: &std::cell::Cell<Protocol>,
        socket: Socket<'_>,
        buffer: &mut StringBuffer,
    ) -> c_int {
        let mode = if LENGTH { Mode::Length } else { Mode::Eof };
        receive(socket, protocol, buffer, mode, Callbacks, None) as c_int
    }

    /// A connected socket with `sent` waiting, the protocol and an 8-byte buffer.
    fn stream(sent: &[u8]) -> (SocketRecord, UnixStream, UnixStream, Protocol, StringBuffer) {
        let (mut peer, reader) = UnixStream::pair().unwrap();
        assert_eq!(peer.write(sent).unwrap(), sent.len());
        reader.set_nonblocking(true).unwrap();
        let mut socket = SocketRecord::new();
        socket.fd = reader.as_raw_fd();
        socket.socket_type = 5; // SW_SOCK_UNIX_STREAM
        let mut protocol = Protocol::EMPTY;
        protocol.package_max_length = 1024;
        protocol.on_package = Some(record);
        let mut buffer = StringBuffer::EMPTY;
        buffer.alloc(8, None);
        PACKAGES.with_borrow_mut(Vec::clear);
        (socket, peer, reader, protocol, buffer)
    }

    #[test]
    fn framing_reads_updated_settings_at_the_same_protocol_address() {
        let protocol = std::cell::Cell::new(Protocol::EMPTY);
        let mut socket = SocketRecord::new();
        let recv = Recv {
            mode: Mode::Length,
            socket: Socket::new(&mut socket),
            owner: &protocol,
        };
        let original = recv.owner.address();
        protocol.set(Protocol {
            package_length_size: 8,
            ..protocol.get()
        });
        assert_eq!(recv.owner.protocol().package_length_size, 8);
        assert_eq!(recv.owner.address(), original);
        assert_eq!(original, protocol.as_ptr().cast_const());
    }

    #[test]
    fn length_protocol_with_the_default_length() {
        let (mut socket, peer, reader, mut protocol, mut buffer) =
            stream(b"\x00\x03abc\x00\x0chello world!");
        protocol.package_length_type = b'n';
        protocol.package_length_size = 2;
        protocol.package_body_offset = 2;
        protocol.get_package_length = Some(default_length_func);
        let protocol = std::cell::Cell::new(protocol);
        let status = client_recv::<true>(&protocol, Socket::new(&mut socket), &mut buffer);
        assert_eq!(status, 0);
        let status = client_recv::<true>(&protocol, Socket::new(&mut socket), &mut buffer);
        assert_eq!(status, 0);
        PACKAGES.with_borrow(|p| {
            assert_eq!(
                *p,
                [b"\x00\x03abc".to_vec(), b"\x00\x0chello world!".to_vec()]
            );
        });
        // A parallel fork can inherit the peer. Miri models close but not socketpair shutdown.
        if !cfg!(miri) {
            peer.shutdown(std::net::Shutdown::Write).unwrap();
        }
        drop(peer);
        let status = client_recv::<true>(&protocol, Socket::new(&mut socket), &mut buffer);
        assert_eq!(status, -1);
        buffer.dispose();
        drop(reader);
    }

    #[test]
    fn split_stops_on_callback_failure_or_removal() {
        fn fail(p: *const Protocol, s: Socket<'_>, packet: Package<'_>) -> bool {
            record(p, s, packet);
            false
        }
        fn remove(p: *const Protocol, s: Socket<'_>, packet: Package<'_>) -> bool {
            s.edit(|fields| fields.removed = true);
            record(p, s, packet)
        }
        let (mut socket, _peer, _reader, mut protocol, mut buffer) = stream(b"");
        let socket = Socket::new(&mut socket);
        protocol.package_eof[..2].copy_from_slice(b"\r\n");
        protocol.package_eof_len = 2;
        protocol.split_by_eof = true;
        buffer.append(b"a\r\nb\r\n");
        protocol.on_package = Some(fail);
        let owner = std::cell::Cell::new(protocol);
        assert_eq!(
            receive(socket, &owner, &mut buffer, Mode::Split, Callbacks, None),
            Status::Close
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\r\n".to_vec()]));

        buffer.set_offset(0);
        PACKAGES.with_borrow_mut(Vec::clear);
        protocol.on_package = Some(remove);
        owner.set(protocol);
        assert_eq!(
            receive(socket, &owner, &mut buffer, Mode::Split, Callbacks, None),
            Status::Ok
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\r\n".to_vec()]));
        assert_eq!(buffer.view(), b"b\r\n");
        assert_eq!(buffer.offset(), 0);

        protocol.on_package = Some(record);
        owner.set(protocol);
        assert_eq!(client_recv::<false>(&owner, socket, &mut buffer), 0);
        assert_eq!(
            receive(socket, &owner, &mut buffer, Mode::Split, Callbacks, None),
            Status::Ok
        );
        assert_eq!(buffer.view(), b"b\r\n");
        socket.edit(|s| s.removed = false);
        assert_eq!(client_recv::<false>(&owner, socket, &mut buffer), 0);
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\r\n".to_vec(), b"b\r\n".to_vec()]));
        assert_eq!(buffer.len(), 0);
        buffer.dispose();
    }

    #[test]
    fn split_ends_when_the_last_callback_releases_the_client() {
        struct Release<'a>(&'a std::cell::Cell<Protocol>);
        impl Packages for Release<'_> {
            const HEAD: Option<u32> = None;
            fn dispatch(&self, r: &Recv<'_, impl Source>, packet: Package<'_>) -> bool {
                let delivered = Callbacks.dispatch(r, packet);
                r.socket.edit(|s| s.removed = true);
                self.0.set(Protocol::EMPTY);
                delivered
            }
            fn paused(&self) -> bool {
                false
            }
        }
        let (mut socket, _peer, _reader, mut protocol, mut buffer) = stream(b"a\n");
        protocol.package_eof[0] = b'\n';
        protocol.package_eof_len = 1;
        protocol.split_by_eof = true;
        let owner = std::cell::Cell::new(protocol);
        let socket = Socket::new(&mut socket);
        let release = Release(&owner);
        assert_eq!(
            receive(socket, &owner, &mut buffer, Mode::Eof, release, None),
            Status::Ok
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\n".to_vec()]));
        assert_eq!(buffer.len(), 0);
        buffer.dispose();
    }

    #[test]
    fn split_stops_when_a_callback_defers_close() {
        fn close(p: *const Protocol, s: Socket<'_>, packet: Package<'_>) -> bool {
            s.edit(SocketFields::defer_close);
            record(p, s, packet)
        }
        let (mut socket, _peer, _reader, mut protocol, mut buffer) = stream(b"a\nb\n");
        protocol.package_eof[0] = b'\n';
        protocol.package_eof_len = 1;
        protocol.split_by_eof = true;
        protocol.on_package = Some(close);
        let owner = std::cell::Cell::new(protocol);
        assert_eq!(
            client_recv::<false>(&owner, Socket::new(&mut socket), &mut buffer),
            -1
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\n".to_vec()]));
        buffer.dispose();
    }

    #[test]
    fn eof_protocol_splits_and_keeps_the_rest() {
        let (mut socket, peer, reader, mut protocol, mut buffer) = stream(b"ab\r\ncd\r\ne");
        protocol.package_eof[..2].copy_from_slice(b"\r\n");
        protocol.package_eof_len = 2;
        protocol.split_by_eof = true;
        let protocol = std::cell::Cell::new(protocol);
        buffer.extend(64);
        let status = client_recv::<false>(&protocol, Socket::new(&mut socket), &mut buffer);
        assert_eq!(status, 0);
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"ab\r\n".to_vec(), b"cd\r\n".to_vec()]));
        assert_eq!(buffer.len(), 1);
        buffer.dispose();
        drop(peer);
        drop(reader);
    }

    // core-tests/src/protocol/base.cpp's protocol.swap_byte_order, protocol.unpack and
    // protocol.hton64, with the same inputs and expected values. upstream's
    // swoole_swap_endian{16,32,64} are the integers' `swap_bytes`.

    /// `createBinaryData`: the value's native bytes at the front of an 8-byte buffer.
    fn data(bytes: &[u8]) -> [u8; 8] {
        let mut buffer = [0; 8];
        buffer[..bytes.len()].copy_from_slice(bytes);
        buffer
    }

    #[test]
    fn queued_close_stops_dispatch_and_leaves_writes_registered() {
        use swoole_rs_corebase::reactor::Events;

        #[derive(Clone, Copy)]
        struct Server<'a>(&'a std::cell::Cell<Protocol>);
        impl Source for Server<'_> {
            fn protocol(self) -> Protocol {
                self.0.get()
            }
            fn address(self) -> *const Protocol {
                self.0.as_ptr()
            }
            fn length_owner(self) -> Option<std::rc::Rc<dyn core::any::Any>> {
                None
            }
            fn is_live(self, socket: Socket<'_>) -> bool {
                socket.read(|s| s.registered_for(Events::READ))
            }
        }
        fn queue_close(p: *const Protocol, s: Socket<'_>, packet: Package<'_>) -> bool {
            s.edit(|fields| fields.events = Events::WRITE);
            record(p, s, packet)
        }

        let (mut socket, _peer, _reader, mut protocol, mut buffer) = stream(b"a\nb\n");
        protocol.package_eof[0] = b'\n';
        protocol.package_eof_len = 1;
        protocol.split_by_eof = true;
        protocol.on_package = Some(queue_close);
        let owner = std::cell::Cell::new(protocol);
        let socket = Socket::new(&mut socket);
        socket.edit(|s| s.events = Events::READ);
        assert_eq!(
            receive(
                socket,
                Server(&owner),
                &mut buffer,
                Mode::Eof,
                Callbacks,
                None
            ),
            Status::Ok
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\n".to_vec()]));
        assert_eq!(buffer.len(), 0);
        assert_eq!(socket.read(|s| s.events), Events::WRITE);
        assert!(!socket.read(|s| s.skip_recv));
        buffer.dispose();
    }

    #[test]
    fn write_only_pause_keeps_buffered_frames_for_resume() {
        use swoole_rs_corebase::reactor::Events;
        struct Pause;
        impl Packages for Pause {
            const HEAD: Option<u32> = None;
            fn dispatch(&self, r: &Recv<'_, impl Source>, package: Package<'_>) -> bool {
                r.socket.edit(|s| s.events = Events::WRITE);
                Callbacks.dispatch(r, package)
            }
            fn paused(&self) -> bool {
                true
            }
        }
        let (mut socket, _peer, _reader, mut protocol, mut buffer) = stream(b"a\nb\n");
        protocol.package_eof[0] = b'\n';
        protocol.package_eof_len = 1;
        protocol.split_by_eof = true;
        let protocol = std::cell::Cell::new(protocol);
        let socket = Socket::new(&mut socket);
        socket.edit(|s| s.events = Events::READ);
        assert_eq!(
            receive(socket, &protocol, &mut buffer, Mode::Eof, Pause, None),
            Status::Ok
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\n".to_vec()]));
        assert_eq!(buffer.view(), b"b\n");
        socket.edit(|s| s.events = Events::READ | Events::WRITE);
        assert_eq!(
            receive(socket, &protocol, &mut buffer, Mode::Eof, Callbacks, None),
            Status::Ok
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\n".to_vec(), b"b\n".to_vec()]));
        buffer.dispose();
    }

    #[test]
    fn eof_limit_is_checked_per_frame_before_dispatch() {
        let (mut socket, _peer, _reader, mut protocol, mut buffer) = stream(b"a\nabcd\n");
        protocol.package_eof[0] = b'\n';
        protocol.package_eof_len = 1;
        protocol.package_max_length = 4;
        protocol.split_by_eof = true;
        let protocol = std::cell::Cell::new(protocol);
        assert_eq!(
            client_recv::<false>(&protocol, Socket::new(&mut socket), &mut buffer),
            -1
        );
        PACKAGES.with_borrow(|p| assert_eq!(*p, [b"a\n".to_vec()]));
        buffer.dispose();
    }

    #[test]
    fn swap_byte_order() {
        assert_eq!(0x1234u16.swap_bytes(), 0x3412);
        assert_eq!(0x0001u16.swap_bytes(), 0x0100);
        assert_eq!(0x00FFu16.swap_bytes(), 0xFF00);
        assert_eq!(0xFF00u16.swap_bytes(), 0x00FF);
        assert_eq!(0xFFFFu16.swap_bytes(), 0xFFFF);

        assert_eq!(0x1234_5678u32.swap_bytes(), 0x7856_3412);
        assert_eq!(0x0000_0001u32.swap_bytes(), 0x0100_0000);
        assert_eq!(0x0000_FF00u32.swap_bytes(), 0x00FF_0000);
        assert_eq!(0xFF00_0000u32.swap_bytes(), 0x0000_00FF);
        assert_eq!(0xFFFF_FFFFu32.swap_bytes(), 0xFFFF_FFFF);

        let v = 0xABCDu16;
        assert_eq!(v.swap_bytes().swap_bytes(), v);
        let v = 0xABCD_EF01u32;
        assert_eq!(v.swap_bytes().swap_bytes(), v);

        let converted = 0x1122_3344_5566_7788u64.swap_bytes();
        assert_eq!(
            converted.to_ne_bytes(),
            [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]
        );
    }

    #[test]
    #[expect(clippy::cognitive_complexity, reason = "one upstream TEST, kept whole")]
    fn unpack_formats() {
        // 8-bit
        assert_eq!(swoole_unpack(b'c', &data(&(-42i8).to_ne_bytes())), -42);
        assert_eq!(swoole_unpack(b'C', &data(&200u8.to_ne_bytes())), 200);
        assert_eq!(
            swoole_unpack(b'c', &data(&i8::MIN.to_ne_bytes())),
            i8::MIN.into()
        );
        assert_eq!(
            swoole_unpack(b'c', &data(&i8::MAX.to_ne_bytes())),
            i8::MAX.into()
        );
        assert_eq!(
            swoole_unpack(b'C', &data(&u8::MAX.to_ne_bytes())),
            u8::MAX.into()
        );

        // 16-bit
        assert_eq!(
            swoole_unpack(b's', &data(&(-12345i16).to_ne_bytes())),
            -12345
        );
        assert_eq!(swoole_unpack(b'S', &data(&54321u16.to_ne_bytes())), 54321);
        let n_val = 0x1234u16;
        let n_be = n_val.rotate_left(8);
        assert_eq!(swoole_unpack(b'n', &data(&n_be.to_ne_bytes())), 0x1234);
        assert_eq!(swoole_unpack(b'v', &data(&0x1234u16.to_ne_bytes())), 0x1234);
        assert_eq!(
            swoole_unpack(b's', &data(&i16::MIN.to_ne_bytes())),
            i16::MIN.into()
        );
        assert_eq!(
            swoole_unpack(b's', &data(&i16::MAX.to_ne_bytes())),
            i16::MAX.into()
        );
        assert_eq!(
            swoole_unpack(b'S', &data(&u16::MAX.to_ne_bytes())),
            u16::MAX.into()
        );

        // 32-bit
        assert_eq!(
            swoole_unpack(b'l', &data(&(-123_456_789i32).to_ne_bytes())),
            -123_456_789
        );
        assert_eq!(
            swoole_unpack(b'L', &data(&3_000_000_000u32.to_ne_bytes())),
            3_000_000_000
        );
        let n_val = 0x1234_5678u32;
        let n_be = ((n_val & 0xFF) << 24)
            | ((n_val & 0xFF00) << 8)
            | ((n_val & 0x00FF_0000) >> 8)
            | ((n_val & 0xFF00_0000) >> 24);
        assert_eq!(swoole_unpack(b'N', &data(&n_be.to_ne_bytes())), 0x1234_5678);
        assert_eq!(
            swoole_unpack(b'V', &data(&0x1234_5678u32.to_ne_bytes())),
            0x1234_5678
        );
        assert_eq!(
            swoole_unpack(b'l', &data(&i32::MIN.to_ne_bytes())),
            i32::MIN.into()
        );
        assert_eq!(
            swoole_unpack(b'l', &data(&i32::MAX.to_ne_bytes())),
            i32::MAX.into()
        );
        assert_eq!(
            swoole_unpack(b'L', &data(&u32::MAX.to_ne_bytes())),
            u32::MAX.into()
        );

        // 64-bit
        assert_eq!(
            swoole_unpack(b'q', &data(&(-1_234_567_890_123_456_789i64).to_ne_bytes())),
            -1_234_567_890_123_456_789
        );
        assert_eq!(
            swoole_unpack(b'Q', &data(&10_234_567_890_123_456_789u64.to_ne_bytes())),
            10_234_567_890_123_456_789u64.c_cast::<i64>()
        );
        let j_be = 0x1234_5678_9ABC_DEF0u64.swap_bytes();
        assert_eq!(
            swoole_unpack(b'J', &data(&j_be.to_ne_bytes())),
            0x1234_5678_9ABC_DEF0
        );
        assert_eq!(
            swoole_unpack(b'P', &data(&0x1234_5678_9ABC_DEF0u64.to_ne_bytes())),
            0x1234_5678_9ABC_DEF0
        );
        assert_eq!(
            swoole_unpack(b'q', &data(&i64::MIN.to_ne_bytes())),
            i64::MIN
        );
        assert_eq!(
            swoole_unpack(b'q', &data(&i64::MAX.to_ne_bytes())),
            i64::MAX
        );
        assert_eq!(
            swoole_unpack(b'Q', &data(&u64::MAX.to_ne_bytes())),
            u64::MAX.c_cast::<i64>()
        );

        // Machine-dependent int
        assert_eq!(
            swoole_unpack(b'i', &data(&(-987_654_321i32).to_ne_bytes())),
            -987_654_321
        );
        assert_eq!(
            swoole_unpack(b'I', &data(&3_000_000_000u32.to_ne_bytes())),
            3_000_000_000
        );
        assert_eq!(
            swoole_unpack(b'i', &data(&i32::MIN.to_ne_bytes())),
            i32::MIN.into()
        );
        assert_eq!(
            swoole_unpack(b'i', &data(&i32::MAX.to_ne_bytes())),
            i32::MAX.into()
        );
        assert_eq!(
            swoole_unpack(b'I', &data(&u32::MAX.to_ne_bytes())),
            u32::MAX.into()
        );

        // Invalid format specifiers
        let zero = [0u8; 8];
        assert_eq!(swoole_unpack(b'x', &zero), -1);
        assert_eq!(swoole_unpack(b'?', &zero), -1);
        assert_eq!(swoole_unpack(b'Z', &zero), -1);

        // Endianness
        assert_eq!(swoole_unpack(b'n', &data(&[0x12, 0x34])), 0x1234);
        assert_eq!(swoole_unpack(b'v', &data(&[0x34, 0x12])), 0x1234);
        assert_eq!(
            swoole_unpack(b'N', &data(&[0x12, 0x34, 0x56, 0x78])),
            0x1234_5678
        );
        assert_eq!(
            swoole_unpack(b'V', &data(&[0x78, 0x56, 0x34, 0x12])),
            0x1234_5678
        );
        let be = [0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0];
        assert_eq!(swoole_unpack(b'J', &be), 0x1234_5678_9ABC_DEF0);
        let le = [0xF0, 0xDE, 0xBC, 0x9A, 0x78, 0x56, 0x34, 0x12];
        assert_eq!(swoole_unpack(b'P', &le), 0x1234_5678_9ABC_DEF0);

        // htons, htonl and swoole_hton64 into n, N and J
        assert_eq!(
            swoole_unpack(b'n', &data(&0x1234u16.to_be().to_ne_bytes())),
            0x1234
        );
        assert_eq!(
            swoole_unpack(b'N', &data(&0x1234_5678u32.to_be().to_ne_bytes())),
            0x1234_5678
        );
        let be64 = swoole_hton64(0x1234_5678_9ABC_DEF0);
        assert_eq!(
            swoole_unpack(b'J', &data(&be64.to_ne_bytes())),
            0x1234_5678_9ABC_DEF0
        );
    }

    #[test]
    fn hton64() {
        let val = 0x1122_3344_5566_7788u64;
        let converted = swoole_hton64(val);
        assert_eq!(
            converted.to_ne_bytes(),
            [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]
        );
        assert_eq!(swoole_ntoh64(converted), val);

        let min_converted = swoole_hton64(0);
        assert_eq!(min_converted.to_ne_bytes(), [0x00; 8]);
        assert_eq!(swoole_ntoh64(min_converted), 0);
        let max_converted = swoole_hton64(u64::MAX);
        assert_eq!(max_converted.to_ne_bytes(), [0xFF; 8]);
        assert_eq!(swoole_ntoh64(max_converted), u64::MAX);

        for pattern in [0xAAAA_AAAA_AAAA_AAAAu64, 0x5555_5555_5555_5555] {
            assert_eq!(swoole_ntoh64(swoole_hton64(pattern)), pattern);
        }
        for i in 0..8 {
            let single_byte = 0xFFu64 << (i * 8);
            assert_eq!(
                swoole_ntoh64(swoole_hton64(single_byte)),
                single_byte,
                "Failed for byte position {i}"
            );
        }

        for _ in 0..100 {
            let random_val = swoole_rs_corebase::swoole_random_int();
            assert_eq!(
                swoole_ntoh64(swoole_hton64(random_val)),
                random_val,
                "Failed for random value: 0x{random_val:x}"
            );
        }

        let converted = swoole_hton64(0x0102_0304_0506_0708);
        assert_eq!(converted.to_ne_bytes(), [1, 2, 3, 4, 5, 6, 7, 8]);

        for _ in 0..100 {
            let val = swoole_rs_corebase::swoole_random_int();
            assert_eq!(
                swoole_ntoh64(swoole_hton64(val)),
                val,
                "hton64->ntoh64 failed for 0x{val:x}"
            );
            assert_eq!(
                swoole_hton64(swoole_ntoh64(val)),
                val,
                "ntoh64->hton64 failed for 0x{val:x}"
            );
        }
    }
}
