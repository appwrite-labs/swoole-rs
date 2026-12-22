// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 core-tests/src/coroutine/iouring.cpp (Swoole contributors).
//! Upstream's `core-tests/src/coroutine/iouring.cpp`, one function per TEST with the
//! same inputs and expected values, over the engine's test host: where a coroutine
//! would suspend, the host drives the ring until the request completes. Upstream's
//! second coroutine is a thread with its own ring. tests/modules/hooks/README.md maps
//! each TEST and records the calls that are not in the build.
use crate::uring::testing::{HOST, HTTP_REQUEST, TEST_HTTP_EXPECT, with_config, with_engine};
use crate::uring::{self, Config};
use std::ffi::{CStr, c_int, c_uint};
use std::io::Read;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};
use std::{mem, thread};
use swoole_rs_corebase::net_types::{AddressStorage, SocketAddress};
use swoole_rs_corebase::sys as os;

// Keep the original integer assertions at the test boundary.
fn status(result: std::io::Result<()>) -> c_int {
    result.map_or(-1, |()| 0)
}

// These GoogleTests close the fd after their assertions without checking close's result.
fn close_after_test(fd: c_int) {
    let _closed = uring::close_fd(&HOST, fd);
}

// The original tests use these sleeps to pace operations. The sleep tests assert their own results.
fn pause(seconds: f64) {
    let _slept = uring::sleep(&HOST, seconds);
}

const TEST_TMP_FILE: &CStr = c"/tmp/swoole_core_test_file";
const TEST_STR: &str = "hello world, hello swoole\n";
/// The size of the pin's `examples/test.jpg`, which the crate's tests cannot read.
const TEST_JPG_SIZE: usize = 218_787;
const SW_NUM_MILLION: i64 = 1_000_000;

// GoogleTest ran these one at a time: they share paths under /tmp, and `wait`
// collects any child of the process.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A child owned by one wait test. A timeout or a failed assertion must not
/// leave it for the next wait(-1) or waitpid(0) to collect.
struct WaitChild(libc::pid_t);

impl WaitChild {
    /// The child runs only async-signal-safe calls before _exit.
    fn spawn(child: impl FnOnce() -> c_int) -> Self {
        let pid = unsafe { libc::fork() };
        assert_ne!(pid, -1, "fork");
        if pid == 0 {
            let status = child();
            unsafe { libc::_exit(status) };
        }
        Self(pid)
    }

    fn sleeping(seconds: c_uint) -> Self {
        Self::spawn(|| {
            os::sleep(seconds);
            0
        })
    }

    fn exited(status: c_int, new_group: bool) -> Self {
        Self::spawn(|| {
            if new_group && unsafe { libc::setpgid(0, 0) } < 0 {
                return 99;
            }
            status
        })
    }

    /// Confirm group setup and exit without consuming the child's status.
    fn expect_waitable(&self, status: c_int) {
        let mut info = uring::ChildInfo::default();
        let rc = unsafe {
            libc::waitid(
                libc::P_PID,
                self.0.cast_unsigned(),
                std::ptr::from_mut(&mut info).cast(),
                libc::WEXITED | libc::WNOWAIT,
            )
        };
        assert_eq!(rc, 0);
        assert_eq!(info.child.status, status);
    }

