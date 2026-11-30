<?php
// A Swoole\Server\Port lives as long as its Server, whatever PHP does to
// $server->ports. Each case builds a server with two extra ports, drops every PHP
// reference to them, rewrites $server->ports, then configures, listens again,
// starts, serves each port and shuts down, rewriting and collecting at each step.
use Swoole\Coroutine\Client;
use Swoole\Process;
use Swoole\Server;

function rewrite(Server $server, string $case): void
{
    match ($case) {
        'kept' => null,
        'empty' => $server->ports = [],
        'unset' => (function () use ($server) { unset($server->ports[1]); })(),
        'element' => $server->ports[1] = 'text',
        'null' => $server->ports = null,
        'scalar' => $server->ports = 7,
        'object' => $server->ports = new stdClass(),
    };
    gc_collect_cycles();
}

function shape(mixed $ports): string
{
    if (!is_array($ports)) {
        return get_debug_type($ports);
    }
    $kinds = array_map(fn ($port) => $port instanceof Server\Port ? 'Port' : get_debug_type($port), $ports);
    return '[' . implode(',', $kinds) . ']';
}

function run(string $case, int $mode): void
{
    $server = new Server('127.0.0.1', 0, $mode);
    $server->set(['worker_num' => 1, 'log_file' => '/dev/null']);
    $numbers = [$server->port];
    foreach (['one', 'two'] as $name) {
        $port = $server->listen('127.0.0.1', 0, SWOOLE_SOCK_TCP);
        $port->set(['open_length_check' => true, 'package_length_func' => fn (string $data) => strlen($data)]);
        $port->on('receive', fn ($server, $fd, $reactor, $data) => $server->send($fd, "$name:$data"));
        $numbers[] = $port->port;
    }
    unset($port);
    rewrite($server, $case);
    echo "$case: ports ", shape($server->ports), "\n";
    $server->set(['max_wait_time' => 1]);
    $server->on('receive', fn ($server, $fd, $reactor, $data) => $server->send($fd, "main:$data"));
    $late = $server->listen('127.0.0.1', 0, SWOOLE_SOCK_TCP);
    $late->on('receive', fn ($server, $fd, $reactor, $data) => $server->send($fd, "late:$data"));
    $numbers[] = $late->port;
    unset($late);
    echo "$case: after listen ", shape($server->ports), "\n";
    rewrite($server, $case);
    $server->on('workerStart', function (Server $server) use ($numbers, $case) {
        Swoole\Coroutine::create(function () use ($server, $numbers, $case) {
            $replies = [];
            foreach ($numbers as $number) {
                // A worker can start before its master serves the ports.
                for ($reply = '', $tries = 0; $reply == '' && $tries < 50; $tries++) {
                    $client = new Client(SWOOLE_SOCK_TCP);
                    $client->connect('127.0.0.1', $number, 2);
                    $client->send('ping');
                    $reply = $client->recv(2);
                    $client->close();
                    $reply == '' && Swoole\Coroutine::sleep(0.05);
                }
                $replies[] = $reply;
                rewrite($server, $case);
            }
            echo "$case: ", implode(' ', $replies), "\n";
            $server->shutdown();
        });
    });
    $server->on('shutdown', fn (Server $server) => rewrite($server, $case));
    $server->start();
    rewrite($server, $case);
    unset($server);
    gc_collect_cycles();
    echo "$case: destroyed\n";
}

// A Port PHP still holds once its Server is gone names no server: its properties
// read, and a method that needs the server is a fatal error.
function outlived(): void
{
    ini_set('log_errors', '0');
    ini_set('display_errors', '0');
    register_shutdown_function(fn () => print(error_get_last()['message'] . "\n"));
    $server = new Server('127.0.0.1', 0, SWOOLE_BASE);
    $port = $server->listen('127.0.0.1', 0, SWOOLE_SOCK_TCP);
    $port->on('receive', fn () => null);
    $connections = $port->connections;
    unset($server);
    gc_collect_cycles();
    echo 'outlived: ', get_debug_type($port->getCallback('receive')), ' ', count($connections), "\n";
    $port->on('receive', fn () => null);
}

$runs = [fn () => outlived()];
foreach ([SWOOLE_BASE, SWOOLE_PROCESS] as $mode) {
    foreach (['kept', 'empty', 'unset', 'element', 'null', 'scalar', 'object'] as $case) {
        $runs[] = fn () => run($case, $mode);
    }
}
foreach ($runs as $run) {
    $process = new Process($run);
    $process->start();
    $status = Process::wait();
    echo "exit {$status['code']} signal {$status['signal']}\n";
}
