<?php
use Swoole\Coroutine as Co;

swoole_async_set(['aio_core_worker_num' => 1, 'aio_worker_num' => 2, 'aio_max_idle_time' => 1]);
Co::set(['hook_flags' => 0, 'exit_condition' => static function () {
    $stats = Co::stats();
    echo "exit with {$stats['aio_worker_num']} worker and {$stats['aio_pending_release_worker_num']} pending\n";
    return true;
}]);
Co\run(static function () {
    $jobs = [];
    for ($i = 0; $i < 4; ++$i) {
        $jobs[] = go(static fn() => swoole_implicit_fn('aio_task', ['sleep' => 0.025]));
    }
    Co::join($jobs);

    // The pool must join the retiree even while this reactor is busy.
    $deadline = hrtime(true) + 4_000_000_000;
    while (($stats = Co::stats())['aio_released_worker_num'] === 0 || $stats['aio_pending_release_worker_num'] !== 0) {
        if (hrtime(true) >= $deadline) {
            throw new RuntimeException('pool did not finish retirement');
        }
        usleep(1000);
    }
});