    fn reap(&self, options: c_int) -> std::io::Result<Option<libc::pid_t>> {
        loop {
            match os::waitpid(self.0, None, options) {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }
}

impl Drop for WaitChild {
    fn drop(&mut self) {
        if matches!(self.reap(libc::WNOHANG), Ok(None)) {
            let _sent = os::kill(self.0, libc::SIGKILL);
            let _reaped = self.reap(0);
        }
    }
}

fn socklen<T>() -> libc::socklen_t {
    libc::socklen_t::try_from(mem::size_of::<T>()).unwrap()
}

/// `Address::assign(SW_SOCK_TCP, host, port, true)`: the name's first IPv4 address.
fn resolve(host: &str, port: u16) -> libc::sockaddr_in {
    let ip = (host, port)
        .to_socket_addrs()
        .unwrap()
        .find_map(|address| match address.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        })
        .unwrap();
    let mut addr: libc::sockaddr_in = unsafe { mem::zeroed() };
    addr.sin_family = libc::sa_family_t::try_from(libc::AF_INET).unwrap();
    addr.sin_port = port.to_be();
    addr.sin_addr.s_addr = u32::from_ne_bytes(ip.octets());
    addr
}

/// Upstream's `uring_create_server_socket`. `Iouring::socket` is not in the build, so
/// the socket is socket(2)'s; `Iouring::bind` and `listen` are bind(2) and listen(2).
fn uring_create_server_socket(
    actual_server_addr: &mut libc::sockaddr_in,
    actual_server_addr_len: &mut libc::socklen_t,
) -> c_int {
    unsafe {
        let server_sock = libc::socket(libc::AF_INET, libc::SOCK_STREAM | libc::SOCK_NONBLOCK, 0);
        assert!(server_sock > 0, "socket");

        let mut server_addr: libc::sockaddr_in = mem::zeroed();
        server_addr.sin_family = libc::sa_family_t::try_from(libc::AF_INET).unwrap();
        server_addr.sin_addr.s_addr = u32::from_ne_bytes([127, 0, 0, 1]);
        server_addr.sin_port = 0;

        let retval = libc::bind(
            server_sock,
            (&raw const server_addr).cast(),
            socklen::<libc::sockaddr_in>(),
        );
        assert_eq!(retval, 0, "bind");

        assert_eq!(libc::listen(server_sock, 128), 0, "listen");

        let retval = libc::getsockname(
            server_sock,
            std::ptr::from_mut(actual_server_addr).cast(),
            actual_server_addr_len,
        );
        assert_eq!(retval, 0, "getsockname");
        server_sock
    }
}

#[test]
fn create() {
    let _serial = serial();
    let config = Config {
        entries: 4,
        workers: 65_536,
        ..Config::default()
    };
    with_config(config, || {
        let fd = uring::open_file(&HOST, TEST_TMP_FILE, libc::O_CREAT, 0o666).unwrap_or(-1);
        assert!(fd >= 0, "open");
        assert_ne!(status(uring::close_fd(&HOST, fd)), -1, "close");
    });
}

#[test]
fn open_and_close() {
    let _serial = serial();
    with_engine(|| {
        let test_file = c"/tmp/file_1";
        let fd = uring::open_file(&HOST, test_file, libc::O_CREAT, 0o666).unwrap_or(-1);
        assert!(fd > 0, "open");

        assert_eq!(status(uring::close_fd(&HOST, fd)), 0, "close");

        assert_eq!(status(uring::unlink(&HOST, test_file)), 0, "unlink");
    });
}

#[test]
fn mkdir_and_rmdir() {
    let _serial = serial();
    with_engine(|| {
        let directory = c"/tmp/aaaa";

        assert_eq!(status(uring::mkdir(&HOST, directory, 0o755)), 0, "mkdir");

        assert_eq!(status(uring::rmdir(&HOST, directory)), 0, "rmdir");
    });
}

#[test]
fn write_and_read() {
    let _serial = serial();
    with_engine(|| unsafe {
        let test_file = c"/tmp/file_2";
        let fd =
            uring::open_file(&HOST, test_file, libc::O_CREAT | libc::O_RDWR, 0o666).unwrap_or(-1);
        assert!(fd > 0, "open");

        let data = b"aaaaaaaaaaaaaaaaaaaaaaa";
        let length = data.len();
        let result = uring::write(&HOST, fd, &data[..length], -1.0).map_or(-1, usize::cast_signed);
        assert!(result > 0, "write");
        assert_eq!(result, length.cast_signed(), "written");

        libc::lseek(fd, 0, libc::SEEK_SET);

        let mut buf = [0_u8; 128];
        let result = uring::read(&HOST, fd, &mut buf[..128], -1.0).map_or(-1, usize::cast_signed);
        assert!(result > 0, "read");
        assert_eq!(result, length.cast_signed(), "read back");
        assert_eq!(&buf[..length], data, "contents");

        assert_eq!(status(uring::close_fd(&HOST, fd)), 0, "close");

        assert_eq!(status(uring::unlink(&HOST, test_file)), 0, "unlink");
    });
}

#[test]
fn rename() {
    let _serial = serial();
    with_engine(|| {
        let oldpath = c"/tmp/file_2";
        let newpath = c"/tmp/file_3";
        let fd =
            uring::open_file(&HOST, oldpath, libc::O_CREAT | libc::O_RDWR, 0o666).unwrap_or(-1);
        assert!(fd > 0, "open");

        assert_eq!(status(uring::close_fd(&HOST, fd)), 0, "close");

        let result = status(uring::rename(&HOST, oldpath, newpath));
        assert_eq!(result, 0, "rename");

        assert_eq!(status(uring::unlink(&HOST, newpath)), 0, "unlink");
    });
}

#[test]
fn fstat_and_stat() {
    let _serial = serial();
    with_engine(|| unsafe {
        let mut statbuf: libc::stat = mem::zeroed();
        let fd = uring::open_file(&HOST, TEST_TMP_FILE, libc::O_CREAT | libc::O_RDWR, 0o666)
            .unwrap_or(-1);
        assert!(fd > 0, "open");

        let written =
            uring::write(&HOST, fd, TEST_STR.as_bytes(), -1.0).map_or(-1, usize::cast_signed);
        assert_eq!(written, TEST_STR.len().cast_signed(), "write");

        assert_eq!(status(uring::fstat(&HOST, fd, &mut statbuf)), 0, "fstat");
        assert!(statbuf.st_size > 0, "fstat size");

        assert_eq!(status(uring::close_fd(&HOST, fd)), 0, "close");

        statbuf = mem::zeroed();
        let result = status(uring::stat(&HOST, TEST_TMP_FILE, &mut statbuf));
        assert_eq!(result, 0, "stat");
        assert!(statbuf.st_size > 0, "stat size");
    });
}

#[test]
fn fsync_and_fdatasync() {
    let _serial = serial();
    with_engine(|| {
        let test_file = c"/tmp/file_2";
        let fd =
            uring::open_file(&HOST, test_file, libc::O_CREAT | libc::O_RDWR, 0o666).unwrap_or(-1);
        assert!(fd > 0, "open");

        let data = b"aaaaaaaaaaaaaaaaaaaaaaa";
        let length = data.len();
        let write_length =
            uring::write(&HOST, fd, &data[..length], -1.0).map_or(-1, usize::cast_signed);
        assert_eq!(write_length, length.cast_signed(), "write");

        assert_eq!(status(uring::fsync(&HOST, fd)), 0, "fsync");

        let write_length =
            uring::write(&HOST, fd, &data[..length], -1.0).map_or(-1, usize::cast_signed);
        assert_eq!(write_length, length.cast_signed(), "write");

        assert_eq!(status(uring::fdatasync(&HOST, fd)), 0, "fdatasync");

        assert_eq!(status(uring::close_fd(&HOST, fd)), 0, "close");

        assert_eq!(status(uring::unlink(&HOST, test_file)), 0, "unlink");
    });
}

#[test]
fn ftruncate() {
    let _serial = serial();
    with_engine(|| {
        let test_file = c"/tmp/file_3";
        let fd =
            uring::open_file(&HOST, test_file, libc::O_CREAT | libc::O_RDWR, 0o666).unwrap_or(-1);
        assert!(fd > 0, "open");

        let data = b"aaaaaaaaaaaaaaaaaaaaaaa";
        let length = data.len();
        let write_length =
            uring::write(&HOST, fd, &data[..length], -1.0).map_or(-1, usize::cast_signed);
        assert_eq!(write_length, length.cast_signed(), "write");

        assert_eq!(status(uring::ftruncate(&HOST, fd, 0)), 0, "ftruncate");
        close_after_test(fd);
    });
}

/// `connect` and `send_recv`: a GET to `TEST_HTTP_DOMAIN` over the ring, with the
/// stream calls (`write`/`read`) or the socket ones (`send`/`recv`).
fn http_get(socket_calls: bool) {
    let (port, origin) = crate::uring::testing::redirect_origin();
    with_engine(|| unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0);
        assert_ne!(fd, -1, "socket");

        let addr = resolve("localhost", port);

        let peer = SocketAddress {
            addr: AddressStorage { inet_v4: addr },
            len: socklen::<libc::sockaddr_in>(),
            kind: 0,
        };
        // Both upstream tests overwrite the connect result and assert the subsequent transfer.
        let _connected = uring::connect(&HOST, fd, &peer, -1.0);

        let req = HTTP_REQUEST;
        let rv = if socket_calls {
            uring::send(&HOST, fd, req.as_bytes(), 0, -1.0).map_or(-1, usize::cast_signed)
        } else {
            uring::write(&HOST, fd, req.as_bytes(), -1.0).map_or(-1, usize::cast_signed)
        };
        assert_eq!(rv, req.len().cast_signed(), "request sent");

        let mut buf = [0_u8; 4096];
        let rv = if socket_calls {
            uring::recv(&HOST, fd, &mut buf, 0, -1.0).map_or(-1, usize::cast_signed)
        } else {
            uring::read(&HOST, fd, &mut buf, -1.0).map_or(-1, usize::cast_signed)
        };
        assert!(rv > 100, "response");

        let response = String::from_utf8_lossy(&buf[..rv.unsigned_abs()]);
        assert!(response.contains(TEST_HTTP_EXPECT), "{response}");

        close_after_test(fd);
    });
    origin.join().unwrap();
}

