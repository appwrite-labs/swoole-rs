//! `swoole::File` IO loops, `file_get_size` and the sendfile variants (upstream `src/os/{file,sendfile,base}.cc`). Rust runs the
//! syscalls; native code keeps the descriptors and logs warnings, so every
//! function returns right after the failing call with its errno intact.
use crate::CCast;
use crate::sys::{self, ReadSlot, errno};
use libc::{c_int, off_t};
use std::ffi::{CStr, CString};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

/// Bytes moved by a `File::read_all`/`write_all` loop, and whether it stopped on
/// an error native must warn about (errno is still the failing call's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileIo {
    pub done: usize,
    pub failed: bool,
}

/// Upstream `catch_fs_error`: zero stops, transient errors retry, others warn.
fn transfer(length: usize, mut io: impl FnMut(usize) -> Option<usize>) -> FileIo {
    let mut done = 0;
    while done < length {
        match io(done) {
            Some(0) => break,
            Some(n) => done += n,
            None if !matches!(errno(), libc::EINTR | libc::EAGAIN) => {
                return FileIo { done, failed: true };
            }
            None => {}
        }
    }
    FileIo {
        done,
        failed: false,
    }
}

fn to_off(done: usize) -> off_t {
    done.c_cast::<off_t>()
}

/// `File::open`: closes the open descriptor first; created files default to 0644.
///
/// # Errors
/// `open(2)`'s, with errno set.
pub fn file_open(fd: c_int, path: &CStr, flags: c_int, mode: c_int) -> io::Result<c_int> {
    if fd != -1 {
        // The caller's previous descriptor, released here as upstream does.
        _ = sys::close(fd);
    }
    let mode = if flags & libc::O_CREAT == 0 || mode != 0 {
        mode
    } else {
        0o644
    };
    sys::open(path, flags, libc::mode_t::try_from(mode).unwrap_or(0o644))
}

/// `File::close`: false for an already-closed descriptor.
#[expect(
    clippy::must_use_candidate,
    reason = "upstream's callers ignore File::close's result"
)]
pub fn file_close(fd: c_int) -> bool {
    fd != -1 && sys::close(fd).is_ok()
}

const MAX_SYMLINKS: usize = 40;

// Looking up a child requires search permission on its directory.
#[cfg(any(target_os = "linux", target_os = "android"))]
const DIRECTORY_ACCESS: c_int = libc::O_PATH;
#[cfg(any(target_vendor = "apple", target_os = "freebsd", target_os = "netbsd"))]
const DIRECTORY_ACCESS: c_int = libc::O_SEARCH;
#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "netbsd"
)))]
const DIRECTORY_ACCESS: c_int = libc::O_RDONLY;

fn path_error(code: c_int) -> io::Error {
    io::Error::from_raw_os_error(code)
}

fn component(bytes: &[u8]) -> io::Result<CString> {
    CString::new(bytes).map_err(|_| path_error(libc::EINVAL))
}

fn open_component(
    directory: &std::fs::File,
    name: &[u8],
    is_directory: bool,
) -> io::Result<std::fs::File> {
    let name = component(name)?;
    let flags = libc::O_RDONLY
        | libc::O_CLOEXEC
        | libc::O_NOFOLLOW
        | if is_directory {
            DIRECTORY_ACCESS | libc::O_DIRECTORY
        } else {
            libc::O_NONBLOCK
        };
    sys::openat(directory.as_raw_fd(), &name, flags, 0).map(std::fs::File::from)
}

fn read_link(directory: &std::fs::File, name: &[u8]) -> io::Result<Vec<u8>> {
    let name = component(name)?;
    let limit = usize::try_from(libc::PATH_MAX).unwrap_or(4096);
    let mut target = vec![0; 256.min(limit)];
    loop {
        let length = sys::readlinkat(directory.as_raw_fd(), &name, &mut target)?;
        if length < target.len() {
            target.truncate(length);
            return Ok(target);
        }
        if target.len() == limit {
            return Err(path_error(libc::ENAMETOOLONG));
        }
        target.resize((target.len() * 2).min(limit), 0);
    }
}

fn push_components(path: &[u8], pending: &mut Vec<Vec<u8>>) {
    for part in path
        .split(|&byte| byte == b'/')
        .filter(|part| !part.is_empty())
        .rev()
    {
        pending.push(part.to_vec());
    }
}

