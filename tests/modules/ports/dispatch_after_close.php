<?php
// A process-mode reactor thread reads two packages in one receive. The worker answers the first and
// closes the session; the dispatch function holds the second back until that close has returned, so
// the reactor always dispatches it to a session its worker has already closed.
$closed = new Swoole\Atomic(0);
$received = new Swoole\Atomic(0);
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_PROCESS);
$server->set([
    'worker_num' => 1,
    'reactor_num' => 1,
    'log_file' => '/dev/null',
    'open_eof_split' => true,
    'package_eof' => "\n",
    'dispatch_func' => function ($server, $fd, $type, $data = null) use ($closed) {
        if ($data === "second\n") {
            for ($i = 0; $i < 5000 && $closed->get() === 0; $i++) {
                usleep(1000);
            }
        }
        return 0;
    },
]);
$server->on('Receive', function ($server, $fd, $reactor, $data) use ($closed, $received) {
    $received->add(1);
    $server->send($fd, "answer to $data");
    $server->close($fd);
    $closed->set(1);
});
$server->on('Close', function () {});

$master = (new Swoole\Process(fn () => $server->start()))->start();
// The port is bound, but it only listens once the master starts its reactor.
for ($i = 0; $i < 5000 && !($socket = @stream_socket_client("tcp://127.0.0.1:{$server->port}")); $i++) {
    usleep(1000);
}
stream_set_timeout($socket, 5);
fwrite($socket, "first\nsecond\n");
$answer = stream_get_contents($socket);
echo 'closed before the second dispatch = ', json_encode($closed->get() === 1), "\n";
echo 'answer = ', json_encode($answer), "\n";
echo 'eof = ', json_encode(feof($socket)), "\n";
echo 'received = ', $received->get(), "\n";
Swoole\Process::kill($master, 15);
echo 'server exit = ', Swoole\Process::wait()['code'], "\n";
