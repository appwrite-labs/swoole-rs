<?php
// A redirected upload replays its buffered body and leaves the caller's input stream open.
use Swoole\Coroutine;
use Swoole\Coroutine\Http\Server;
use Swoole\Curl\Handler;
use Swoole\Runtime;

Runtime::enableCoroutine(SWOOLE_HOOK_CURL);
Coroutine\run(function () {
    $server = new Server('127.0.0.1', 0);
    $bodies = [];
    $server->handle('/', function ($request, $response) use (&$bodies) {
        $bodies[] = bin2hex($request->getContent());
        if ($request->server['request_uri'] === '/redirect') {
            $response->status(307);
            $response->header('Location', '/');
        }
        $response->end('ok');
    });
    Coroutine::create(fn () => $server->start());

    $input = fopen('php://memory', 'w+b');
    fwrite($input, "a\0b");
    rewind($input);
    try {
        $handle = curl_init();
        curl_reset($handle);
        curl_setopt_array($handle, [
            CURLOPT_URL => 'http://127.0.0.1:' . $server->port . '/redirect',
            CURLOPT_PROXY => '',
            CURLOPT_TIMEOUT => 3,
            CURLOPT_RETURNTRANSFER => true,
            CURLOPT_FOLLOWLOCATION => true,
            CURLOPT_UPLOAD => true,
            CURLOPT_INFILE => $input,
            CURLOPT_READFUNCTION => function ($curl, $stream, $limit) use ($input, $handle) {
                if (!$curl instanceof Handler || $curl !== $handle || $stream !== $input) {
                    throw new RuntimeException('Unexpected upload callback arguments');
                }
                return strtoupper(fread($stream, min(2, $limit)));
            },
        ]);
        echo curl_exec($handle), "\n", implode(' ', $bodies), "\n";
        rewind($input);
        echo bin2hex(stream_get_contents($input)), "\n";
    } finally {
        fclose($input);
        $server->shutdown();
    }
});
