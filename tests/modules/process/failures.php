<?php
swoole_async_set(['enable_coroutine' => false, 'log_level' => SWOOLE_LOG_NONE]);

function check(bool $condition, string $message): void {
    if (!$condition) {
        throw new RuntimeException($message);
    }
}

switch ($argv[1]) {
case 'callback':
    $pool = new Swoole\Process\Pool(1);
    $kept = false;
    $pool->on('WorkerStart', static function () {});
    $pool->on('Start', static function ($pool) use (&$kept) {
        $kept = true;
        $pool->shutdown();
    });
    set_error_handler(static fn() => true);
    try {
        check($pool->on('Start', 'missing_process_pool_callback') === false, 'invalid callback accepted');
    } finally {
        restore_error_handler();
    }
    $pool->start();
    check($kept, 'invalid callback discarded the previous handler');
    break;

case 'pipe':
    $process = (new ReflectionClass(Swoole\Process::class))->newInstanceWithoutConstructor();
    $limits = posix_getrlimit();
    check(posix_setrlimit(POSIX_RLIMIT_NOFILE, 0, $limits['hard openfiles']), 'set descriptor limit');
    $failed = false;
    try {
        $process->__construct(static function () {}, false, 2);
    } catch (Swoole\Exception $error) {
        $failed = true;
    } finally {
        check(posix_setrlimit(POSIX_RLIMIT_NOFILE, $limits['soft openfiles'], $limits['hard openfiles']), 'restore descriptor limit');
    }
    check($failed, 'pipe creation must fail');
    $process->__construct(static function () {}, false, 2);
    check($process->pipe > 0, 'failed construction must allow a successful retry');
    break;

case 'listen':
    $path = tempnam(sys_get_temp_dir(), 'swr-listen-');
    $pool = new Swoole\Process\Pool(1, SWOOLE_IPC_SOCKET);
    try {
        check(!$pool->listen('unix:' . $path), 'regular file must prevent binding');
        check(is_file($path), 'failed listen must preserve the file');
        unlink($path);
        check($pool->listen('unix:' . $path), 'listen retry');
        check(!$pool->listen('127.0.0.1', 0), 'second listen must be refused');
        unset($pool);
        check(!file_exists($path), 'destroy must remove the original Unix socket');
    } finally {
        unset($pool);
        if (file_exists($path)) {
            unlink($path);
        }
    }
    break;

case 'worker-stop':
case 'message-worker-stop':
    $starts = new Swoole\Atomic();
    $firstPid = new Swoole\Atomic();
    $stoppedPid = new Swoole\Atomic();
    $pool = new Swoole\Process\Pool(1, SWOOLE_IPC_UNIXSOCK);
    $pool->set(['enable_message_bus' => $argv[1] === 'message-worker-stop']);
    $pool->on('WorkerStart', static function ($pool) use ($starts, $firstPid) {
        if ($starts->add() === 1) {
            $firstPid->set(getmypid());
            putenv('SWR_TEST_STOP_BEFORE_POLL=1');
        } else {
            check(getmypid() !== $firstPid->get(), 'worker must restart with a new pid');
            $pool->shutdown();
        }
    });
    $pool->on('WorkerStop', static function () use ($stoppedPid, $firstPid) {
        if (getmypid() === $firstPid->get()) {
            $stoppedPid->set(getmypid());
        }
    });
    $pool->on('Message', static function () { throw new RuntimeException('unexpected message'); });
    $pool->start();
    check($starts->get() === 2, 'pool must reap and restart the stopped worker once');
    check($stoppedPid->get() === $firstPid->get(), 'first worker must finish its stop callback');
    check(!posix_kill($firstPid->get(), 0), 'first worker must have been reaped');
    break;

case 'flags':
    $path = tempnam(sys_get_temp_dir(), 'swr-flags-');
    unlink($path);
    $pool = new Swoole\Process\Pool(1, SWOOLE_IPC_SOCKET);
    putenv('SWR_TEST_FAIL_FCNTL=1');
    $failed = false;
    try {
        $pool->listen('unix:' . $path);
    } catch (Swoole\Exception $error) {
        $failed = $error->getMessage() === 'failed to set socket nonblock' && $error->getCode() === 5;
    } finally {
        putenv('SWR_TEST_FAIL_FCNTL');
    }
    check($failed, 'descriptor setup must report EIO as an exception');
    check(!file_exists($path), 'failed descriptor setup must immediately clean up the listener');
    check($pool->listen('unix:' . $path), 'descriptor setup failure must allow a successful retry');
    unset($pool);
    check(!file_exists($path), 'destroy must clean up the retried listener');
    break;

default:
    throw new RuntimeException('unknown case');
}
echo "OK\n";
