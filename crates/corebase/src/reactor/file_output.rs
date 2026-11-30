//! Sendfile requests: the file, its path and the range still to send, owned by
//! `Socket::sendfile_sync` or by the output queue entry `sendfile_async` pushes.
use crate::CCast;
use crate::ossupport::FileRecord;
use crate::reactor::{OutputEffects, OutputResult};
use libc::{c_int, off_t};
use std::ffi::CStr;
use std::os::unix::ffi::OsStrExt;
use std::sync::Arc;

#[derive(Clone, Copy, Default)]
pub struct SocketFileFields {
    pub corked: i8,
    pub begin: off_t,
    pub end: off_t,
}

pub struct SocketFileRequest {
    file: Arc<FileRecord>,
    open_error: c_int,
    delete_file: bool,
    fields: SocketFileFields,
}

impl SocketFileRequest {
    /// `path` opened read-only, to send from `offset`. A file that fails to open is
    /// still a request, which [`Self::check`] refuses; `None` when out of memory.
    #[must_use]
    pub fn open(path: &CStr, offset: off_t, delete_file: bool) -> Option<Box<Self>> {
        let file = FileRecord::open_readonly(path)?;
        let open_error = if file.ready() {
            0
        } else {
            std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
        };
        Self::new(Arc::new(file), offset, delete_file, open_error)
    }

    /// A static range holds the same open descriptor as the handler.
    #[must_use]
    pub(crate) fn from_opened(
        file: &Arc<FileRecord>,
        offset: off_t,
        length: usize,
    ) -> Option<Box<Self>> {
        let end = i64::try_from(length)
            .ok()
            .and_then(|length| offset.checked_add(length));
        let Some(end) = end.filter(|_| file.ready() && offset >= 0 && length != 0) else {
            crate::sys::set_errno(libc::EINVAL);
            return None;
        };
        let mut request = Self::new(Arc::clone(file), offset, false, 0)?;
        request.fields.end = end;
        Some(request)
    }

    fn new(
        file: Arc<FileRecord>,
        offset: off_t,
        delete_file: bool,
        open_error: c_int,
    ) -> Option<Box<Self>> {
        crate::buffer::try_box(|| Self {
            file,
            open_error,
            delete_file,
            fields: SocketFileFields {
                begin: offset,
                ..SocketFileFields::default()
            },
        })
    }

    /// The memory a queued request for a file whose path is `path_length` bytes holds:
    /// itself, its file record and the path, not the file's bytes.
    #[must_use]
    pub const fn footprint_of(path_length: usize) -> usize {
        size_of::<Self>() + size_of::<FileRecord>() + path_length
    }

    /// This request's [`Self::footprint_of`].
    #[must_use]
    pub fn footprint(&self) -> usize {
        Self::footprint_of(self.file.path().len())
    }

    /// The file's descriptor, -1 when it failed to open.
    #[must_use]
    pub fn descriptor(&self) -> c_int {
        self.file.descriptor()
    }

    /// The path it was opened with.
    #[must_use]
    pub fn path(&self) -> &[u8] {
        self.file.path()
    }

    /// The range still to send and the cork state.
    pub const fn fields(&mut self) -> &mut SocketFileFields {
        &mut self.fields
    }

    /// Range validation over the descriptor, `length` 0 meaning to the end of the
    /// file.
    /// # Errors
    /// Why the range is refused.
    pub fn check(&mut self, length: usize) -> Result<(), crate::reactor::RangeError> {
        if self.file.descriptor() == -1 {
            crate::reactor::socket_sync::set_errno(self.open_error);
            return Err(crate::reactor::RangeError::Open);
        }
        crate::reactor::sendfile_range(
            self.file.descriptor(),
            self.fields.begin,
            length,
            &mut self.fields.end,
        )
    }

    /// The remaining range, with the original unsigned size conversion.
    #[must_use]
    pub fn length(&self) -> usize {
        {
            self.fields
                .end
                .wrapping_sub(self.fields.begin)
                .c_cast::<usize>()
        }
    }

    /// `Socket::handle_sendfile` before its send: [`crate::reactor::sendfile_cork`].
    pub fn cork(&mut self, hooks: &impl OutputEffects) {
        let SocketFileFields { begin, end, .. } = self.fields;
        crate::reactor::sendfile_cork(
            hooks,
            &mut self.fields.corked,
            begin,
            end,
            i64::from(crate::constants::SW_SOCKET_CORK_MIN_SIZE),
        );
    }

    /// `Socket::handle_sendfile` after its send: [`crate::reactor::sendfile_sent`].
    pub fn sent(
        &mut self,
        hooks: &impl OutputEffects,
        sent: Option<usize>,
        requested: usize,
    ) -> OutputResult {
        let SocketFileFields { begin, end, .. } = self.fields;
        crate::reactor::sendfile_sent(hooks, sent, requested, &mut self.fields.corked, begin, end)
    }
}

impl Drop for SocketFileRequest {
    fn drop(&mut self) {
        if self.delete_file {
            // Delete requests exclusively own the file they opened by path.
            if let Some(file) = Arc::get_mut(&mut self.file) {
                file.close();
            }
            _ = std::fs::remove_file(std::ffi::OsStr::from_bytes(self.path()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn request_owns_descriptor_and_range() {
        let path = std::env::temp_dir().join(format!("swoole-request-{}", std::process::id()));
        std::fs::write(&path, b"abcdef").unwrap();
        let name = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        let mut request = SocketFileRequest::open(&name, 2, false).unwrap();
        let fd = request.descriptor();
        let file = |fd| {
            let mut stat = unsafe { std::mem::zeroed::<libc::stat>() };
            (unsafe { libc::fstat(fd, &raw mut stat) } == 0).then_some((stat.st_dev, stat.st_ino))
        };
        let opened = file(fd);
        assert!(opened.is_some());
        assert_eq!(request.check(0), Ok(()));
        assert_eq!(request.fields().end, 6);
        assert_eq!(request.length(), 4);
        drop(request);
        // Closed: a test running in parallel may reuse the number at once, but
        // then it names another file.
        assert_ne!(file(fd), opened);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn failed_open_remains_a_request_and_invalid_ranges_match_legacy() {
        let missing = c"/nonexistent/swoole-sendfile-request";
        assert_eq!(
            SocketFileRequest::open(missing, 0, false).unwrap().check(0),
            Err(crate::reactor::RangeError::Open)
        );
        let path =
            std::env::temp_dir().join(format!("swoole-request-range-{}", std::process::id()));
        std::fs::write(&path, b"abcdef").unwrap();
        let name = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        let mut request = SocketFileRequest::open(&name, -1, false).unwrap();
        assert_eq!(request.check(0), Err(crate::reactor::RangeError::Outside));
        request.fields().begin = 1;
        assert_eq!(request.check(3), Ok(()));
        assert_eq!(request.fields().end, 4);
        drop(request);
        std::fs::remove_file(path).unwrap();
    }
}
