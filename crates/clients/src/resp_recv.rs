//! `swoole::redis::recv_packet`: reads a connection until a whole RESP command is
//! buffered, then hands it to `onPackage`. [`recv_packet`] is the loop over a
//! [`RespConnection`], which crates/ports runs over the server's own records.
use swoole_rs_corebase::log;
pub use swoole_rs_protocols::RespRequest;
use swoole_rs_protocols::{RespAction, resp_extend_size, resp_receive};

pub const ORIGIN: &core::ffi::CStr = c"redis::recv_packet";

/// What [`RespConnection::recv`] read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Received {
    /// That many bytes, which joined the content; 0 is the peer's close.
    Bytes(usize),
    /// The connection closes.
    Closed,
    /// The read ends with the connection open: it would block, or logged an error.
    Done,
}

/// The socket, receive buffer and request state one `recv_packet` works over. Each
/// method borrows them only for its own call, since `dispatch` may free them.
pub trait RespConnection {
    /// `socket->recv` into the buffer's free tail, with upstream's read-error
    /// handling and warning.
    fn recv(&mut self) -> Received;
    /// The buffer's content, its allocation size, and the request state.
    fn view(&mut self) -> (&[u8], usize, &mut RespRequest);
    /// `buffer->offset = offset`.
    fn set_offset(&mut self, offset: i64);
    /// `buffer->extend(size)`, unless the connection's memory budget refuses it (and
    /// logs why): whether it grew.
    fn extend(&mut self, size: usize) -> bool;
    /// `protocol->onPackage` of the whole content.
    fn dispatch(&mut self) -> Dispatched;
    /// `buffer->clear()`, after a dispatch.
    fn clear(&mut self);
}

/// What [`RespConnection::dispatch`] left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatched {
    /// The socket is still the connection's.
    Kept,
    /// The socket was removed meanwhile.
    Removed,
    /// `onPackage` failed, or there is none.
    Failed,
}

/// `redis::recv_packet`'s loop: receives until the request state sees a whole
/// command or must wait, growing the buffer up to `maximum`. `page` is
/// `swoole_pagesize()`. Whether the connection stays open (upstream's `SW_OK`).
pub fn recv_packet(c: &mut impl RespConnection, maximum: u32, page: usize) -> bool {
    let maximum = maximum as usize;
    loop {
        match c.recv() {
            Received::Bytes(0) | Received::Closed => return false,
            Received::Done => return true,
            Received::Bytes(_) => {}
        }
        let (length, size, (action, set_offset)) = {
            let (bytes, size, state) = c.view();
            let decision = resp_receive(bytes, size, maximum, state);
            (bytes.len(), size, decision)
        };
        if set_offset {
            c.set_offset(i64::try_from(length).unwrap_or(i64::MAX));
        }
        match action {
            RespAction::ReadAgain => {
                let grown = resp_extend_size(length, size, maximum, page);
                // Past the connection's memory budget it closes, as past `maximum`.
                if grown != 0 && !c.extend(grown) {
                    return false;
                }
            }
            RespAction::Wait => return true,
            RespAction::Dispatch => {
                match c.dispatch() {
                    Dispatched::Failed => return false,
                    Dispatched::Removed => return true,
                    Dispatched::Kept => {}
                }
                c.clear();
                *c.view().2 = RespRequest::default();
                return true;
            }
            RespAction::TooBig => {
                log::warning(
                    ORIGIN,
                    format_args!("Package is too big. package_length={length}"),
                );
                return false;
            }
            RespAction::Malformed => {
                log::warning(ORIGIN, format_args!("redis protocol error"));
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::disallowed_types,
        reason = "a scripted socket's reads; tools/budget.py doesn't count test code"
    )]
    use super::*;
    use std::collections::VecDeque;

    /// A scripted socket, its receive buffer of `size` bytes and the request state.
    struct Script {
        reads: VecDeque<Vec<u8>>,
        content: Vec<u8>,
        size: usize,
        offset: i64,
        request: RespRequest,
        packages: Vec<Vec<u8>>,
        /// The most the connection's memory budget lets the buffer grow to.
        budget: usize,
    }

    impl RespConnection for Script {
        fn recv(&mut self) -> Received {
            let Some(mut chunk) = self.reads.pop_front() else {
                return Received::Done;
            };
            let room = self.size - self.content.len();
            if chunk.len() > room {
                self.reads.push_front(chunk.split_off(room));
            }
            self.content.extend_from_slice(&chunk);
            Received::Bytes(chunk.len())
        }

        fn view(&mut self) -> (&[u8], usize, &mut RespRequest) {
            (&self.content, self.size, &mut self.request)
        }

        fn set_offset(&mut self, offset: i64) {
            self.offset = offset;
        }

        fn extend(&mut self, size: usize) -> bool {
            if size > self.budget {
                return false;
            }
            self.size = size;
            true
        }

        fn dispatch(&mut self) -> Dispatched {
            self.packages.push(self.content.clone());
            Dispatched::Kept
        }

        fn clear(&mut self) {
            self.content.clear();
            self.offset = 0;
        }
    }

    fn run(reads: &[&[u8]], size: usize, maximum: u32) -> (Vec<bool>, Script) {
        run_within(reads, size, maximum, usize::MAX)
    }

    fn run_within(
        reads: &[&[u8]],
        size: usize,
        maximum: u32,
        budget: usize,
    ) -> (Vec<bool>, Script) {
        let mut script = Script {
            budget,
            reads: reads.iter().map(|r| r.to_vec()).collect(),
            content: Vec::new(),
            size,
            offset: 0,
            request: RespRequest::default(),
            packages: Vec::new(),
        };
        let mut results = Vec::new();
        while !script.reads.is_empty() && results.last() != Some(&false) {
            results.push(recv_packet(&mut script, maximum, 4096));
        }
        (results, script)
    }

    #[test]
    fn a_command_split_across_reads_dispatches_whole() {
        // A read that ends mid-line reads on in the same call.
        let (results, script) = run(&[b"*2\r\n$3\r\nGE", b"T\r\n$1\r\nk\r\n"], 64, 1024);
        assert_eq!(results, [true]);
        assert_eq!(
            script.packages,
            [b"*2\r\n$3\r\nGET\r\n$1\r\nk\r\n".to_vec()]
        );
        assert_eq!((script.content.len(), script.offset), (0, 0));
    }

    #[test]
    fn a_full_buffer_grows_and_an_oversized_command_fails() {
        let command = b"*1\r\n$40\r\n0123456789012345678901234567890123456789\r\n";
        let (results, script) = run(&[command], 16, 1024);
        assert_eq!(results, [true]);
        assert_eq!(script.packages, [command.to_vec()]);
        let (results, _) = run(&[command], 16, 32);
        assert_eq!(results, [false]);
        let (results, script) = run_within(&[command], 16, 1024, 32);
        assert_eq!(
            results,
            [false],
            "under the package limit, past the budget: closed"
        );
        assert_eq!(script.packages, Vec::<Vec<u8>>::new(), "nothing dispatched");
        let (results, _) = run(&[b"?bad\r\n"], 16, 32);
        assert_eq!(results, [true]);
        let (results, _) = run(&[b"*bad\r\n"], 16, 32);
        assert_eq!(results, [false]);
    }
}