#[test]
fn connect() {
    let _serial = serial();
    http_get(false);
}

#[test]
fn send_recv() {
    let _serial = serial();
    http_get(true);
}

#[test]
fn sendfile() {
    let _serial = serial();
    let path = std::env::temp_dir().join(format!("swr-uring-sendfile-{}.jpg", std::process::id()));
    std::fs::write(&path, vec![0xa5_u8; TEST_JPG_SIZE]).unwrap();
    let file = std::fs::File::open(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let file_fd = std::os::fd::AsRawFd::as_raw_fd(&file);

    let mut pairs = [0; 2];
    unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, pairs.as_mut_ptr()) };
    let out_fd = pairs[0];

    // Upstream's sending coroutine. Its read below is one read of the whole file, so
    // the file fits in the socket's buffers: the case reads once the send returns.
    let (sent_tx, sent) = mpsc::channel();
    thread::spawn(move || {
        with_engine(|| {
            let mut offset: libc::off_t = 0;
            let rv = uring::sendfile(
                &HOST,
                out_fd,
                file_fd,
                Some(&mut offset),
                TEST_JPG_SIZE,
                -1.0,
            )
            .map_or(-1, usize::cast_signed);
            sent_tx.send(rv).unwrap();
        });
    });
    let rv = sent.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(rv, TEST_JPG_SIZE.cast_signed(), "sendfile");

    with_engine(|| {
        let mut data = vec![0_u8; 250_000];
        let result = uring::read(&HOST, pairs[1], &mut data, -1.0).map_or(-1, usize::cast_signed);
        close_after_test(pairs[1]);
        assert_eq!(result, TEST_JPG_SIZE.cast_signed(), "read");
    });
    drop(file);
}

