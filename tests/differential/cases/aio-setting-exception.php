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
restore_error_handler();
