//! Server startup state restoration regressions.
use super::*;
use crate::fixture::LiveServer;
use crate::hybrid::tests::fail;
use Step::*;
use swoole_rs_corebase::process::worker_record::WorkerRecord;

#[test]
#[cfg_attr(miri, ignore = "Miri has no gethostbyname2_r")]
fn single_worker_restores_its_caller_on_success_and_failure() {
    use swoole_rs_corebase::process::{methods, worker_globals};
    swoole_rs_corebase::swr_v1_core_set_pagesize(4096);
    swoole_rs_corebase::memory::members::pool::init();
    for failing in [None, Some(MasterTimer), Some(ReactorWait)] {
        let mut live = LiveServer::new();
        live.config_mut().mode_ = crate::Mode::Base;
        live.server().config().worker_num.set(1);
        assert!(native::create_pool(live.server()), "event worker pool");
        let mut caller: WorkerRecord = unsafe { core::mem::zeroed() };
        let previous = worker_globals::current_worker();
        unsafe { worker_globals::set_current_worker(&raw mut caller) };
        fail(failing);
        let started = start_reactor_processes(live.server());
        let restored = worker_globals::current_worker();
        unsafe { worker_globals::set_current_worker(previous) };
        fail(None);
        methods::destroy(crate::process_pool_native(), live.server().event_pool_ref());
        assert_eq!(started, failing.is_none(), "{failing:?}");
        assert_eq!(restored, &raw mut caller, "restore caller on {failing:?}");
    }
}