#[test]
fn sendfile_reports_partial_progress_on_timeout() {
    use std::io::{Seek, Write};
    use std::net::Shutdown;
    use std::os::fd::{AsRawFd, IntoRawFd};
    use std::os::unix::net::UnixStream;

    let _serial = serial();
    let path = std::env::temp_dir().join(format!("swr-uring-partial-{}", std::process::id()));
    let mut file = std::fs::File::create_new(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let payload = vec![b'x'; 96 * 1024];
    file.write_all(&payload).unwrap();

    with_engine(|| {
        for implicit in [false, true] {
            let (writer, reader) = UnixStream::pair().unwrap();
            writer.set_nonblocking(true).unwrap();
            reader.set_nonblocking(true).unwrap();
            swoole_rs_corebase::reactor::set_socket_buffer_size(
                writer.as_raw_fd(),
                false,
                true,
                4096,
            )
            .unwrap();
            file.rewind().unwrap();
            let mut offset = 0;
            let sent = uring::sendfile(
                &HOST,
                writer.as_raw_fd(),
                file.as_raw_fd(),
                (!implicit).then_some(&mut offset),
                payload.len(),
                0.1,
            )
            .unwrap();
            let error = uring::errno();
            assert!(sent > 0 && sent < payload.len());
            assert_eq!(error, libc::ETIMEDOUT);
            let position = usize::try_from(file.stream_position().unwrap()).unwrap();
            assert_eq!(position, if implicit { sent } else { 0 });
            assert_eq!(
                usize::try_from(offset).unwrap(),
                if implicit { 0 } else { sent }
            );

            writer.shutdown(Shutdown::Write).unwrap();
            let mut received = vec![0_u8; payload.len()];
            let mut used = 0;
            while used < received.len() {
                let tail = &mut received[used..];
                let n = uring::recv(&HOST, reader.as_raw_fd(), tail, 0, 1.0).unwrap();
                if n == 0 {
                    break;
                }
                used += n;
            }
            assert_eq!(used, sent);
            assert_eq!(received[..used], payload[..sent]);
            uring::close_fd(&HOST, reader.into_raw_fd()).unwrap();
        }
    });
}

#[test]
fn accept() {
    let _serial = serial();
    with_engine(|| unsafe {
        let mut actual_server_addr: libc::sockaddr_in = mem::zeroed();
        let mut actual_server_addr_len = socklen::<libc::sockaddr_in>();
        let server_sock =
            uring_create_server_socket(&mut actual_server_addr, &mut actual_server_addr_len);

        let mut client_addr = SocketAddress {
            len: socklen::<libc::sockaddr_in>(),
            ..SocketAddress::default()
        };

        let client = thread::spawn(move || {
            with_engine(|| {
                // Give the server time to start listening
                pause(0.01);

                let client_sock = libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0);
                assert!(client_sock > 0, "socket");

                let peer = SocketAddress {
                    addr: AddressStorage {
                        inet_v4: actual_server_addr,
                    },
                    len: actual_server_addr_len,
                    kind: 0,
                };
                let retval = uring::connect(&HOST, client_sock, &peer, -1.0).map_or(-1, |()| 0);
                assert_eq!(retval, 0, "connect");

                let test_message = b"test_data";
                let sent_bytes = uring::send(&HOST, client_sock, test_message, 0, -1.0)
                    .map_or(-1, usize::cast_signed);
                assert_eq!(sent_bytes, test_message.len().cast_signed(), "send");

                close_after_test(client_sock);
            });
        });

        let client_sock =
            uring::accept(&HOST, server_sock, &mut client_addr, 0, -1.0).unwrap_or(-1);
        assert!(client_sock > 0, "accept");

        let mut buffer = [0_u8; 256];
        let received_bytes = uring::recv(&HOST, client_sock, &mut buffer[..255], 0, -1.0)
            .map_or(-1, usize::cast_signed);
        assert!(received_bytes > 0, "recv");
        assert_eq!(
            CStr::from_bytes_until_nul(&buffer).unwrap(),
            c"test_data",
            "received"
        );

        close_after_test(client_sock);
        close_after_test(server_sock);
        client.join().unwrap();
    });
}

