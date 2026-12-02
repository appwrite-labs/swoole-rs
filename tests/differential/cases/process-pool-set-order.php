<?php
// v6.3.0's Pool::set applies enable_coroutine before max_package_size, so a rejected
// size still leaves the pool's workers starting in a coroutine (#6055).
$master = getmypid();
function stop_master(int $master): void {
    while (is_dir("/proc/$master") && !preg_match('/\) S /', (string) @file_get_contents("/proc/$master/stat"))) {
        usleep(1000);
    }
    Swoole\Process::kill($master, SIGTERM);
}
$pool = new Swoole\Process\Pool(1);
s('set', fn() => $pool->set(['enable_coroutine' => true, 'max_package_size' => -1]));
$pool->on('workerStart', static function (Swoole\Process\Pool $pool, int $id) use ($master) {
    echo '  coroutine=', var_export(Swoole\Coroutine::getCid() > 0, true), "\n";
    stop_master($master);
    sleep(5);
});
s('start', fn() => $pool->start());
echo "after\n";
