<?php
use Swoole\Coroutine as Co;

// v6.3.0 stops at an option whose conversion raised (zend::setting::get_long), so the
// value isn't applied (#6055). An object converts to 1 with a warning, which this
// handler turns into an exception: the AIO pool keeps room for its second worker.
swoole_async_set(['aio_core_worker_num' => 1, 'aio_worker_num' => 2, 'aio_max_idle_time' => 1]);
set_error_handler(static function (int $level, string $message): bool {
    throw new ErrorException($message, 0, $level);
});
s('async_set', fn() => swoole_async_set(['aio_worker_num' => new stdClass]));
restore_error_handler();
Co::set(['hook_flags' => 0]);
Co\run(static function () {
    $jobs = [];
    for ($i = 0; $i < 4; ++$i) {
        $jobs[] = go(static fn() => swoole_implicit_fn('aio_task', ['sleep' => 0.025]));
    }
    Co::join($jobs);
    echo 'peak_worker_num=', Co::stats()['aio_peak_worker_num'], "\n";
});
