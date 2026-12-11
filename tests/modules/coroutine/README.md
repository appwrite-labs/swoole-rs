# Coroutine validation

Reference pin: `16a1cec6f3f76f36af59e3d7c2bb0b2631a42a5c`. `PINNED_TREE` below is
the pinned upstream Git checkout (`target/upstream/src`); `ARCHIVE` is the real
Rust FFI static archive. Most gates refuse an existing `--report` path.

## Upstream GoogleTests in Rust

`core-tests/src/coroutine/base.cpp` and `coroutine/file.cpp` no longer build. Their
TESTs are Rust functions in `base.rs`, one per TEST with the same inputs and expected
values, run by `hooks-system-rust` (tests/modules/hooks/system.py, which links the
case binary with the crates and system.py's static libswoole.a (the pin's thirdparty and native/'s Zend-free sources); Linux):

| Upstream TEST | Rust case |
| --- | --- |
| `coroutine_base.<name>`, all but `outer_timeout_removes_wait_timer` (27 of 28, `create` through `c_api`) | `coroutine_base.<name>` |
| `coroutine_async_file.async_file` | `coroutine_async_file.async_file`: `AsyncFile` left the build (nothing called it), so the case makes the hooked call each member made, with the TEST's inputs and expected values |

`outer_timeout_removes_wait_timer` checks that a wait's own timer is deleted when another timer ends the wait first, through `Coroutine::resume_on_timeout`. Nothing here has that entry point: the only timed-out resume is the wait's own timer (`scheduler::until`'s `timed_out`, by cid), so that case has nothing to run against.

The facade's getters are field reads over crates/corebase/src/coroutine's record, its operations
crates/corebase/src/coroutine's `suspend`, `resume`, `cancel` and
`yield_resumed(yield_timed(...))` by Rust path, plus the retained native scheduler and C API exports. `coroutine::run` and
`Coroutine::bailout` take a function and its data (`swoole_coroutine_create`,
`swr_v1_coroutine_bail`). The repo-owned
`rust_coroutine_lifetime.cancellation_copy_failure_preserves_wait` witness checked
that a throwing `CancelFunc` copy left the wait intact; it went with C++'s
`std::function` cancel callbacks, since nothing is copied now.

Upstream PHPTs for this module run in the merge tier's PHPT gate (the `phpt-*` jobs), which runs every pinned PHPT on upstream and the Cargo build. To attribute a gate regression to this module, see *Attributing a regression* in [corpus/upstream/README.md](../../../corpus/upstream/README.md).

## Source-body and ABI gates

```
python3 tools/cargo_asan.py --package swoole-rs-corebase --report OUT.json
```

- `tools/cargo_asan.py` runs corebase's unit and integration tests, including the
  coroutine module, under Rust ASan (the plain run is `corebase-unit`).
- The scheduler, coroutine state, the live map, stacks and the context switch (crates/corebase/src/coroutine)
  are covered by its Rust unit tests and, through real context switches, by
  `base.rs`'s upstream GoogleTests and the coroutine PHPT families.
- Channel is covered by `channel.rs` (crates/corebase/src/coroutine's unit tests): upstream's
  seven `coroutine_channel` TESTs from core-tests/src/coroutine/channel.cpp, one
  Rust test each (`coroutine_channel_<name>`) with the same inputs and
  assertions, and the two channel-deleting waiter cases of the former
  `lifetime.cpp`, over a thread-per-coroutine model of Swoole's coroutines and
  timers; and by the `swoole_channel_coro` and `swoole_coroutine/cancel` PHPTs. The live map lists newest first, the order `Coroutine::list()`
  shows from upstream's `std::unordered_map` (#357).

The C ABI contract is [native/coroutine/contract.md](../../../native/coroutine/contract.md).

Thread-context activation creates the shared timer owner directly, without a dummy
1 ms callback. That callback could reorder equal-deadline coroutine sleeps before
any termination was raised. The unchanged
`swoole_coroutine/memory_limit_unwind_exit.phpt` exercises ready siblings during
termination; the thread-context variant runs it alongside coroutine, channel,
scheduler and event lifecycle originals. Timer heap tie ordering is unchanged.
