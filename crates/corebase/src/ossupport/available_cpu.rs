//! Swoole 6.3.1 CPU defaults and explicit server count limits.

/// Return (available CPUs, CPUs for server limits) at startup.
pub(crate) fn available_cpu() -> (usize, usize) {
    let hardware = usize::try_from(crate::sys::sysconf(libc::_SC_NPROCESSORS_ONLN))
        .unwrap_or(1)
        .max(1);
    #[cfg(target_os = "linux")]
    {
        let quota = std::fs::read("/proc/self/cgroup")
            .ok()
            .zip(std::fs::read("/proc/self/mountinfo").ok())
            .and_then(|(groups, mounts)| {
                linux::quota(&groups, &mounts, |path| std::fs::read(path).ok())
            });
        let mut affinity = super::CpuSet::empty();
        let count = affinity
            .get_process(crate::sys::getpid())
            .then(|| affinity.cpus().count());
        linux::select(hardware, count, quota)
    }
    #[cfg(target_os = "freebsd")]
    {
        // Rust's FreeBSD implementation queries cpuset_getaffinity, then sysconf.
        let count =
            std::thread::available_parallelism().map_or(hardware, std::num::NonZeroUsize::get);
        (count, count)
    }
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    (hardware, hardware)
}

#[cfg(any(target_os = "linux", test))]
mod linux {
    use crate::CCast;
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::Path;

    pub(super) fn select(
        hardware: usize,
        affinity: Option<usize>,
        quota: Option<usize>,
    ) -> (usize, usize) {
        let hardware = hardware.max(1);
        let available = affinity.filter(|&n| n > 0).unwrap_or(hardware);
        // Without a quota the affinity mask limits defaults, but explicitly
        // configured counts keep their hardware-based ceilings.
        let Some(quota) = quota else {
            return (available, hardware);
        };
        let count = available.min(quota).max(1);
        (count, count)
    }

    fn controller(list: &[u8], name: &[u8]) -> bool {
        list.split(|&b| b == b',').any(|part| part == name)
    }

    fn membership(groups: &[u8], v2: bool) -> Option<&[u8]> {
        groups
            .split(|&b| b == b'\n')
            .find_map(|line| {
                let mut fields = line.splitn(3, |&b| b == b':');
                fields.next()?;
                let controllers = fields.next()?;
                let path = fields.next()?;
                (if v2 {
                    controllers.is_empty()
                } else {
                    controller(controllers, b"cpu")
                })
                .then_some(path)
            })
            .filter(|path| !path.is_empty())
    }

    fn unescape(input: &[u8]) -> Option<Vec<u8>> {
        let mut output = Vec::with_capacity(input.len());
        let mut bytes = input.iter().copied();
        while let Some(byte) = bytes.next() {
            if byte != b'\\' {
                output.push(byte);
                continue;
            }
            let mut value = 0_u8;
            for _ in 0..3 {
                let digit = bytes.next()?;
                if !(b'0'..=b'7').contains(&digit) {
                    return None;
                }
                value = value.wrapping_mul(8).wrapping_add(digit - b'0');
            }
            output.push(value);
        }
        Some(output)
    }

    fn relative<'a>(path: &'a [u8], root: &[u8]) -> Option<&'a [u8]> {
        let rest = if root == b"/" && path != b"/" {
            path
        } else {
            path.strip_prefix(root)?
        };
        (rest.is_empty() || rest.starts_with(b"/"))
            .then_some(rest)
            .filter(|rest| *rest != b"/.." && !rest.starts_with(b"/../"))
    }

    fn directory(groups: &[u8], mounts: &[u8]) -> Option<(OsString, bool)> {
        let (path, v2) = membership(groups, true)
            .map(|path| (path, true))
            .or_else(|| membership(groups, false).map(|path| (path, false)))?;
        mounts.split(|&b| b == b'\n').find_map(|line| {
            let fields: Vec<_> = line.split(|&b| b == b' ').collect();
            let sep = fields.get(6..)?.iter().position(|&field| field == b"-")? + 6;
            let fs = *fields.get(sep + 1)?;
            let options = *fields.get(sep + 3)?;
            if (v2 && fs != b"cgroup2")
                || (!v2 && (fs != b"cgroup" || !controller(options, b"cpu")))
            {
                return None;
            }
            let root = *fields.get(3)?;
            if !root.starts_with(b"/") {
                return None;
            }
            let root = unescape(root)?;
            let mut mount = unescape(fields.get(4)?)?;
            let rest = relative(path, &root)?;
            if rest != b"/" {
                mount.extend_from_slice(rest);
            }
            Some((OsString::from_vec(mount), v2))
        })
    }

    // strtoll accepts leading whitespace but rejects trailing characters.
    fn integer(input: &[u8]) -> Option<i64> {
        std::str::from_utf8(input)
            .ok()?
            .trim_start_matches(|c: char| c.is_ascii_whitespace())
            .parse()
            .ok()
    }

    pub(super) fn quota(
        groups: &[u8],
        mounts: &[u8],
        mut read: impl FnMut(&Path) -> Option<Vec<u8>>,
    ) -> Option<usize> {
        let (dir, v2) = directory(groups, mounts)?;
        let mut first_line = |name| {
            let bytes = read(&Path::new(&dir).join(name))?;
            Some(bytes.split(|&b| b == b'\n').next()?.to_vec())
        };
        let (quota, period) = if v2 {
            let line = first_line("cpu.max")?;
            let mut fields = line
                .split(u8::is_ascii_whitespace)
                .filter(|field| !field.is_empty());
            (integer(fields.next()?)?, integer(fields.next()?)?)
        } else {
            (
                integer(&first_line("cpu.cfs_quota_us")?)?,
                integer(&first_line("cpu.cfs_period_us")?)?,
            )
        };
        if quota <= 0 || period <= 0 {
            return None;
        }
        // Preserve upstream's double division and ceil, including its minimum
        // of two CPUs; an integer quotient differs near floating-point boundaries.
        let count = (quota.c_cast::<f64>() / period.c_cast::<f64>()).ceil();
        Some(count.c_cast::<i32>().max(2).c_cast::<usize>())
    }

    #[cfg(test)]
    mod tests {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/modules/corebase/available_cpu.rs"
        ));
    }
}