#[test]
fn sleep() {
    let _serial = serial();
    with_engine(|| {
        let begin = Instant::now();
        let ts = libc::timespec {
            tv_sec: 1,
            tv_nsec: 200 * SW_NUM_MILLION,
        };
        assert_eq!(
            uring::sleep_timespec(&HOST, ts).map_or(-1, |()| 0),
            0,
            "sleep(1, 200ms)"
        );
        assert!(begin.elapsed().as_secs_f64() >= 1.2, "slept 1.2s");

        let begin = Instant::now();
        let ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 300 * SW_NUM_MILLION,
        };
        assert_eq!(
            uring::sleep_timespec(&HOST, ts).map_or(-1, |()| 0),
            0,
            "sleep(0, 300ms)"
        );
        assert!(begin.elapsed().as_secs_f64() >= 0.3, "slept 0.3s");
    });
}

/// `Iouring::wait(stat_loc, timeout)`, which is `waitpid(-1, stat_loc, 0, timeout)`.
fn wait(status: &mut c_int, timeout: f64) -> libc::pid_t {
    uring::waitpid(&HOST, -1, Some(status), 0, timeout).unwrap_or(-1)
}

#[test]
fn wait_success() {
    let _serial = serial();
    let child = WaitChild::sleeping(1);
    let pid = child.0;

    with_engine(|| {
        let mut status = 0;
        assert_eq!(wait(&mut status, 5.0), pid, "waited");
        assert_eq!(status, 0, "status");
    });
}

