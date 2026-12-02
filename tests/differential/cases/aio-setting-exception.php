<?php
use Swoole\Coroutine as Co;

// Object-to-int conversion warns and supplies a numeric fallback. When the
// warning handler throws, the previous pool size must survive that conversion.
Co::set(['hook_flags' => 0]);
set_error_handler(static function () {
    throw new RuntimeException('conversion failed');
});
foreach (['aio_core_worker_num', 'thread_num', 'min_thread_num'] as $key) {
    swoole_async_set(['aio_core_worker_num' => 3, 'aio_worker_num' => 3]);
    s($key, fn() => swoole_async_set([$key => new stdClass()]));
    Co\run(static function () {
        swoole_implicit_fn('aio_task', 0);
        echo 'workers=', Co::stats()['aio_worker_num'], "\n";
    });
}

// The maximum controls how far the pool can grow when several tasks overlap.
foreach (['aio_worker_num', 'max_thread_num'] as $key) {
    swoole_async_set(['aio_core_worker_num' => 1, 'aio_worker_num' => 2]);
    s($key, fn() => swoole_async_set([$key => new stdClass()]));
    Co\run(static function () {
        $jobs = [];
        for ($i = 0; $i < 4; ++$i) {
            $jobs[] = go(static fn() => swoole_implicit_fn('aio_task', ['sleep' => 0.025]));
        }
        Co::join($jobs);
        echo 'peak workers=', Co::stats()['aio_peak_worker_num'], "\n";
    });
}
restore_error_handler();
