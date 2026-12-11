//! `swoole::redis::recv_packet`: reads a connection until a whole RESP command is
//! buffered, then hands it to `onPackage`. [`recv_packet`] is the loop over a
//! [`RespConnection`], which crates/ports runs over the server's own records.
use swoole_rs_corebase::log;
use swoole_rs_protocols::{RespFrame, resp_extend_size, resp_frame};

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

/// The connection owns its receive buffer across dispatch, even when a
/// callback removes the socket from the reactor.
pub trait RespConnection {
    fn recv(&mut self) -> Received;
    fn view(&self) -> (&[u8], usize);
    fn extend(&mut self, size: usize) -> bool;
    fn dispatch(&mut self, frame: std::ops::Range<usize>) -> Dispatched;
    fn reduce(&mut self, consumed: usize);
    fn resume_buffered(&mut self) -> bool {
        false
    }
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

/// Dispatch each complete request and compact the incomplete tail once per read.
pub fn recv_packet(c: &mut impl RespConnection, maximum: u32, page: usize) -> bool {
    let maximum = maximum as usize;
    let mut buffered = c.resume_buffered();
    loop {
        if !buffered {
            let (bytes, size) = c.view();
            if bytes.len() == size {
                let grown = resp_extend_size(bytes.len(), size, maximum, page);
                if grown == 0 || !c.extend(grown) {
                    return false;
                }
            }
            match c.recv() {
                Received::Bytes(0) | Received::Closed => return false,
                Received::Done => return true,
                Received::Bytes(_) => {}
            }
        }
        buffered = false;
        let mut consumed = 0;
        while let Some(rest) = c.view().0.get(consumed..)
            && !rest.is_empty()
        {
            let length = match resp_frame(rest, maximum) {
                RespFrame::Incomplete => break,
                RespFrame::Invalid => {
                    log::warning(
                        ORIGIN,
                        format_args!("redis protocol error or package too big"),
                    );
                    return false;
                }
                RespFrame::Complete(length) => length,
            };
            let start = consumed;
            consumed += length;
            match c.dispatch(start..consumed) {
                Dispatched::Failed => return false,
                Dispatched::Removed => {
                    c.reduce(consumed);
                    return true;
                }
                Dispatched::Kept => {}
            }
        }
        c.reduce(consumed);
        if c.view().0.is_empty() {
            return true;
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

        fn view(&self) -> (&[u8], usize) {
            (&self.content, self.size)
        }

        fn extend(&mut self, size: usize) -> bool {
            if size > self.budget {
                return false;
            }
            self.size = size;
            true
        }

        fn dispatch(&mut self, frame: std::ops::Range<usize>) -> Dispatched {
            let Some(payload) = self.content.get(frame) else {
                return Dispatched::Failed;
            };
            self.packages.push(payload.to_vec());
            Dispatched::Kept
        }

        fn reduce(&mut self, consumed: usize) {
            self.content.drain(..consumed);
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
        assert_eq!(results, [false]);
        let (results, _) = run(&[b"*bad\r\n"], 16, 32);
        assert_eq!(results, [false]);
    }
}