#[test]
fn wait_timeout() {
    let _serial = serial();
    let child = WaitChild::sleeping(2000);
    let pid = child.0;

    with_engine(|| {
        let mut status = 0x9501;
        assert_eq!(wait(&mut status, 0.5), -1, "timed out");
        assert_eq!(uring::errno(), libc::ETIMEDOUT, "ETIMEDOUT");
        // After the timeout, the status will not be set.
        assert_eq!(status, 0x9501, "status untouched");
    });

    os::kill(pid, libc::SIGKILL).unwrap();
    assert_eq!(child.reap(0).unwrap(), Some(pid));
}

#[test]
fn waitpid() {
    let _serial = serial();
    let child = WaitChild::sleeping(2000);
    let pid = child.0;

    with_engine(|| {
        let mut status = 0;
        assert_eq!(
            uring::waitpid(&HOST, pid, Some(&mut status), libc::WNOHANG, -1.0).unwrap_or(-1),
            0,
            "WNOHANG"
        );
        assert_eq!(
            uring::waitpid(&HOST, pid, Some(&mut status), 0, 0.1).unwrap_or(-1),
            -1,
            "timed out"
        );
        assert_eq!(uring::errno(), libc::ETIMEDOUT, "ETIMEDOUT");

        os::kill(pid, libc::SIGKILL).unwrap();
        pause(0.3);
        assert_eq!(
            uring::waitpid(&HOST, pid, Some(&mut status), 0, 0.1).unwrap_or(-1),
            pid,
            "reaped"
        );
    });
}

/// Not an upstream TEST: `waitpid` with no status word (C's null `stat_loc`), on the
/// `WNOHANG` path and on the ring's blocking path, which must not write through it.
#[test]
fn waitpid_without_status() {
    let _serial = serial();
    let child = WaitChild::sleeping(2000);
    let pid = child.0;

    with_engine(|| {
        assert_eq!(
            uring::waitpid(&HOST, pid, None, libc::WNOHANG, -1.0).unwrap_or(-1),
            0,
            "WNOHANG"
        );

        os::kill(pid, libc::SIGKILL).unwrap();
        assert_eq!(
            uring::waitpid(&HOST, pid, None, 0, 1.0).unwrap_or(-1),
            pid,
            "reaped"
        );
    });
}

