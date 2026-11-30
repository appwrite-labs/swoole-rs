// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/protocol/base.cc (Swoole contributors).
//! Port-specific packet dispatch and pause state.
use core::ffi::{CStr, c_int, c_long};
use core::sync::atomic::Ordering;
use swoole_rs_clients::framing_recv::Source;
use swoole_rs_clients::protocol::{Package, Protocol};
use swoole_rs_corebase::DataHead;
use swoole_rs_corebase::reactor::{Socket, SocketFields};
use swoole_rs_server::port_config::PortConfig;

pub use swoole_rs_clients::framing_recv::{default_length_func, swoole_hton64, swoole_ntoh64};

/// The port whose current protocol and optional PHP callable measure each packet,
/// and the connection whose memory budget a growth asks.
#[derive(Clone, Copy)]
pub(crate) struct PortSource<'a>(
    pub(crate) &'a PortConfig,
    pub(crate) swoole_rs_server::Connection<'a>,
);

impl Source for PortSource<'_> {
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
            self.1.session_id(),
            socket,
            0,
            size,
            c"Protocol::recv",
        )
    }
}

/// Whether a receive buffer of `session`'s connection may grow to `size` bytes beside
/// the output its `socket` holds and `beside` more the read holds out of it: within
/// the port's `connection_max_memory` (#5704). An admitted growth is what the read
/// holds out of the socket from now on; a refusal is logged from `origin`.
/// Only a growth asks, never a read.
#[inline(never)]
pub(crate) fn admits_growth(
    port: &PortConfig,
    session: c_long,
    socket: Socket<'_>,
    beside: usize,
    size: usize,
    origin: &CStr,
) -> bool {
    let budget = port.budget();
    let held = socket.read(SocketFields::held_output) + beside;
    if budget.admits(held, size) {
        socket.edit(|s| s.lend_recv(beside + size));
        return true;
    }
    let (fd, limit) = (socket.fd(), budget.limit());
    swoole_rs_corebase::log::error_log(
        swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING,
        swoole_rs_error::ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE as c_int,
        origin,
        format_args!(
            "connection#{fd} (session#{session}) receive buffer of {size} bytes exceeds \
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