fn root_relative<'a>(root: &[u8], target: &'a [u8]) -> Option<&'a [u8]> {
    if root == b"/" {
        return target.strip_prefix(b"/");
    }
    let suffix = target.strip_prefix(root)?;
    if suffix.is_empty() {
        Some(suffix)
    } else {
        suffix.strip_prefix(b"/")
    }
}

fn open_root(root: &[u8]) -> io::Result<std::fs::File> {
    if !root.starts_with(b"/") {
        return Err(path_error(libc::EINVAL));
    }
    let mut directory = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(DIRECTORY_ACCESS | libc::O_DIRECTORY)
        .open("/")?;
    for part in root
        .split(|&byte| byte == b'/')
        .filter(|part| !part.is_empty())
    {
        if part == b"." {
            continue;
        }
        if part == b".." {
            return Err(path_error(libc::EXDEV));
        }
        directory = open_component(&directory, part, true)?;
    }
    Ok(directory)
}

/// Open a read-only file beneath the canonical absolute `root`, resolving `path`
/// from retained directory descriptors. Symlinks may stay within `root`; absolute
/// targets and `..` components cannot escape it.
///
/// # Errors
/// `EINVAL` for a non-absolute root or absolute/empty path, `EXDEV` for an escape,
/// `ELOOP` after too many symlinks, or the failing filesystem operation's errno.
pub fn open_beneath(root: &[u8], path: &[u8]) -> io::Result<std::fs::File> {
    if path.is_empty() || path.starts_with(b"/") {
        return Err(path_error(libc::EINVAL));
    }
    let mut directories = vec![open_root(root)?];
    let mut pending = Vec::new();
    push_components(path, &mut pending);
    let mut symlinks = 0;
    while let Some(part) = pending.pop() {
        if part == b"." {
            if pending.is_empty() {
                return directories
                    .last()
                    .ok_or_else(|| path_error(libc::EXDEV))?
                    .try_clone();
            }
            continue;
        }
        if part == b".." {
            if directories.len() == 1 {
                return Err(path_error(libc::EXDEV));
            }
            directories.pop();
            if pending.is_empty() {
                return directories
                    .last()
                    .ok_or_else(|| path_error(libc::EXDEV))?
                    .try_clone();
            }
            continue;
        }
        let directory = directories.last().ok_or_else(|| path_error(libc::EXDEV))?;
        match open_component(directory, &part, !pending.is_empty()) {
            Ok(file) if pending.is_empty() => return Ok(file),
            Ok(directory) => directories.push(directory),
            Err(open_error) => {
                let target = read_link(directory, &part).map_err(|_| open_error)?;
                symlinks += 1;
                if symlinks > MAX_SYMLINKS {
                    return Err(path_error(libc::ELOOP));
                }
                if target.starts_with(b"/") {
                    let target =
                        root_relative(root, &target).ok_or_else(|| path_error(libc::EXDEV))?;
                    directories.truncate(1);
                    push_components(target, &mut pending);
                } else {
                    push_components(&target, &mut pending);
                }
                if pending.is_empty() {
                    return directories
                        .last()
                        .ok_or_else(|| path_error(libc::EXDEV))?
                        .try_clone();
                }
            }
        }
    }
    Err(path_error(libc::EINVAL))
}

/// `File::write_all`: `write` in append mode, otherwise `pwrite` at the progress.
#[must_use]
pub fn write_all(fd: c_int, append: bool, data: &[u8]) -> FileIo {
    transfer(data.len(), |done| {
        if append {
            sys::write(fd, data.get(done..).unwrap_or_default())
        } else {
            sys::pwrite(fd, data.get(done..).unwrap_or_default(), to_off(done))
        }
    })
}

/// `File::read_all`: `pread` at the progress until the buffer is full, EOF or error.
#[must_use]
pub fn read_all(fd: c_int, buf: &mut [impl ReadSlot]) -> FileIo {
    transfer(buf.len(), |done| {
        sys::pread(fd, buf.get_mut(done..).unwrap_or_default(), to_off(done))
    })
}

/// `file_get_size(fd)`: the size of a regular file; `fstat`'s error, or `EISDIR` for
/// anything else.
///
/// # Errors
/// `fstat`'s errno, or `EISDIR` when `fd` is not a regular file.
pub fn file_size(fd: c_int) -> std::io::Result<u64> {
    let stat = crate::sys::fstat(fd).ok_or_else(std::io::Error::last_os_error)?;
    if stat.st_mode & libc::S_IFMT != libc::S_IFREG {
        return Err(std::io::Error::from_raw_os_error(libc::EISDIR));
    }
    u64::try_from(stat.st_size).map_err(|_| std::io::Error::from_raw_os_error(libc::EOVERFLOW))
}