#[test]
fn waitpid_accepts_null_status() {
    let _serial = serial();
    let child = WaitChild::exited(17, false);
    with_engine(|| {
        assert_eq!(
            uring::waitpid(&HOST, child.0, None, 0, 2.0).unwrap(),
            child.0
        );
    });
}

fn check_waitpid_process_group(explicit: bool) {
    let _serial = serial();
    // An older waitable child in another group makes P_ALL observable.
    let unrelated = WaitChild::exited(11, true);
    unrelated.expect_waitable(11);
    let target = WaitChild::exited(23, explicit);
    let selector = if explicit {
        target.expect_waitable(23);
        -target.0
    } else {
        0
    };
    with_engine(|| {
        let mut status = 0;
        assert_eq!(
            uring::waitpid(&HOST, selector, Some(&mut status), 0, 2.0).unwrap(),
            target.0
        );
        assert!(libc::WIFEXITED(status));
        assert_eq!(libc::WEXITSTATUS(status), 23);
        assert_eq!(
            uring::waitpid(&HOST, unrelated.0, Some(&mut status), 0, 2.0).unwrap(),
            unrelated.0
        );
        assert_eq!(libc::WEXITSTATUS(status), 11);
    });
}

#[test]
fn waitpid_current_process_group() {
    check_waitpid_process_group(false);
}

#[test]
fn waitpid_explicit_process_group() {
    check_waitpid_process_group(true);
}

#[test]
fn waitpid_status_options_still_report_exit() {
    let _serial = serial();
    for options in [
        libc::WUNTRACED,
        libc::WCONTINUED,
        libc::WUNTRACED | libc::WCONTINUED,
    ] {
        let child = WaitChild::exited(23, false);
        with_engine(|| {
            let mut status = 0;
            assert_eq!(
                uring::waitpid(&HOST, child.0, Some(&mut status), options, 2.0).unwrap(),
                child.0
            );
            assert!(libc::WIFEXITED(status));
            assert_eq!(libc::WEXITSTATUS(status), 23);
        });
    }
}

#[test]
fn waitpid_stop_continue_and_exit() {
    use std::io::Write;
    use std::os::fd::AsRawFd;

    let _serial = serial();
    let (reader, mut writer) = std::io::pipe().unwrap();
    let child = WaitChild::spawn(|| {
        if os::close(writer.as_raw_fd()).is_err() || os::kill(os::getpid(), libc::SIGSTOP).is_err()
        {
            return 99;
        }
        // Do not exit until the parent has observed the continued event.
        loop {
            match os::read(reader.as_raw_fd(), &mut [0_u8]) {
                Some(1) => return 23,
                None if os::errno() == libc::EINTR => {}
                _ => return 99,
            }
        }
    });
    with_engine(|| {
        let mut status = 0;
        let pid = child.0;
        assert_eq!(
            uring::waitpid(&HOST, pid, Some(&mut status), libc::WUNTRACED, 2.0).unwrap(),
            pid
        );
        assert!(libc::WIFSTOPPED(status));
        assert_eq!(libc::WSTOPSIG(status), libc::SIGSTOP);
        os::kill(pid, libc::SIGCONT).unwrap();
        assert_eq!(
            uring::waitpid(&HOST, pid, Some(&mut status), libc::WCONTINUED, 2.0).unwrap(),
            pid
        );
        assert!(libc::WIFCONTINUED(status));
        writer.write_all(b"x").unwrap();
        assert_eq!(
            uring::waitpid(&HOST, pid, Some(&mut status), 0, 2.0).unwrap(),
            pid
        );
        assert!(libc::WIFEXITED(status));
        assert_eq!(libc::WEXITSTATUS(status), 23);
    });
}

