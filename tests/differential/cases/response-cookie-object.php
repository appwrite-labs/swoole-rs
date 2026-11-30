<?php
// Http\Cookie objects given to cookie(): on a response that can't respond, and on a live one.
$res = new Swoole\Http\Response();
foreach ([1, 1.5, null, [], new stdClass] as $name) {
    s('detached.other', fn() => $res->cookie($name));
}
$bad = (new Swoole\Http\Cookie())->withName('a;b')->withValue('v')->withPath('/p');
s('detached.object', fn() => $res->cookie($bad));
s('detached.object.kept', fn() => $bad->toArray());
s('detached.errno', fn() => swoole_last_error());
$server = new Swoole\Http\Server('127.0.0.1', 0, SWOOLE_BASE);
$server->set(['worker_num' => 1, 'log_level' => SWOOLE_LOG_NONE]);
$server->on('request', function ($request, $response) use ($server) {
    $bad = (new Swoole\Http\Cookie())->withName('a;b')->withValue('v')->withPath('/p')->withSecure(true);
    s('live.bad', fn() => $response->cookie($bad));
    s('live.bad.reset', fn() => $bad->toArray());
    $raw = (new Swoole\Http\Cookie(false))->withName('r')->withValue('a b');
    s('live.raw', fn() => $response->rawcookie($raw));
    s('live.raw.reset', fn() => $raw->toArray());
    $good = (new Swoole\Http\Cookie())->withName('g')->withValue('v');
    s('live.good', fn() => $response->cookie($good));
    s('live.good.kept', fn() => $good->toArray());
    s('live.name', fn() => $response->cookie('', 'v'));
    s('live.name.bad', fn() => $response->rawcookie('n', 'a;b'));
    s('live.other', fn() => $response->cookie(new stdClass));
    s('live.int', fn() => $response->cookie(5));
    s('live.cookies', fn() => $response->cookie);
    $response->end('ok');
    s('ended.name', fn() => $response->cookie('', 'v'));
    s('ended.bad', fn() => $response->cookie((new Swoole\Http\Cookie())->withName('a;b')));
    s('ended.other', fn() => $response->cookie(new stdClass));
    $server->shutdown();
});
$server->on('workerStart', function ($server) {
    go(function () use ($server) {
        $client = new Swoole\Coroutine\Http\Client('127.0.0.1', $server->port);
        $client->get('/');
        s('client', fn() => $client->set_cookie_headers);
    });
});
$server->start();
