<?php
// A settings serialization exception must stop before any manager or worker starts.
final class BrokenSetting {
    public function __serialize(): array {
        throw $GLOBALS['failure'];
    }
}
$failure = new RuntimeException('settings serialization failed');
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_THREAD);
$server->set(['worker_num' => 1, 'reactor_num' => 1, 'log_file' => '/dev/null']);
$server->setting['test_payload'] = new BrokenSetting();
$server->on('Receive', static function () {});
$server->on('Start', static function () { echo "unexpected start\n"; });
$server->on('WorkerStart', static function ($server) {
    echo "unexpected worker\n";
    $server->shutdown();
});
try {
    $server->start();
    throw new RuntimeException('start did not throw');
} catch (Throwable $caught) {
    if ($caught !== $failure) {
        throw $caught;
    }
}
echo "original exception\n";