#[test]
fn waitpid_rejects_waitid_only_options_and_unrepresentable_group() {
    let _serial = serial();
    let child = WaitChild::exited(23, false);
    with_engine(|| {
        for options in [libc::WEXITED, libc::WNOWAIT] {
            let mut status = 0x9501;
            assert_eq!(
                uring::waitpid(&HOST, child.0, Some(&mut status), options, 2.0).unwrap_or(-1),
                -1
            );
            assert_eq!(uring::errno(), libc::EINVAL);
            assert_eq!(status, 0x9501);
        }
        assert_eq!(
            uring::waitpid(&HOST, libc::pid_t::MIN, None, 0, 2.0).unwrap_or(-1),
            -1
        );
        assert_eq!(uring::errno(), libc::ESRCH);
        let mut status = 0;
        assert_eq!(
            uring::waitpid(&HOST, child.0, Some(&mut status), 0, 2.0).unwrap(),
            child.0
        );
        assert!(libc::WIFEXITED(status));
        assert_eq!(libc::WEXITSTATUS(status), 23);
    });
}

#[test]
fn poll() {
    let _serial = serial();
    // sw_tg_buffer()->append_random_bytes(256 * 1024, false)
    let mut buffer = vec![0_u8; 256 * 1024];
    std::fs::File::open("/dev/urandom")
        .unwrap()
        .read_exact(&mut buffer)
        .unwrap();

    with_engine(|| unsafe {
        let mut pair = [0; 2];
        let mut fds: [libc::pollfd; 2] = mem::zeroed();
        let mut buf = [0_u8; 4096];
        libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, pair.as_mut_ptr());

        let (fd0, fd1) = (pair[0], pair[1]);

        fds[0] = mem::zeroed();
        fds[0].fd = fd0;
        fds[0].events = libc::POLLIN | libc::POLLOUT;
        assert_eq!(
            uring::poll(&HOST, &mut fds[0], 1000).unwrap_or(-1),
            1,
            "writable"
        );
        assert_ne!(fds[0].revents & libc::POLLOUT, 0, "POLLOUT");

        let writer = thread::spawn(move || {
            with_engine(|| {
                let result = uring::write(&HOST, fd0, &buffer, -1.0).map_or(-1, usize::cast_signed);
                assert!(result > 0, "write");
                pause(0.1);
                let result = uring::write(&HOST, fd1, &buffer[..16 * 1024], -1.0)
                    .map_or(-1, usize::cast_signed);
                assert!(result > 0, "write back");
            });
        });

        fds[0] = mem::zeroed();
        fds[0].fd = fd1;
        fds[0].events = libc::POLLIN;

        assert_eq!(
            uring::poll(&HOST, &mut fds[0], 1000).unwrap_or(-1),
            1,
            "readable"
        );
        assert_ne!(fds[0].revents & libc::POLLIN, 0, "POLLIN");

        let result = uring::read(&HOST, fd1, &mut buf, -1.0).map_or(-1, usize::cast_signed);
        assert!(result > 1024, "read");

        // `poll(fds, 2, 1000)`: the engine's poll takes one pollfd (README).

        pause(0.02);

        fds[0] = mem::zeroed();
        fds[0].fd = fd0;
        fds[0].events = libc::POLLIN | libc::POLLOUT;
        assert_eq!(
            uring::poll(&HOST, &mut fds[0], 1000).unwrap_or(-1),
            1,
            "ready"
        );
        assert_ne!(fds[0].revents & libc::POLLIN, 0, "POLLIN");
        writer.join().unwrap();
    });
}

#[test]
fn accept_timeout() {
    let _serial = serial();
    with_engine(|| unsafe {
        let mut actual_server_addr: libc::sockaddr_in = mem::zeroed();
        let mut actual_server_addr_len = socklen::<libc::sockaddr_in>();
        let server_sock =
            uring_create_server_socket(&mut actual_server_addr, &mut actual_server_addr_len);

        let mut client_addr = SocketAddress {
            len: socklen::<libc::sockaddr_in>(),
            ..SocketAddress::default()
        };

        let client_sock = uring::accept(&HOST, server_sock, &mut client_addr, 0, 0.1).unwrap_or(-1);
        assert_eq!(client_sock, -1, "timed out");

        close_after_test(server_sock);
    });
}
