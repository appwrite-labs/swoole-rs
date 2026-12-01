# Zend tests

`cargo test -p swoole-rs-zend --test allocator` exercises the production `Emalloc`
implementation with a checked allocation shim: zero-sized and unsupported-alignment
requests, one boxed drop/raw handoff, and Vec growth/shrink with preserved contents
and no outstanding allocations. It compiles the allocator source without linking the Zend crate, so PHP-enabled
workspace builds cannot pull in the real allocator alongside the shim. It does not
run Zend itself.

`run.py` compares real PHP warning-handler bailouts and memory-limit behavior
against pinned upstream. Timer/coroutine/stdlib original PHPTs exercise the request
allocator's callable arguments, mock fiber contexts and stdext call records.

`zend-lifetimes` ([test_lifetimes.py](../integration/test_lifetimes.py), Cargo build,
every run) runs `lifetimes/`: see [the integration README](../integration/README.md).
`server_dispatch` checks collection of a Server/dispatch-closure cycle, live
callback use, and replacement whose destructor reenters `Server::set()`. It clears
the independent reference in `Co::getOptions()` before checking collection, and
asserts that replaced and final callables are each released once. The original
server-port `callback_gc` and server `dispatch_func`/`dispatch_func_memory_leak`
PHPTs continue to exercise the unchanged PHP contract and real dispatch calls.
