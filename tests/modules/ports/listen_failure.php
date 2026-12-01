<?php
// No PHP worker may start while listen() is still failing in the master.
$args = Swoole\Thread::getArguments();
if ($args) {
    file_put_contents($args[0], 'worker started');
}
$marker = $argv[1] ?? $args[0];
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_THREAD);
$server->set([
    'worker_num' => 1, 'reactor_num' => 1, 'log_file' => '/dev/null',
    'init_arguments' => static fn () => [$marker],
]);
$server->on('Receive', static function () {});
$server->on('WorkerStart', static function ($server) { $server->shutdown(); });
try {
    $server->start();
    throw new RuntimeException('listen failure did not throw');
} catch (Swoole\Exception $caught) {
    echo "listen failed\n";
}
