<?php
// v6.3.0's Pool::set applies enable_coroutine before max_package_size, so a rejected
// size still leaves the pool's workers starting in a coroutine; and it returns once an
// AIO option's conversion raised, before enable_coroutine (#6055).
$master = getmypid();
function stop_master(int $master): void {
    while (is_dir("/proc/$master") && !preg_match('/\) S /', (string) @file_get_contents("/proc/$master/stat"))) {
        usleep(1000);
    }
    Swoole\Process::kill($master, SIGTERM);
}
function run_pool(array $settings, int $master): void {
    $pool = new Swoole\Process\Pool(1);
    set_error_handler(static function (int $level, string $message): bool {
        throw new ErrorException($message, 0, $level);
    });
    s('set', fn() => $pool->set($settings));
    restore_error_handler();
    $pool->on('workerStart', static function (Swoole\Process\Pool $pool, int $id) use ($master) {
        echo '  coroutine=', var_export(Swoole\Coroutine::getCid() > 0, true), "\n";
        stop_master($master);
        sleep(5);
    });
    s('start', fn() => $pool->start());
}
run_pool(['enable_coroutine' => true, 'max_package_size' => -1], $master);
run_pool(['aio_worker_num' => new stdClass, 'enable_coroutine' => true], $master);
echo "after\n";
