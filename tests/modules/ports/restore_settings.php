<?php
// Failed restoration leaves the worker's existing PHP settings intact.
final class BrokenRestore {
    public function __serialize(): array { return []; }
    public function __unserialize(array $data): void {
        throw new RuntimeException('restore failed');
    }
}
$args = Swoole\Thread::getArguments();
$marker = $args[0] ?? $argv[1];
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_THREAD);
$server->set([
    'worker_num' => 1, 'reactor_num' => 1, 'log_file' => '/dev/null',
    'init_arguments' => static fn () => [$marker],
]);
$server->setting['test_payload'] = new BrokenRestore();
$before = $server->setting;
$server->on('Receive', static function () {});
$server->on('WorkerStart', static function () use ($marker) { file_put_contents($marker, 'unexpected worker'); });
$server->on('Start', static function ($server) {
    Swoole\Timer::after(100, static fn () => $server->shutdown());
});
try {
    $server->start();
} catch (Throwable $caught) {
    if (!$args) {
        throw $caught;
    }
    file_put_contents($marker, json_encode([$caught->getMessage(), $server->setting === $before]));
}
if (!$args) {
    $result = json_decode(file_get_contents($marker), true);
    if ($result !== ['restore failed', true]) {
        throw new RuntimeException('unexpected restore result: ' . json_encode($result));
    }
    echo "settings preserved\n";
}
