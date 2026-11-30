<?php
// Replacing a callable a Server or Port stores never frees the old one while a slot
// still names it, and a destructor that calls the same API again finds the call
// that replaced it complete. Each case replaces callables whose destructors call
// on() or set() again, then serves both ports: the reply names the receive
// callback and the package_length_func that ran, which are the ones getCallback()
// and `setting` report.
use Swoole\Coroutine\Client;
use Swoole\Process;
use Swoole\Server;
use Swoole\Server\Port;

final class Guard
{
    public function __construct(private string $tag, private ?Closure $again)
    {
    }

    public function __destruct()
    {
        echo "  destruct {$this->tag}\n";
        if ($again = $this->again) {
            $this->again = null;
            $again();
        }
    }
}

function receive(string $tag, ?Closure $again = null): Closure
{
    $guard = new Guard($tag, $again);
    return function (Server $server, int $fd, int $reactor, string $data) use ($guard, $tag) {
        $server->send($fd, "$tag/{$GLOBALS['measured']}");
    };
}

function length(string $tag, ?Closure $again = null): Closure
{
    $guard = new Guard($tag, $again);
    return function (string $data) use ($guard, $tag) {
        $GLOBALS['measured'] = $tag;
        return strlen($data);
    };
}

function shutdown(string $tag, ?Closure $again = null): Closure
{
    $guard = new Guard($tag, $again);
    return function () use ($guard, $tag) {
        echo "  shutdown by $tag\n";
    };
}

function tag(mixed $callable): string
{
    return $callable instanceof Closure ? (new ReflectionFunction($callable))->getStaticVariables()['tag'] : get_debug_type($callable);
}

function report(string $label, Server $server, Port $port): void
{
    echo "  $label: main ", tag($server->getCallback('receive')), '/', tag($server->ports[0]->setting['package_length_func'] ?? null),
        ' port ', tag($port->getCallback('receive')), '/', tag($port->setting['package_length_func'] ?? null),
        ' shutdown ', tag($server->getCallback('shutdown')), "\n";
}

