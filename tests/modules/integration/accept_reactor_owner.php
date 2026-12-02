<?php
// The pinned tests/swoole_server/accept_reactor_owner.phpt with its onClose count synchronized
// (#6012): the same 128 clients against a SWOOLE_PROCESS server with two reactors, each
// connection's reactor owner checked, each closed from onConnect, and both counts exactly 128.
// The original asserts the close count as soon as every client has read EOF, but both engines
// defer an active close's PHP onClose past the transport's retirement (v6.3.0
// ext-src/swoole_server.cc:1885, crates/phpserver/src/dispatch.rs), so EOF doesn't order it:
// under TSan the original once counted 127. Here the parent waits, bounded, for the last
// onClose before asserting the same exact counts.
use Swoole\Atomic;
use Swoole\Coroutine;
use Swoole\Coroutine\Client;
use Swoole\Server;
use function Swoole\Coroutine\run;
use function Swoole\Coroutine\go;

const CONNECTIONS = 128;
$connects = new Atomic();
$closes = new Atomic();
$probe = stream_socket_server('tcp://127.0.0.1:0');
$port = (int) substr(strrchr(stream_socket_get_name($probe, false), ':'), 1);
fclose($probe);
$ready = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, STREAM_IPPROTO_IP);
$server = new Swoole\Process(function () use ($port, $ready, $connects, $closes) {
    $server = new Server('127.0.0.1', $port, SWOOLE_PROCESS);
    $server->set([
        'worker_num' => 2,
        'reactor_num' => 2,
        'enable_delay_receive' => true,
        'log_file' => '/dev/null',
    ]);
    $server->on('workerStart', function (Server $server, int $worker) use ($ready) {
        if ($worker === 0) {
            fwrite($ready[1], "ready\n");
        }
    });
    $server->on('connect', function (Server $server, int $fd, int $reactor) use ($connects) {
        $info = $server->getClientInfo($fd);
        assert($info['reactor_id'] === $reactor);
        assert($info['socket_fd'] % 2 === $reactor);
        assert($server->send($fd, json_encode($info) . "\n") === true);
        $connects->add();
        assert($server->close($fd) === true);
    });
    $server->on('close', function () use ($closes) { $closes->add(); });
    $server->on('receive', function () { assert(false, 'receive must remain delayed'); });
    $server->start();
}, false, 0);
$server->start();
// Stopped however the client ends, so a failed assertion doesn't leave it holding stdout.
register_shutdown_function(function () use ($server) {
    Swoole\Process::kill($server->pid, SIGTERM);
    Swoole\Process::wait();
});
assert(fgets($ready[0]) === "ready\n");

run(function () use ($port) {
    $clients = [];
    for ($i = 0; $i < CONNECTIONS; $i++) {
        $clients[] = go(function () use ($port) {
            $client = new Client(SWOOLE_SOCK_TCP);
            $client->set(['open_eof_check' => true, 'package_eof' => "\n"]);
            assert($client->connect('127.0.0.1', $port, 5) === true);
            $identity = json_decode($client->recv(), true);
            assert($identity['socket_fd'] % 2 === $identity['reactor_id']);
            assert($client->recv() === '');
            $client->close();
        });
    }
    Coroutine::join($clients);
});
// The synchronization the original lacks: every onClose has finished, within 5 s.
for ($deadline = microtime(true) + 5; $closes->get() < CONNECTIONS && microtime(true) < $deadline;) {
    usleep(1000);
}
assert($connects->get() === CONNECTIONS);
assert($closes->get() === CONNECTIONS);
echo "DONE\n";
