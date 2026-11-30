<?php
// Every connection a coroutine server accepts owns the listener's protocol
// callables for itself: Coroutine\Server and Coroutine\Http\Server serve
// sequential and concurrent connections with a package_length_func set, the
// connections close in different orders, and the server is shut down and freed
// while some are still open.
use Swoole\Coroutine;
use Swoole\Coroutine\Client;
use Swoole\Coroutine\Http\Client as HttpClient;
use Swoole\Coroutine\Server\Connection;

final class Guard
{
    public function __construct(private string $tag)
    {
    }

    public function __destruct()
    {
        echo "  destruct {$this->tag}\n";
    }
}

// A length function that reads a one-byte length prefix and counts its calls.
function length(string $tag): Closure
{
    $guard = new Guard($tag);
    return function (string $data) use ($guard, $tag) {
        $GLOBALS['measured'][$tag] = true;
        return 1 + ord($data[0]);
    };
}

function measured(): string
{
    $tags = implode(',', array_keys($GLOBALS['measured'] ?? []));
    $GLOBALS['measured'] = [];
    return $tags === '' ? '-' : $tags;
}

function framed(string $payload): string
{
    return chr(strlen($payload)) . $payload;
}

Coroutine\run(function () {
    echo "coroutine server\n";
    $server = new Coroutine\Server('127.0.0.1', 0);
    $server->set(['open_length_check' => true, 'package_length_func' => length('tcp')]);
    $server->handle(function (Connection $conn) {
        while (($data = $conn->recv(2)) !== '' && $data !== false) {
            $conn->send(framed(strtoupper(substr($data, 1))));
        }
        $conn->close();
    });
    Coroutine::create(fn () => $server->start());
    $dial = function () use ($server): Client {
        $client = new Client(SWOOLE_SOCK_TCP);
        $client->set(['open_length_check' => true, 'package_length_func' => fn (string $data) => 1 + ord($data[0])]);
        $client->connect('127.0.0.1', $server->port, 2);
        return $client;
    };
    $ask = function (Client $client, string $text): string {
        $client->send(framed($text));
        return substr($client->recv(2), 1);
    };
    foreach (['one', 'two'] as $text) {
        $client = $dial();
        echo '  sequential ', $ask($client, $text), ' by ', measured(), "\n";
        $client->close();
    }
    foreach ([[0, 1, 2], [2, 0, 1]] as $order) {
        $clients = [$dial(), $dial(), $dial()];
        $replies = [];
        foreach ($order as $index) {
            foreach ($clients as $other => $client) {
                $replies[] = $ask($client, "c$other");
            }
            $clients[$index]->close();
            unset($clients[$index]);
            Coroutine::sleep(0.01);
            gc_collect_cycles();
        }
        echo '  concurrent ', implode(' ', $replies), ' by ', measured(), "\n";
    }
    // The server goes while two connections are open; they keep measuring.
    $open = [$dial(), $dial()];
    echo '  open ', $ask($open[0], 'a'), ' ', $ask($open[1], 'b'), "\n";
    $server->shutdown();
    unset($server, $dial);
    Coroutine::sleep(0.01);
    gc_collect_cycles();
    echo '  after shutdown ', $ask($open[0], 'c'), ' ', $ask($open[1], 'd'), ' by ', measured(), "\n";
    $open[1]->close();
    Coroutine::sleep(0.01);
    echo '  last ', $ask($open[0], 'e'), ' by ', measured(), "\n";
    $open[0]->close();
    unset($open);
    Coroutine::sleep(0.01);
    gc_collect_cycles();

    echo "coroutine http server\n";
    $server = new Coroutine\Http\Server('127.0.0.1', 0);
    $server->set(['open_length_check' => true, 'package_length_func' => length('http')]);
    $server->handle('/', fn ($request, $response) => $response->end('path ' . $request->server['request_uri']));
    $server->handle('/stop', function ($request, $response) use ($server) {
        $response->end('stopping');
        $server->shutdown();
    });
    Coroutine::create(fn () => $server->start());
    $port = $server->port;
    $get = function (HttpClient $client, string $path): string {
        $client->get($path);
        return $client->body;
    };
    foreach (['/one', '/two'] as $path) {
        $client = new HttpClient('127.0.0.1', $port);
        echo '  sequential ', $get($client, $path), "\n";
        $client->close();
    }
    foreach ([[0, 1, 2], [2, 0, 1]] as $order) {
        $clients = [new HttpClient('127.0.0.1', $port), new HttpClient('127.0.0.1', $port), new HttpClient('127.0.0.1', $port)];
        $replies = [];
        foreach ($order as $index) {
            foreach ($clients as $other => $client) {
                $replies[] = $get($client, "/c$other");
            }
            $clients[$index]->close();
            unset($clients[$index]);
            Coroutine::sleep(0.01);
            gc_collect_cycles();
        }
        echo '  concurrent ', implode(', ', $replies), "\n";
    }
    $open = [new HttpClient('127.0.0.1', $port), new HttpClient('127.0.0.1', $port)];
    echo '  open ', $get($open[0], '/a'), ', ', $get($open[1], '/b'), "\n";
    echo '  ', $get($open[0], '/stop'), "\n";
    unset($server, $client, $clients);
    Coroutine::sleep(0.01);
    gc_collect_cycles();
    echo '  after shutdown ', $get($open[1], '/c'), "\n";
    $open[0]->close();
    $open[1]->close();
    unset($open);
    Coroutine::sleep(0.01);
    gc_collect_cycles();
    echo "done\n";
});
