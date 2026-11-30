<?php
// A socket or client owns the callables of its protocol: replacing one never frees
// the old one while the socket still names it, a destructor that calls the setter
// again finds the call that replaced it complete, and every accepted connection
// holds the listener's package_length_func for itself, whatever is closed,
// replaced or freed first.
use Swoole\Coroutine;
use Swoole\Coroutine\Client;
use Swoole\Coroutine\Http\Client as HttpClient;
use Swoole\Coroutine\Socket;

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

// A length function that reads a one-byte length prefix and says who measured.
function length(string $tag, ?Closure $again = null): Closure
{
    $guard = new Guard($tag, $again);
    return function (string $data) use ($guard, $tag) {
        $GLOBALS['measured'][] = $tag;
        return 1 + ord($data[0]);
    };
}

function measured(): string
{
    $tags = implode(',', array_unique($GLOBALS['measured'] ?? []));
    $GLOBALS['measured'] = [];
    return $tags === '' ? '-' : $tags;
}

function framed(string $payload): string
{
    return chr(strlen($payload)) . $payload;
}

function listener(): Socket
{
    $socket = new Socket(AF_INET, SOCK_STREAM, 0);
    $socket->bind('127.0.0.1', 0);
    $socket->listen();
    return $socket;
}

function dial(Socket $listener): Socket
{
    $socket = new Socket(AF_INET, SOCK_STREAM, 0);
    $socket->connect('127.0.0.1', $listener->getsockname()['port'], 2);
    return $socket;
}

function protocol(Closure $length): array
{
    return ['open_length_check' => true, 'package_length_func' => $length];
}

Coroutine\run(function () {
    echo "socket setProtocol, setProtocol\n";
    $listener = listener();
    $listener->setProtocol(protocol(length('a', fn () => $listener->setProtocol(protocol(length('b'))))));
    $listener->setProtocol(protocol(length('c')));
    $peer = dial($listener);
    $conn = $listener->accept(2);
    $peer->sendAll(framed('one'));
    echo '  recvPacket ', substr($conn->recvPacket(2), 1), ' by ', measured(), "\n";

    echo "socket setProtocol three deep\n";
    $listener->setProtocol(protocol(length('d', function () use ($listener) {
        $listener->setProtocol(protocol(length('e', fn () => $listener->setProtocol(protocol(length('f'))))));
        $listener->setProtocol(protocol(length('g')));
    })));
    $listener->setProtocol(protocol(length('h')));
    $late = dial($listener);
    $second = $listener->accept(2);
    $peer->sendAll(framed('two'));
    $late->sendAll(framed('three'));
    echo '  first recvPacket ', substr($conn->recvPacket(2), 1), ' by ', measured(), "\n";
    echo '  second recvPacket ', substr($second->recvPacket(2), 1), ' by ', measured(), "\n";

    echo "close the listener, then the first connection\n";
    $listener->close();
    unset($listener);
    gc_collect_cycles();
    $late->sendAll(framed('four'));
    echo '  second recvPacket ', substr($second->recvPacket(2), 1), ' by ', measured(), "\n";
    $conn->close();
    unset($conn);
    $late->sendAll(framed('five'));
    echo '  second recvPacket ', substr($second->recvPacket(2), 1), ' by ', measured(), "\n";
    echo "the connection replaces its own\n";
    $second->setProtocol(protocol(length('i', fn () => $second->setProtocol(protocol(length('j'))))));
    $second->setProtocol(protocol(length('k')));
    $late->sendAll(framed('six'));
    echo '  second recvPacket ', substr($second->recvPacket(2), 1), ' by ', measured(), "\n";
    $second->close();
    unset($second, $peer, $late);
    gc_collect_cycles();

    echo "concurrent connections, closed in each order\n";
    foreach ([[0, 1, 2], [2, 1, 0], [1, 2, 0]] as $order) {
        $listener = listener();
        $listener->setProtocol(protocol(length('l')));
        $peers = $conns = [];
        foreach ([0, 1, 2] as $index) {
            $peers[$index] = dial($listener);
            $conns[$index] = $listener->accept(2);
            if ($index === 0) {
                // Later connections take the new one; the first keeps the one it took.
                $listener->setProtocol(protocol(length('m')));
            }
        }
        $replies = [];
        foreach ($order as $step => $index) {
            foreach ($conns as $other => $open) {
                $peers[$other]->sendAll(framed("p$other"));
                $replies[] = substr($open->recvPacket(2), 1) . ':' . measured();
            }
            $conns[$index]->close();
            unset($conns[$index]);
            if ($step === 0) {
                $listener->close();
                unset($listener);
            }
            gc_collect_cycles();
        }
        echo '  ', implode(' ', $replies), "\n";
        unset($peers);
    }

    echo "client side\n";
    $listener = listener();
    Coroutine::create(function () use ($listener) {
        while ($conn = $listener->accept(2)) {
            Coroutine::create(function () use ($conn) {
                while (($data = $conn->recv(1024, 2)) !== '' && $data !== false) {
                    $conn->sendAll($data);
                }
            });
        }
    });
    $port = $listener->getsockname()['port'];
    $socket = new Socket(AF_INET, SOCK_STREAM, 0);
    $socket->setProtocol(protocol(length('n', fn () => $socket->setProtocol(protocol(length('o'))))));
    $socket->connect('127.0.0.1', $port, 2);
    $socket->setProtocol(protocol(length('p')));
    $socket->sendAll(framed('seven'));
    echo '  socket recvPacket ', substr($socket->recvPacket(2), 1), ' by ', measured(), "\n";
    $socket->close();
    unset($socket);

    $client = new Client(SWOOLE_SOCK_TCP);
    $client->set(protocol(length('q', fn () => $client->set(protocol(length('r'))))));
    $client->set(protocol(length('s')));
    $client->connect('127.0.0.1', $port, 2);
    $client->send(framed('eight'));
    echo '  client recv ', substr($client->recv(2), 1), ' by ', measured(), "\n";
    $client->set(protocol(length('t', fn () => $client->set(protocol(length('u'))))));
    $client->set(protocol(length('v')));
    $client->send(framed('nine'));
    echo '  client recv ', substr($client->recv(2), 1), ' by ', measured(), "\n";
    $client->close();
    unset($client);
    gc_collect_cycles();
    $listener->close();

    echo "http client write_func\n";
    $listener = listener();
    Coroutine::create(function () use ($listener) {
        while ($conn = $listener->accept(2)) {
            Coroutine::create(function () use ($conn) {
                while (($data = $conn->recv(1024, 2)) !== '' && $data !== false) {
                    $conn->sendAll("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
                }
            });
        }
    });
    $client = new HttpClient('127.0.0.1', $listener->getsockname()['port']);
    $write = function (string $tag, ?Closure $again = null): Closure {
        $guard = new Guard($tag, $again);
        return function (HttpClient $client, string $data) use ($guard, $tag) {
            echo "  $data written by $tag\n";
        };
    };
    $client->set(['write_func' => $write('w', fn () => $client->set(['write_func' => $write('x')]))]);
    $client->set(['write_func' => $write('y')]);
    $client->get('/');
    $client->set(['write_func' => $write('z', fn () => $client->set(['write_func' => $write('last')]))]);
    $client->set(['write_func' => $write('end')]);
    $client->get('/');
    $client->close();
    unset($client);
    gc_collect_cycles();
    $listener->close();
    echo "done\n";
});
