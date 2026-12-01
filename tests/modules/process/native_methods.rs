use super::tests::{Scripted, take_ops};
use crate::process::methods;
use crate::process::process_pool::{IpcMode, Op, PoolRecord, PoolRef, Protocol};
use crate::process::worker_record::WorkerType;

/// An `SW_IPC_SOCKET` pool whose IPC state (and listener) is freed when it drops,
/// so a failed assertion's unwind reclaims it too (#6009).
struct SocketPool(PoolRecord);

impl SocketPool {
    fn new() -> Self {
        let record = PoolRecord::empty();
        record.ipc_mode.set(IpcMode::Socket);
        record.ipc.set(super::pool_ipc_new(true));
        Self(record)
    }
}

impl Drop for SocketPool {
    fn drop(&mut self) {
        let ipc = self.0.ipc.replace(std::ptr::null_mut());
        if !ipc.is_null() {
            super::pool_ipc_free(*unsafe { Box::from_raw(ipc) }, drop);
        }
    }
}

/// Port 0, the kernel's choice: the gates run these suites concurrently, and a fixed
/// port one of them holds would fail the other's first listen (#6009).
const ANY_PORT: core::ffi::c_int = 0;

#[test]
#[cfg_attr(miri, ignore = "Miri has no Unix sockets")]
fn failed_unix_listen_can_retry() {
    let mut template = *b"/tmp/swoole-process-pool-listen-XXXXXX\0";
    let file = crate::ossupport::TempFile::create(&mut template).unwrap();
    let mut socket_pool = SocketPool::new();
    let pool = PoolRef::from(&mut socket_pool.0);
    assert!(!methods::listen_unix(pool, file.path(), 128));
    assert!(pool.ipc_listener().is_none());
    assert!(
        pool.record()
            .with_ipc(|ipc| super::pool_ipc_address(ipc).is_none())
            .unwrap()
    );
    assert!(crate::sys::access(file.path(), libc::F_OK).is_ok());
    assert!(crate::sys::unlink(file.path()).is_ok());
    assert!(methods::listen_unix(pool, file.path(), 128));
    drop(socket_pool);
    assert!(crate::sys::access(file.path(), libc::F_OK).is_err());
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no TCP sockets")]
fn listen_only_once() {
    // The refusal's code reaches last_error only through the log, which a test
    // binary turns on itself; don't depend on an earlier test having done it.
    crate::log::capture::install();
    let mut socket_pool = SocketPool::new();
    let pool = PoolRef::from(&mut socket_pool.0);
    let port = ANY_PORT;
    assert!(methods::listen_socket(pool, 1, c"127.0.0.1", port, 128));
    let listener = pool.ipc_listener().unwrap();
    let address = pool
        .record()
        .with_ipc(|ipc| super::pool_ipc_address(ipc).unwrap().0.as_ptr())
        .unwrap();
    assert!(!methods::listen_socket(
        pool,
        1,
        c"127.0.0.1",
        // Upstream's next port: refused before any bind, so it never collides.
        9501 + 133,
        128
    ));
    assert_eq!(crate::log::last_error(), 509);
    assert!(std::rc::Rc::ptr_eq(
        &listener,
        &pool.ipc_listener().unwrap()
    ));
    pool.record().with_ipc(|ipc| {
        let kept = super::pool_ipc_address(ipc).unwrap();
        assert_eq!(kept.0.as_ptr(), address);
        assert_eq!(kept.1, port);
    });
    drop(listener);
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot spawn a process or create a TCP socket")]
fn tcp_listener_destroy_does_not_unlink_address() {
    if crate::utilities::isolated_process::run_in_child(
        "process::pool::native_methods_tests::tcp_listener_destroy_does_not_unlink_address",
    ) {
        return;
    }
    let mut template = *b"/tmp/swoole-process-pool-destroy-XXXXXX\0";
    assert!(!unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) }.is_null());
    let directory = std::ffi::CStr::from_bytes_until_nul(&template).unwrap();
    let cwd = std::env::current_dir().unwrap();
    assert!(crate::sys::chdir(directory).is_ok());
    std::fs::write("127.0.0.1", b"").unwrap();
    let mut socket_pool = SocketPool::new();
    assert!(methods::listen_socket(
        PoolRef::from(&mut socket_pool.0),
        1,
        c"127.0.0.1",
        ANY_PORT,
        128
    ));
    drop(socket_pool);
    assert!(std::path::Path::new("127.0.0.1").exists());
    std::fs::remove_file("127.0.0.1").unwrap();
    std::env::set_current_dir(cwd).unwrap();
    std::fs::remove_dir(directory.to_str().unwrap()).unwrap();
}

#[test]
fn methods_use_the_supplied_host_without_a_server_link_or_registration() {
    take_ops();
    methods::tests::install();
    let mut record = PoolRecord::empty();
    let pool = PoolRef::from(&mut record);
    methods::set_protocol(&Scripted, pool, Protocol::Stream);
    methods::set_start_id(&Scripted, pool, -1);
    methods::set_type(&Scripted, pool, WorkerType::Task);
    methods::set_max_request(&Scripted, pool, 10, 3);
    assert_eq!(pool.record().protocol_type.get(), Protocol::Stream.code());
    assert_eq!(pool.start_id(), u16::MAX);
    assert_eq!(pool.record().kind.get(), WorkerType::Task.code());
    assert_eq!((pool.max_request(), pool.max_request_grace()), (10, 3));
    assert_eq!(
        take_ops(),
        [(
            Op::MainLoop,
            u64::from(Protocol::Stream.code().cast_unsigned())
        )]
    );

    // Allocation refusal comes from the supplied host, which allocates nothing.
    crate::sys::set_errno(libc::ENOMEM);
    assert!(!methods::create(&Scripted, pool, 2, 0, 0));
    assert_eq!(take_ops(), []);
    assert_eq!(
        methods::tests::logged("ProcessPool::create"),
        [(0, 0, libc::ENOMEM, "malloc[1] failed".to_owned())]
    );
    assert_eq!(pool.worker_num(), 0);
}

#[test]
fn start_check_keeps_the_missing_listener_warning_with_a_supplied_host() {
    take_ops();
    methods::tests::install();
    let mut record = PoolRecord::empty();
    record.ipc_mode.set(IpcMode::Socket);
    let pool = PoolRef::from(&mut record);
    assert!(!methods::start_check(&Scripted, pool));
    assert_eq!(take_ops(), []);
    assert_eq!(
        methods::tests::logged("ProcessPool::start_check"),
        [(3, 4, 509, "must first listen to an tcp port".to_owned())]
    );
    assert!(!pool.running());
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot create a temporary file")]
fn only_a_unix_listener_unlinks_its_address() {
    use std::os::unix::ffi::OsStrExt;
    use std::rc::Rc;

    for unix in [false, true] {
        let mut template = *b"/tmp/swr-pool-address-XXXXXX\0";
        let file = crate::ossupport::TempFile::create(&mut template).unwrap();
        let path = std::path::Path::new(std::ffi::OsStr::from_bytes(file.path().to_bytes()));
        let mut ipc = unsafe { Box::from_raw(super::pool_ipc_new(true)) };
        assert!(super::swr_v1_process_pool_ipc_address(
            &mut ipc,
            file.path(),
            (!unix).then_some(0)
        ));
        let listener = Rc::new(());
        super::swr_v1_process_pool_ipc_set_listener(&mut ipc, listener.clone());
        super::pool_ipc_free(*ipc, drop);
        assert_eq!(Rc::strong_count(&listener), 1, "the listener is released");
        assert_eq!(path.exists(), !unix, "only a Unix socket owns its path");
    }
}