/// A platform sendfile result and whether the caller should log `sendfile failed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sendfile {
    pub result: isize,
    pub warn: bool,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe extern "C" {
    /// Linux's `sendfile(2)`: reads its descriptors and count, and reads and advances
    /// the one `off_t` it is lent, or the file's own position without one.
    safe fn sendfile(
        out_fd: c_int,
        in_fd: c_int,
        offset: Option<&mut off_t>,
        count: usize,
    ) -> isize;
}

/// `swoole_sendfile` (upstream `src/os/sendfile.cc`) on Linux: the direct syscall,
/// from `offset` (advanced) or the file's own position, with its errno.
#[cfg(any(target_os = "linux", target_os = "android"))]
#[must_use]
pub fn swr_v1_os_sendfile(
    out_fd: c_int,
    in_fd: c_int,
    offset: Option<&mut off_t>,
    size: usize,
) -> Sendfile {
    let result = sendfile(out_fd, in_fd, offset, size);
    Sendfile {
        result,
        warn: false,
    }
}

#[cfg(target_vendor = "apple")]
unsafe extern "C" {
    /// Darwin's `sendfile(2)`: reads its descriptors and offset, reads and writes
    /// the one `off_t` length it is lent, and reads the header/trailer vectors only
    /// when given some.
    safe fn sendfile(
        fd: c_int,
        s: c_int,
        offset: off_t,
        len: &mut off_t,
        hdtr: Option<&mut libc::sf_hdtr>,
        flags: c_int,
    ) -> c_int;
}

#[cfg(target_os = "freebsd")]
unsafe extern "C" {
    /// FreeBSD's `sendfile(2)`: reads its descriptors, offset and count, writes the
    /// one `off_t` progress it is lent, and reads the header/trailer vectors only
    /// when given some.
    safe fn sendfile(
        fd: c_int,
        s: c_int,
        offset: off_t,
        nbytes: usize,
        hdtr: Option<&mut libc::sf_hdtr>,
        sbytes: &mut off_t,
        flags: c_int,
    ) -> c_int;
}

/// One Darwin `sendfile`: `length` is in/out, so a retry sends what the
/// interrupted call reported (upstream reuses its `size`). Returns the result and
/// the progress to add to the offset.
#[cfg(target_vendor = "apple")]
fn sendfile_once(out_fd: c_int, in_fd: c_int, at: off_t, length: &mut off_t) -> (c_int, off_t) {
    let ret = sendfile(in_fd, out_fd, at, length, None, 0);
    (ret, *length)
}

/// One FreeBSD `sendfile` of `length` bytes; progress comes back in `sbytes`.
#[cfg(target_os = "freebsd")]
fn sendfile_once(out_fd: c_int, in_fd: c_int, at: off_t, length: &mut off_t) -> (c_int, off_t) {
    let mut sent: off_t = 0;
    let count = length.unsigned_abs().try_into().unwrap_or(usize::MAX);
    let ret = sendfile(in_fd, out_fd, at, count, None, &mut sent, 0);
    (ret, sent)
}

