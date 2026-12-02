<?php
use Swoole\Process\Pool;

swoole_async_set(['log_level' => SWOOLE_LOG_NONE]);
$pool = new Pool(1, SWOOLE_IPC_NONE);
s('set', fn() => $pool->set([
    'max_package_size' => -1,
    'enable_coroutine' => true,
    'enable_message_bus' => true,
]));
// With both earlier options applied, WorkerExit is allowed, then the message
// bus rejects IPC_NONE. A worker should never need to run in this case.
$pool->on('WorkerStart', static function (Pool $pool) {
    echo "unexpected worker\n";
    $pool->shutdown();
});
$pool->on('WorkerExit', static function () {});
s('start', fn() => $pool->start());
