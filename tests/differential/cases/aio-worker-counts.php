<?php
use Swoole\Coroutine as Co;

swoole_async_set(['aio_core_worker_num' => 1, 'aio_worker_num' => 1]);
function workerCounts() {
    $stats = Co::stats();
    foreach (['peak_worker_num', 'created_worker_num', 'released_worker_num', 'scale_up_count', 'scale_down_count'] as $name) {
        echo $name, '=', $stats['aio_' . $name], "\n";
    }
}

workerCounts();
for ($run = 0; $run < 2; ++$run) {
    Co\run(static function () {
        swoole_implicit_fn('aio_task', 0);
        workerCounts();
    });
}