/// `swoole_sendfile` on the kqueue platforms: retried on `EINTR`, `offset` (from 0
/// without one) advanced by every call's progress; success returns the (Darwin:
/// reported) length.
#[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
#[must_use]
pub fn swr_v1_os_sendfile(
    out_fd: c_int,
    in_fd: c_int,
    offset: Option<&mut off_t>,
    size: usize,
) -> Sendfile {
    let mut start = 0;
    let offset = offset.unwrap_or(&mut start);
    let mut length = to_off(size);
    loop {
        let (ret, sent) = sendfile_once(out_fd, in_fd, *offset, &mut length);
        *offset += sent;
        match ret {
            -1 if errno() == libc::EINTR => {}
            -1 => {
                return Sendfile {
                    result: -1,
                    warn: false,
                };
            }
            0 => {
                return Sendfile {
                    result: isize::try_from(length).unwrap_or(-1),
                    warn: false,
                };
            }
            _ => {
                return Sendfile {
                    result: -1,
                    warn: true,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Seek, SeekFrom, Write};

    fn scratch(content: &[u8]) -> std::fs::File {
        let path = std::env::temp_dir().join(format!(
            "swr-ossupport-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap_or_else(|e| unreachable!("{e}"));
        std::fs::remove_file(&path).unwrap_or_else(|e| unreachable!("{e}"));
        file.write_all(content)
            .unwrap_or_else(|e| unreachable!("{e}"));
        file.seek(SeekFrom::Start(0))
            .unwrap_or_else(|e| unreachable!("{e}"));
        file
    }

    #[test]
    fn read_and_write_all_use_positional_io_and_stop_at_eof() {
        let file = scratch(b"hello world");
        let fd = file.as_raw_fd();
        let mut buf = [0_u8; 32];
        let io = read_all(fd, &mut buf);
        assert_eq!(
            io,
            FileIo {
                done: 11,
                failed: false
            },
            "EOF ends the loop quietly"
        );
        assert_eq!(&buf[..11], b"hello world", "content read from offset zero");
        let io = write_all(fd, false, b"HELLO");
        assert_eq!(
            io,
            FileIo {
                done: 5,
                failed: false
            },
            "pwrite writes it all"
        );
        let io = read_all(fd, &mut buf[..11]);
        assert_eq!(
            (io.done, &buf[..11]),
            (11, &b"HELLO world"[..]),
            "pwrite starts at zero"
        );
        assert_eq!(file_size(fd).ok(), Some(11), "regular size");
        let io = write_all(-1, true, b"x");
        assert_eq!(
            io,
            FileIo {
                done: 0,
                failed: true
            },
            "EBADF warns"
        );
        assert_eq!(
            errno(),
            libc::EBADF,
            "errno survives for the native warning"
        );
    }

    #[test]
    fn size_rejects_failures_and_non_regular_files() {
        assert_eq!(
            file_size(-1).map_err(|e| e.raw_os_error()),
            Err(Some(libc::EBADF)),
            "fstat errno"
        );
        let dir = std::fs::File::open(std::env::temp_dir()).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(
            file_size(dir.as_raw_fd()).map_err(|e| e.raw_os_error()),
            Err(Some(libc::EISDIR)),
            "non-regular files are EISDIR"
        );
    }

    #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
    #[test]
    fn kqueue_sendfile_sends_the_range_and_advances_the_offset() {
        use std::io::Read;
        let source = scratch(b"0123456789");
        let (sink, mut peer) =
            std::os::unix::net::UnixStream::pair().unwrap_or_else(|e| unreachable!("{e}"));
        let mut offset: off_t = 3;
        let sent = swr_v1_os_sendfile(sink.as_raw_fd(), source.as_raw_fd(), Some(&mut offset), 4);
        assert_eq!(
            (sent.result, u32::from(sent.warn), offset),
            (4, 0, 7),
            "four bytes sent"
        );
        let mut buf = [0_u8; 4];
        peer.read_exact(&mut buf)
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(&buf, b"3456", "the requested range");
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no mkostemp")]
    fn open_close_and_tmpfile_follow_upstream() {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut template = *b"/tmp/swr-ossupport-XXXXXX\0";
        let fd = super::super::TempFile::create(&mut template)
            .unwrap()
            .persist()
            .1;
        let fd = std::os::fd::IntoRawFd::into_raw_fd(fd);
        assert!(fd >= 0, "a temporary file");
        let path = std::ffi::CStr::from_bytes_until_nul(&template).unwrap_or_default();
        let reopened = file_open(fd, path, libc::O_RDONLY, 0).unwrap_or(-1);
        assert!(reopened >= 0, "reopened after closing the old descriptor");
        assert!(file_close(reopened), "closed");
        assert!(!file_close(-1), "nothing to close");
        let created =
            std::ffi::CString::new(format!("{}.new", path.to_string_lossy())).unwrap_or_default();
        let fd = file_open(-1, &created, libc::O_WRONLY | libc::O_CREAT, 0).unwrap_or(-1);
        let mode =
            std::fs::metadata(created.to_string_lossy().as_ref()).map(|m| m.permissions().mode());
        let reference = format!("{}.ref", path.to_string_lossy());
        let expected = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o644)
            .open(&reference)
            .and_then(|file| file.metadata())
            .map(|m| m.permissions().mode());
        std::fs::remove_file(&reference).unwrap_or_default();
        assert_eq!(
            mode.unwrap_or_default() & 0o777,
            expected.unwrap_or_default() & 0o777,
            "created with 0644 under the umask"
        );
        assert!(file_close(fd), "closed");
        std::fs::remove_file(created.to_string_lossy().as_ref()).unwrap_or_default();
        std::fs::remove_file(path.to_string_lossy().as_ref()).unwrap_or_default();
    }
}
