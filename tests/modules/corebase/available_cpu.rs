use super::*;
use std::os::unix::ffi::OsStrExt;

const V2: &[u8] = b"0::/tenant/job\n";
const MOUNT2: &[u8] = b"36 25 0:32 /tenant /sys/fs/cgroup rw,nosuid - cgroup2 cgroup rw\n";
const V1: &[u8] = b"2:memory:/elsewhere\n3:cpuacct,cpu:/tenant/job\n";
const MOUNT1: &[u8] = b"36 25 0:32 /tenant /sys/fs/cgroup/cpu rw - cgroup cgroup rw,cpu,cpuacct\n";

#[test]
fn v2_quotas_round_up_with_the_final_tags_two_cpu_floor() {
    for (line, expected) in [
        ("50000 100000", Some(2)),
        ("100000 100000", Some(2)),
        ("200001 100000", Some(3)),
        ("400000 100000\ninvalid second line", Some(4)),
        (" \t+250000 100000 ignored", Some(3)),
        ("max 100000", None),
        ("-1 100000", None),
        ("0 100000", None),
        ("100000 0", None),
        ("100000 -1", None),
        ("100000", None),
        ("100000x 100000", None),
        ("9223372036854775808 100000", None),
        ("", None),
    ] {
        assert_eq!(quota(V2, MOUNT2, |path| {
            assert_eq!(path, Path::new("/sys/fs/cgroup/job/cpu.max"));
            Some(line.as_bytes().to_vec())
        }), expected, "{line}");
    }
    assert_eq!(quota(V2, MOUNT2, |_| None), None);
}

#[test]
fn v1_quotas_and_missing_or_malformed_files() {
    for (limit, period, expected) in [
        (Some("250000\n"), Some("100000\n"), Some(3)),
        (Some("1"), Some("100000"), Some(2)),
        (Some("-1"), Some("100000"), None),
        (Some("  +300000"), Some("100000"), Some(3)),
        (Some("300000 "), Some("100000"), None),
        (Some("300000"), Some("bogus"), None),
        (Some("300000"), None, None),
        (None, Some("100000"), None),
    ] {
        assert_eq!(quota(V1, MOUNT1, |path| {
            match path.to_str().unwrap() {
                "/sys/fs/cgroup/cpu/job/cpu.cfs_quota_us" => limit,
                "/sys/fs/cgroup/cpu/job/cpu.cfs_period_us" => period,
                other => panic!("unexpected path {other}"),
            }.map(|s| s.as_bytes().to_vec())
        }), expected);
    }
}

#[test]
fn mount_roots_escapes_and_controller_selection() {
    for (group, root, mount, expected) in [
        (b"/tenant/job".as_slice(), b"/tenant".as_slice(), b"/cg".as_slice(), b"/cg/job".as_slice()),
        (b"/tenant", b"/tenant", b"/cg", b"/cg"),
        (b"/", b"/", b"/cg", b"/cg"),
        (b"/job", b"/", b"/cg", b"/cg/job"),
        (b"/a b/job", b"/a\\040b", b"/cg\\040space\\011tab\\134slash", b"/cg space\ttab\\slash/job"),
        (b"/job", b"/", b"/cg\\377", b"/cg\xff/job"),
    ] {
        let groups = [b"0::", group].concat();
        let mounts = [b"1 2 0:3 ", root, b" ", mount, b" rw shared:1 - cgroup2 none rw"].concat();
        let (dir, v2) = directory(&groups, &mounts).unwrap();
        assert!(v2);
        assert_eq!(dir.as_bytes(), expected);
    }
    for root in ["/ten", "/tenant2", "tenant", "/tenant\\04", "/tenant\\099"] {
        let mounts = format!("1 2 0:3 {root} /cg rw - cgroup2 none rw");
        assert!(directory(V2, mounts.as_bytes()).is_none(), "{root}");
    }
    for groups in [b"0::/../job".as_slice(), b"0::/..", b"broken", b"0::"] {
        assert!(directory(groups, b"1 2 0:3 / /cg rw - cgroup2 none rw").is_none());
    }
    assert!(directory(V2, b"1 2 0:3 / /cg rw - cgroup2 none").is_none());
    assert!(directory(V1, b"1 2 0:3 / /cg rw - cgroup none rw,cpuacct").is_none());
    assert!(directory(b"1:cpuset,cpuacct:/job", MOUNT1).is_none());
}

#[test]
fn unified_membership_has_priority_even_when_its_quota_is_unlimited() {
    let groups = [V1, V2].concat();
    let mounts = [MOUNT1, MOUNT2].concat();
    assert_eq!(quota(&groups, &mounts, |path| {
        assert_eq!(path, Path::new("/sys/fs/cgroup/job/cpu.max"));
        Some(b"max 100000".to_vec())
    }), None);
    // An empty unified entry permits the v1 fallback.
    assert!(!directory(&[b"0::\n", V1].concat(), MOUNT1).unwrap().1);
}

#[test]
fn affinity_limits_defaults_even_without_a_quota() {
    for (hardware, affinity, quota, expected) in [
        (64, Some(8), Some(3), 3),
        (64, Some(1), Some(2), 1),
        (64, Some(8), None, 8),
        (64, None, Some(3), 3),
        (64, Some(0), Some(3), 3),
        (1, None, Some(2), 1),
        (0, None, None, 1),
    ] {
        let limit = if quota.is_none() { hardware.max(1) } else { expected };
        assert_eq!(select(hardware, affinity, quota), (expected, limit));
    }
}
