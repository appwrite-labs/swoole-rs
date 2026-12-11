//! `swoole::redis::recv_packet`, the redis port's read: crates/clients'
//! [`recv_packet`] loop over the connection's own records.
use swoole_rs_clients::resp_recv::{Dispatched, ORIGIN, Received, RespConnection};
use swoole_rs_corebase::buffer::string::StringBuffer;
use swoole_rs_corebase::reactor::{Caught, Socket, SocketFields};
use swoole_rs_corebase::{DataHead, log};
use swoole_rs_server::SendData;

/// The connection's socket, receive buffer, and where a whole
/// command goes. The read owns the buffer throughout dispatch.
struct Connection<'a, D, A> {
    socket: Socket<'a>,
    buffer: &'a mut StringBuffer,
    maximum: usize,
    dispatch: D,
    /// Whether the connection's memory budget lets the buffer grow to a size.
    admits: A,
}

impl<D: FnMut(SendData<'_>) -> Dispatched, A: Fn(usize) -> bool> RespConnection
    for Connection<'_, D, A>
{
    fn recv(&mut self) -> Received {
        let socket = self.socket;
        let remaining = self.maximum.saturating_sub(self.buffer.len());
        if remaining == 0 {
            return Received::Closed;
        }
        if let Some(received) = self.buffer.fill_within(remaining, |spare| {
            swoole_rs_corebase::tls::upstream::recv_spare(socket, spare, 0)
        }) {
            return Received::Bytes(received);
        }
        let error = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        match socket.catch_error(error) {
            Caught::Error => {
                log::sys_warning(
                    ORIGIN,
                    format_args!("recv from socket#{} failed", self.socket.fd()),
                );
                Received::Done
            }
            Caught::Close => Received::Closed,
            Caught::Wait | Caught::Invalid | Caught::ReduceSize => Received::Done,
        }
    }

    fn view(&self) -> (&[u8], usize) {
        (self.buffer.view(), self.buffer.size().min(self.maximum))
    }

    fn resume_buffered(&mut self) -> bool {
        self.socket.edit(|socket| {
            let flags = socket.framing_entry_flags(|| false);
            socket.clear_recv_skip();
            flags & swoole_rs_framing::recv::FLAG_SKIP != 0
        })
    }

    fn extend(&mut self, size: usize) -> bool {
        if !(self.admits)(size) {
            return false;
        }
        self.buffer.extend(size);
        true
    }

    fn dispatch(&mut self, frame: std::ops::Range<usize>) -> Dispatched {
        let end = frame.end;
        let Some(data) = self.buffer.view().get(frame) else {
            return Dispatched::Failed;
        };
        let status = (self.dispatch)(SendData::new(DataHead::default(), data));
        if status == Dispatched::Failed {
            return status;
        }
        if status == Dispatched::Removed || self.socket.read(SocketFields::has_left_reactor) {
            if end < self.buffer.len() {
                self.socket.edit(SocketFields::skip_next_recv);
            }
            return Dispatched::Removed;
        }
        Dispatched::Kept
    }

    fn reduce(&mut self, consumed: usize) {
        self.buffer
            .reduce(i64::try_from(consumed).unwrap_or(i64::MAX));
    }
}

/// `int redis::recv_packet(Protocol *, Connection *, String *)` over the connection's
/// `socket`, up to the protocol's `max_length`, each whole command to
/// `dispatch` (the port's `onPackage`, which `init_protocol` set to
/// `Server::dispatch_task`'s), the buffer growing only as far as `admits` lets it:
/// whether the connection stays open.
pub(crate) fn recv_packet<'a>(
    max_length: u32,
    socket: Socket<'a>,
    buffer: &'a mut StringBuffer,
    dispatch: impl FnMut(SendData<'_>) -> Dispatched,
    admits: impl Fn(usize) -> bool,
) -> bool {
    let mut connection = Connection {
        socket,
        buffer,
        maximum: max_length as usize,
        dispatch,
        admits,
    };
    let page = swoole_rs_corebase::swr_v1_core_pagesize() as usize;
    swoole_rs_clients::resp_recv::recv_packet(&mut connection, max_length, page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    use swoole_rs_clients::protocol::Protocol;
    use swoole_rs_corebase::reactor::SocketRecord;

    #[test]
    fn paused_pipeline_resumes_before_reading_again() {
        let command = b"*1\r\n$4\r\nPING\r\n";
        let (mut peer, reader) = UnixStream::pair().unwrap();
        peer.write_all(&command.repeat(2)).unwrap();
        peer.shutdown(std::net::Shutdown::Write).unwrap();
        let mut record = SocketRecord::new();
        record.fd = reader.as_raw_fd();
        record.socket_type = 5;
        let socket = Socket::new(&mut record);
        let mut buffer = StringBuffer::EMPTY;
        buffer.alloc(128, None);
        let mut packages = 0;
        for status in [Dispatched::Removed, Dispatched::Kept] {
            assert!(recv_packet(
                128,
                socket,
                &mut buffer,
                |packet| {
                    assert_eq!(packet.payload(), command);
                    packages += 1;
                    status
                },
                |_| true
            ));
        }
        assert_eq!(packages, 2);
        assert!(buffer.is_empty());
        buffer.dispose();
    }

    #[test]
    fn package_limit_bounds_each_socket_read() {
        let command = b"*1\r\n$4\r\nPING\r\n";
        let (mut peer, reader) = UnixStream::pair().unwrap();
        peer.write_all(&command.repeat(2)).unwrap();
        peer.shutdown(std::net::Shutdown::Write).unwrap();

        let mut socket = SocketRecord::new();
        socket.fd = reader.as_raw_fd();
        socket.socket_type = 5;
        let socket = Socket::new(&mut socket);
        let mut buffer = StringBuffer::EMPTY;
        buffer.alloc(4096, None);
        let mut packages = 0;
        for _ in 0..2 {
            assert!(recv_packet(
                u32::try_from(command.len()).unwrap(),
                socket,
                &mut buffer,
                |packet| {
                    assert_eq!(packet.payload(), command);
                    packages += 1;
                    Dispatched::Kept
                },
                |_| true,
            ));
        }
        buffer.dispose();
        assert_eq!(packages, 2);
    }

    /// `core-tests/src/protocol/redis.cpp`, `TEST(redis, recv_packet_with_partially_filled_buffer)`.
    #[test]
    fn recv_packet_with_partially_filled_buffer() {
        let (mut peer, reader) = UnixStream::pair().unwrap();
        assert_eq!(peer.write(b"*").unwrap(), 1);
        peer.shutdown(std::net::Shutdown::Write).unwrap();

        let mut socket = SocketRecord::new();
        socket.fd = reader.as_raw_fd();
        socket.socket_type = 5; // SW_SOCK_UNIX_STREAM
        let handle = Socket::new(&mut socket);
        let mut protocol = Protocol::EMPTY;
        protocol.package_max_length = 65536 * 2;
        let mut buffer = StringBuffer::EMPTY;
        buffer.alloc(65536, None);
        let buffer_size = buffer.size();

        let max_length = protocol.package_max_length;
        let dispatch = |_: SendData<'_>| unreachable!("a partial command");
        assert!(!recv_packet(
            max_length,
            handle,
            &mut buffer,
            dispatch,
            |_| true
        ));
        assert_eq!(buffer.len(), 1);
        assert_eq!(buffer.size(), buffer_size);

        buffer.dispose();
    }

    #[test]
    fn growth_past_the_connection_budget_closes() {
        let command = [&b"*1\r\n$300\r\n"[..], &[b'v'; 300], b"\r\n"].concat();
        let attempt = |queued: usize| {
            let (mut peer, reader) = UnixStream::pair().unwrap();
            peer.write_all(&command).unwrap();
            let mut record = SocketRecord::new();
            record.fd = reader.as_raw_fd();
            record.socket_type = 5;
            let socket = Socket::new(&mut record);
            socket.edit(|s| s.open_output_queue(0));
            if queued > 0 {
                socket.read(|s| s.queue_output(&vec![b'o'; queued]));
            }
            let port = swoole_rs_server::port_config::PortConfig::boxed(2 << 20);
            // Room for the buffer grown to the 512-byte package limit and 100 bytes of output.
            port.connection_max_memory.set(512 + 100);
            let mut buffer = StringBuffer::EMPTY;
            buffer.alloc(16, None);
            let mut packages = 0;
            let record = swoole_rs_server::ConnectionRecord::default();
            let conn = swoole_rs_server::Connection::from(&record);
            conn.set_session_id(1);
            let admits = |size| {
                let growth = crate::framing_recv::Growth::Recv(size);
                crate::framing_recv::admits_growth(
                    &port,
                    conn,
                    socket,
                    growth,
                    c"redis::recv_packet",
                )
            };
            let open = recv_packet(
                512,
                socket,
                &mut buffer,
                |_| {
                    packages += 1;
                    Dispatched::Kept
                },
                admits,
            );
            // What the read holds out of the socket is its buffer as last grown.
            let held = socket.read(SocketFields::held_bytes) - queued;
            buffer.dispose();
            socket.edit(|s| drop(s.take_output_queue()));
            (open, packages, held)
        };
        assert_eq!(
            attempt(0),
            (true, 1, 512),
            "the buffer grows within the budget, which counts it"
        );
        log::capture::install();
        // How far it grew before the refusal depends on the page size.
        let (open, packages, _) = attempt(101);
        assert_eq!(
            (open, packages),
            (false, 0),
            "each under its own limit, over the budget together: closed"
        );
        let logged = log::capture::logged();
        assert!(
            logged.iter().any(|(.., message)| message.contains(
                "(session#1) receive buffer of 512 bytes exceeds connection_max_memory(612)"
            )),
            "logged with the connection: {logged:?}"
        );
    }
}
