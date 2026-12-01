<?php
// A bounded stream of response chunks; the client grants HTTP/2 credit but never reads TCP.
$mode = getenv('TEST_MODE') === 'process' ? SWOOLE_PROCESS : SWOOLE_BASE;
$server = new Swoole\Http\Server('127.0.0.1', (int) getenv('TEST_PORT'), $mode);
$server->set([
    'worker_num' => 1, 'reactor_num' => 1, 'dispatch_mode' => 2,
    'open_http2_protocol' => true, 'http_compression' => false,
    'connection_max_memory' => 4 * 1024 * 1024,
    'buffer_output_size' => 1024 * 1024, 'socket_buffer_size' => 256 * 1024,
    'kernel_socket_send_buffer_size' => 8192,
    'send_yield' => true, 'send_timeout' => 0.5, 'max_idle_time' => 1.0,
    'log_level' => SWOOLE_LOG_NONE,
]);
$state = ['session' => 0, 'max_queued' => 0, 'queued' => 0, 'sent' => 0,
    'returned' => false, 'failed' => false, 'retired' => false, 'closes' => 0];
$publish = static function () use (&$state): void {
    $path = getenv('TEST_REPORT');
    file_put_contents($path . '.tmp', json_encode($state, JSON_THROW_ON_ERROR));
    rename($path . '.tmp', $path);
};
$sample = static function () use ($server, &$state, $publish): void {
    $info = $server->getClientInfo($state['session']);
    $state['queued'] = $info === false ? 0 : $info['send_queued_bytes'];
    $state['max_queued'] = max($state['max_queued'], $state['queued']);
    $state['retired'] = $info === false;
    $publish();
};
$server->on('close', static function ($server, $fd) use (&$state, $publish): void {
    if ($fd === $state['session']) {
        $state['closes']++;
        $publish();
    }
});
$server->on('request', static function ($request, $response) use ($server, &$state, $sample): void {
    if ($request->server['request_uri'] === '/health') {
        $response->end(json_encode([
            'pid' => getmypid(), 'connections' => $server->stats()['connection_num'],
            'coroutines' => Swoole\Coroutine::stats()['coroutine_num'], 'state' => $state,
        ], JSON_THROW_ON_ERROR));
        return;
    }
    $state['session'] = $request->fd;
    $state['pid'] = getmypid();
    $sample();
    Swoole\Timer::tick(10, static function ($timer) use (&$state, $sample): void {
        $sample();
        if ($state['returned'] && $state['retired'] && $state['closes'] === 1) {
            Swoole\Timer::clear($timer);
        }
    });
    $chunk = str_repeat('x', 64 * 1024);
    for ($i = 0; $i < 1024; $i++) {
        if (!@$response->write($chunk)) {
            $state['failed'] = true;
            $state['error'] = swoole_last_error();
            break;
        }
        $state['sent'] += strlen($chunk);
        $sample();
    }
    $state['returned'] = true;
    $sample();
});
$server->start();
