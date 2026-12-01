<?php
// A queued close from a length callback must drain its output without dispatching input.
$ready = new Swoole\Atomic(0);
$measured = new Swoole\Atomic(0);
$received = new Swoole\Atomic(0);
$closed = new Swoole\Atomic(0);
$fd = 0;
$payload = str_repeat('queued-output:', 300000);
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_BASE);
$server->set([
    'worker_num' => 1,
    'enable_coroutine' => false,
    'log_file' => '/dev/null',
    'open_length_check' => true,
    'package_max_length' => 1024,
    'kernel_socket_send_buffer_size' => 8192,
    'socket_buffer_size' => 8 * 1024 * 1024,
    'output_buffer_size' => 8 * 1024 * 1024,
    'package_length_func' => function ($data) use ($server, &$fd, $measured, $payload) {
        $index = $measured->add(1) - 1;
        if (!$server->send($fd, $payload) || $server->getClientInfo($fd)['send_queued_bytes'] === 0) {
            throw new RuntimeException('callback did not queue output');
        }
        if (!$server->close($fd)) {
            throw new RuntimeException('callback close failed');
        }
        return [-1, 0, 2, 65536][$index];
    },
]);
$server->on('WorkerStart', fn () => $ready->set(1));
$server->on('Connect', function ($server, $session) use (&$fd) { $fd = $session; });
$server->on('Receive', fn () => $received->add(1));
$server->on('Close', fn () => $closed->add(1));
$master = (new Swoole\Process(fn () => $server->start()))->start();
try {
    for ($i = 0; $i < 5000 && !$ready->get(); $i++) { usleep(1000); }
    if (!$ready->get()) { throw new RuntimeException('worker did not start'); }
    foreach ([-1, 0, 2, 65536] as $length) {
        $client = stream_socket_client("tcp://127.0.0.1:{$server->port}");
        stream_set_timeout($client, 5);
        fwrite($client, 'ab');
        if (@stream_get_contents($client) !== $payload) {
            throw new RuntimeException('queued output was truncated');
        }
        echo "$length: measured=", $measured->get(), ' received=', $received->get(),
            ' closed=', $closed->get(), ' eof=', (int) feof($client), "\n";
        fclose($client);
    }
} finally {
    Swoole\Process::kill($master, SIGTERM);
    $exit = Swoole\Process::wait();
    if ($exit['code'] !== 0 || $exit['signal'] !== 0) {
        throw new RuntimeException('server did not exit cleanly');
    }
}
