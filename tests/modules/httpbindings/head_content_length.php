<?php
$server = new Swoole\Http\Server('127.0.0.1', (int) getenv('TEST_PORT'), SWOOLE_BASE);
$server->set(['worker_num' => 1, 'http_compression' => true, 'compression_min_length' => 1]);
$server->on('request', static function ($request, $response) {
    $body = str_repeat('x', 256);
    $response->header('Content-Length', strlen($body));
    $response->end($request->server['request_method'] === 'HEAD' ? '' : $body);
});
$server->start();
