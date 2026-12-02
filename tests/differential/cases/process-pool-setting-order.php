<?php
use Swoole\Process\Pool;

function check_pool_settings(array $settings): void {
    $pool = new Pool(1, SWOOLE_IPC_NONE);
    s('set', fn() => $pool->set($settings));
    $pool->on('WorkerStart', static function (Pool $pool) {
        echo "unexpected worker\n";
        $pool->shutdown();
    });
    $pool->on('WorkerExit', static function () {});
    s('start', fn() => $pool->start());
}

swoole_async_set(['log_level' => SWOOLE_LOG_NONE]);
set_error_handler(static function () {
    throw new RuntimeException('conversion failed');
});
$flags = ['enable_coroutine' => true, 'enable_message_bus' => true];
// A rejected size comes after the flags: WorkerExit is allowed, then the
// message bus rejects IPC_NONE.
check_pool_settings(['max_package_size' => -1] + $flags);
// A throwing AIO option comes before the flags: WorkerExit is rejected.
check_pool_settings(['aio_worker_num' => new stdClass()] + $flags);
restore_error_handler();
