// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/protocol/base.cc (Swoole contributors).
//! Port-specific packet dispatch and pause state.
use core::ffi::{CStr, c_int};
use core::sync::atomic::Ordering;
use swoole_rs_clients::framing_recv::Source;
use swoole_rs_clients::protocol::{Package, Protocol};
use swoole_rs_corebase::DataHead;
use swoole_rs_corebase::reactor::Socket;
use swoole_rs_server::port_config::PortConfig;

pub use swoole_rs_clients::framing_recv::{default_length_func, swoole_hton64, swoole_ntoh64};

/// The port whose current protocol and optional PHP callable measure each packet,
/// and the connection whose memory budget a growth asks.
#[derive(Clone, Copy)]
pub(crate) struct PortSource<'a>(
    pub(crate) &'a PortConfig,
    pub(crate) swoole_rs_server::Connection<'a>,
    pub(crate) core::ffi::c_long,
);

impl Source for PortSource<'_> {
    fn is_live(self, socket: Socket<'_>) -> bool {
        self.1.read_callback_live(self.2, socket)
    }
    fn protocol(self) -> Protocol {
        self.0.protocol.get()
    }
    fn address(self) -> *const Protocol {
        self.0.protocol.as_ptr()
    }
    fn length_owner(self) -> Option<std::rc::Rc<dyn core::any::Any>> {
        self.0.length_owner()
    }
    fn admits_growth(self, socket: Socket<'_>, size: usize) -> bool {
        admits_growth(
            self.0,
            self.1,
            socket,
            Growth::Recv(size),
            c"Protocol::recv",
        )
    }
}

/// What a read grows, which its connection's budget admits first (#5704).
#[derive(Clone, Copy)]
pub(crate) enum Growth {
    /// The receive buffer, to this many bytes.
    Recv(usize),
    /// The HTTP request (its body or multipart state), to this footprint.
    Request(usize),
}

/// Whether `conn`'s read may make `growth`, beside everything else its `socket`
/// holds and its bytes pending in workers: within the port's `connection_max_memory`
/// (#5704). An admitted size is what it holds from now on; a refusal is logged from
/// `origin`. Only a growth asks, never a read.
#[inline(never)]
pub(crate) fn admits_growth(
    port: &PortConfig,
    conn: swoole_rs_server::Connection<'_>,
    socket: Socket<'_>,
    growth: Growth,
    origin: &CStr,
) -> bool {
    let budget = port.budget();
    let pending = conn.pending_bytes();
    let (admitted, what, size) = socket.edit(|s| match growth {
        Growth::Recv(size) => (
            s.admit_recv_growth(budget, pending, size),
            "receive buffer",
            size,
        ),
        Growth::Request(size) => (s.admit_request(budget, pending, size), "HTTP request", size),
    });
    if admitted {
        return true;
    }
    let (fd, session, limit) = (socket.fd(), conn.session_id(), budget.limit());
    swoole_rs_corebase::log::error_log(
        swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING,
        swoole_rs_error::ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE as c_int,
        origin,
        format_args!(
            "connection#{fd} (session#{session}) {what} of {size} bytes exceeds \
             connection_max_memory({limit})"
        ),
    );
    false
}

/// `package` as the payload a dispatch with the head `info` sends: none (a null one)
/// when the package is.
pub(crate) fn send_data<'a>(
    package: &'a mut Package<'_>,
    info: DataHead,
) -> swoole_rs_server::SendData<'a> {
    use swoole_rs_server::SendData;
    if package.as_ptr().is_null() {
        SendData::empty(info)
    } else {
        SendData::new(info, package.bytes())
    }
}

/// A session out of the reactor whose connection no one is closing: `pause` took its
/// socket out to stop reading.
pub(crate) fn paused(conn: swoole_rs_server::Connection<'_>) -> bool {
    conn.is_active()
        && conn.closed().load(Ordering::Relaxed) == 0
        && !(conn.closing()
            || conn.close_actively()
            || conn.close_queued()
            || conn.close_reset()
            || conn.close_force()
            || conn.peer_closed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::Ordering::Relaxed;
    use swoole_rs_corebase::reactor::{SocketFields, SocketRecord};
    use swoole_rs_server::{Connection, ConnectionRecord};

    /// A request's growth is admitted beside the socket's own bytes and the bytes
    /// pending in workers, counted once as the request's footprint, and refused past
    /// the budget with nothing more held.
    #[test]
    fn request_growth_counts_beside_pending_bytes() {
        let mut record = SocketRecord::new();
        let socket = Socket::new(&mut record);
        let held = || socket.read(SocketFields::held_bytes);
        let slot = ConnectionRecord::default();
        let conn = Connection::from(&slot);
        let port = PortConfig::boxed(2 << 20);
        port.connection_max_memory.set(1000);
        let origin = c"test";
        let admits = |growth| admits_growth(&port, conn, socket, growth, origin);
        assert!(admits(Growth::Request(600)), "within the budget");
        assert_eq!(held(), 600, "the request's footprint counts");
        assert!(
            admits(Growth::Request(900)),
            "it grows in place, counted once"
        );
        assert_eq!(held(), 900);
        conn.recv_queued_bytes().store(200, Relaxed);
        assert!(
            !admits(Growth::Request(901)),
            "growing past 900 with 200 pending is over 1000"
        );
        assert!(admits(Growth::Request(900)), "staying put is no growth");
        assert!(
            admits(Growth::Request(800)),
            "a smaller footprint always fits"
        );
        assert_eq!(held(), 800, "and is what it holds");
        assert!(
            !admits(Growth::Request(900)),
            "growing back to 900 with 200 pending is over again"
        );
        assert!(!admits(Growth::Recv(200)), "and leave no room to receive");
        assert_eq!(held(), 800, "nothing past the budget is held");
        conn.recv_queued_bytes().store(0, Relaxed);
        socket.edit(SocketFields::release_request);
        assert!(admits(Growth::Recv(1000)), "released, the room is back");
    }
}
