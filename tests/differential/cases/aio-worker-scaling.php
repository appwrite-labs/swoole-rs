<?php
use Swoole\Coroutine as Co;

// One core worker and room for a second: four tasks at once grow the pool, and the
// extra worker retires after a second idle.
swoole_async_set(['aio_core_worker_num' => 1, 'aio_worker_num' => 2, 'aio_max_idle_time' => 1]);
Co::set(['hook_flags' => 0]);
Co\run(static function () {
    $jobs = [];
    for ($i = 0; $i < 4; ++$i) {
        $jobs[] = go(static fn() => swoole_implicit_fn('aio_task', ['sleep' => 0.025]));
    }
    Co::join($jobs);

    // The release is counted on this thread, when the reactor joins the retired worker.
    $deadline = hrtime(true) + 8_000_000_000;
    while (Co::stats()['aio_released_worker_num'] === 0) {
        if (hrtime(true) >= $deadline) {
            throw new RuntimeException('worker was not released');
        }
        Co::sleep(0.01);
    }
    $stats = Co::stats();
    foreach (['worker_num', 'peak_worker_num', 'created_worker_num', 'released_worker_num', 'scale_up_count', 'scale_down_count'] as $name) {
        echo $name, '=', $stats['aio_' . $name], "\n";
    }
});
