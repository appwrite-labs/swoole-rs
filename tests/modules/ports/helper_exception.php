<?php
// The library's before-start callback must leave its exception catchable.
$failure = new RuntimeException('before-start helper failed');
$server = new class('127.0.0.1', 0, SWOOLE_BASE) extends Swoole\Server {
    public function addCommand(string $name, int $accepted_process_types, callable $callback): bool {
        throw $GLOBALS['failure'];
    }
};
$server->set(['worker_num' => 1, 'log_file' => '/dev/null']);
$server->setting['admin_server'] = true;
$server->on('Receive', static function () {});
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
echo "helper exception\n";