$cases = [
    'none' => function (Server $server, Port $port) {
    },
    'port on, on' => function (Server $server, Port $port) {
        $port->on('receive', receive('a', fn () => $port->on('receive', receive('b'))));
        $port->on('receive', receive('c'));
    },
    'port on, on, on' => function (Server $server, Port $port) {
        $port->on('receive', receive('a', function () use ($port) {
            $port->on('receive', receive('b', fn () => $port->on('receive', receive('c'))));
            $port->on('receive', receive('d'));
        }));
        $port->on('receive', receive('e'));
    },
    'port on, clear' => function (Server $server, Port $port) {
        $port->on('receive', receive('a', fn () => @$port->on('receive', null)));
        $port->on('receive', receive('b'));
    },
    'port set, set' => function (Server $server, Port $port) {
        $port->set(['package_length_func' => length('a', fn () => $port->set(['package_length_func' => length('b')]))]);
        $port->set(['package_length_func' => length('c')]);
    },
    'port set, set, set' => function (Server $server, Port $port) {
        $port->set(['package_length_func' => length('a', function () use ($port) {
            $port->set(['package_length_func' => length('b', fn () => $port->set(['package_length_func' => length('c')]))]);
            $port->set(['package_length_func' => length('d')]);
        })]);
        $port->set(['package_length_func' => length('e')]);
    },
    'port set, null' => function (Server $server, Port $port) {
        $port->set(['package_length_func' => length('a', fn () => $port->set(['package_length_func' => null]))]);
        $port->set(['package_length_func' => length('b')]);
    },
    'port on, set' => function (Server $server, Port $port) {
        $port->on('receive', receive('a', fn () => $port->set(['package_length_func' => length('b')])));
        $port->on('receive', receive('c'));
    },
    'port set, on' => function (Server $server, Port $port) {
        $port->set(['package_length_func' => length('a', fn () => $port->on('receive', receive('b')))]);
        $port->set(['package_length_func' => length('c')]);
    },
    'server on, on' => function (Server $server, Port $port) {
        $server->on('receive', receive('a', fn () => $server->on('receive', receive('b'))));
        $server->on('receive', receive('c'));
        $server->on('shutdown', shutdown('a', fn () => $server->on('shutdown', shutdown('b'))));
        $server->on('shutdown', shutdown('c'));
    },
    'server on, on, on' => function (Server $server, Port $port) {
        $server->on('shutdown', shutdown('a', function () use ($server) {
            $server->on('shutdown', shutdown('b', fn () => $server->on('shutdown', shutdown('c'))));
            $server->on('shutdown', shutdown('d'));
        }));
        $server->on('shutdown', shutdown('e'));
    },
    'server on, clear' => function (Server $server, Port $port) {
        $server->on('shutdown', shutdown('a', fn () => @$server->on('shutdown', null)));
        $server->on('shutdown', shutdown('b'));
    },
    'server set, set' => function (Server $server, Port $port) {
        $server->set(['package_length_func' => length('a', fn () => $server->set(['package_length_func' => length('b')]))]);
        $server->set(['package_length_func' => length('c')]);
    },
    'server set, set, set' => function (Server $server, Port $port) {
        $server->set(['package_length_func' => length('a', function () use ($server) {
            $server->set(['package_length_func' => length('b', fn () => $server->set(['package_length_func' => length('c')]))]);
            $server->set(['package_length_func' => length('d')]);
        })]);
        $server->set(['package_length_func' => length('e')]);
    },
    'server on, set' => function (Server $server, Port $port) {
        $server->on('shutdown', shutdown('a', fn () => $server->set(['package_length_func' => length('b')])));
        $server->on('shutdown', shutdown('c'));
    },
    'server set, on' => function (Server $server, Port $port) {
        $server->set(['package_length_func' => length('a', fn () => $server->on('receive', receive('b')))]);
        $server->set(['package_length_func' => length('c')]);
    },
    'server set, port set' => function (Server $server, Port $port) {
        $server->set(['package_length_func' => length('a', fn () => $server->ports[0]->set(['package_length_func' => length('b')]))]);
        $server->set(['package_length_func' => length('c')]);
    },
    // Callables in a cycle with their server go in a collection, where each
    // destructor calls on() and set() on the objects being collected.
    'collected' => function (Server $server, Port $port) {
        $port->on('receive', receive('a', fn () => $port->on('receive', receive('b'))));
        $port->set(['package_length_func' => length('a', fn () => $port->set(['package_length_func' => length('b')]))]);
        $server->on('shutdown', shutdown('a', fn () => $server->on('shutdown', shutdown('b'))));
    },
    // Callables only their slot holds go as their server is released, which is
    // still live: on() and set() from their destructors take, and what they
    // install goes with the server too.
    'released' => function (Server $server, Port $port) {
        $weak = [WeakReference::create($server), WeakReference::create($port)];
        $port->on('receive', receive('a', function () use ($weak) {
            echo '  port on: ', json_encode($weak[1]->get()->on('receive', receive('b'))), "\n";
            echo '  port set: ', json_encode($weak[1]->get()->set(['package_length_func' => length('b')])), "\n";
        }));
        $server->on('shutdown', shutdown('a', function () use ($weak) {
            echo '  server on: ', json_encode($weak[0]->get()->on('shutdown', shutdown('b'))), "\n";
            echo '  server listen: ', get_debug_type($weak[0]->get()->listen('127.0.0.1', 0, SWOOLE_SOCK_TCP)), "\n";
        }));
        (new ReflectionProperty($port, 'onReceive'))->setValue($port, null);
        (new ReflectionProperty($server, 'onShutdown'))->setValue($server, null);
    },
];

function run(string $name, Closure $case): void
{
    echo "$name\n";
    $server = new Server('127.0.0.1', 0, SWOOLE_BASE);
    $server->set(['worker_num' => 1, 'log_file' => '/dev/null', 'open_length_check' => true, 'package_length_func' => length('main')]);
    $server->on('receive', receive('main'));
    $server->on('shutdown', shutdown('main'));
    $port = $server->listen('127.0.0.1', 0, SWOOLE_SOCK_TCP);
    $port->set(['open_length_check' => true, 'package_length_func' => length('port')]);
    $port->on('receive', receive('port'));
    $case($server, $port);
    gc_collect_cycles();
    report('holds', $server, $port);
    $numbers = [$server->port, $port->port];
    $server->on('workerStart', function (Server $server) use ($numbers) {
        Swoole\Coroutine::create(function () use ($server, $numbers) {
            $replies = [];
            foreach ($numbers as $number) {
                $client = new Client(SWOOLE_SOCK_TCP);
                $client->connect('127.0.0.1', $number, 2);
                $client->send('ping');
                $replies[] = $client->recv(2);
                $client->close();
            }
            echo '  served: main ', $replies[0], ' port ', $replies[1], "\n";
            $server->shutdown();
        });
    });
    $server->start();
    echo "  destroy\n";
    unset($server, $port, $case);
    echo "  collect\n";
    gc_collect_cycles();
    echo "  done\n";
}

foreach ($cases as $name => $case) {
    $process = new Process(fn () => run($name, $case));
    $process->start();
    $status = Process::wait();
    echo "  exit {$status['code']} signal {$status['signal']}\n";
}
