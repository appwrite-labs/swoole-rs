<?php
s('server.class_order', fn() => array_values(array_intersect(get_declared_classes(), [
    Swoole\Http\Cookie::class, Swoole\SendFile::class, Swoole\Http\Server::class,
    Swoole\Redis\Server::class, Swoole\WebSocket\Server::class, Swoole\Coroutine\Http\Server::class,
])));
$a = s('long.new', fn() => new Swoole\Atomic\Long(PHP_INT_MAX - 1));
s('long.add', fn() => $a->add(1));
s('long.add.wrap', fn() => $a->add(1));
s('long.sub', fn() => $a->sub(3));
s('long.sub.default', fn() => $a->sub());
s('long.set', fn() => $a->set(-5));
s('long.get', fn() => $a->get());
s('long.cmpset.miss', fn() => $a->cmpset(5, 7));
s('long.cmpset', fn() => $a->cmpset(-5, 7));
s('long.get', fn() => $a->get());
s('long.sub.negative', fn() => $a->sub(-10));
$t = new Swoole\Table(64);
s('table.getSize.unmade', fn() => $t->getSize());
$t->column('v', Swoole\Table::TYPE_INT);
$t->create();
s('table.getSize', fn() => $t->getSize());
s('table.getMemorySize', fn() => $t->getMemorySize() > 0);
Swoole\Coroutine\run(function () {
    $c = new Swoole\Coroutine\Channel(2);
    s('chan.isFull.empty', fn() => $c->isFull());
    $c->push(1);
    s('chan.isFull.one', fn() => $c->isFull());
    $c->push(2);
    s('chan.isFull.two', fn() => $c->isFull());
    $c->close();
    s('chan.isFull.closed', fn() => $c->isFull());
    s('co.getStackUsage', fn() => gettype(Swoole\Coroutine::getStackUsage()));
    s('co.getStackUsage.missing', fn() => Swoole\Coroutine::getStackUsage(1 << 30));
    $client = new Swoole\Coroutine\Client(SWOOLE_SOCK_TCP);
    s('coclient.peek', fn() => $client->peek(4));
    s('coclient.errCode', fn() => $client->errCode);
    s('coclient.getPeerCert', fn() => $client->getPeerCert());
    s('coclient.verifyPeerCert', fn() => $client->verifyPeerCert());
    $http = new Swoole\Coroutine\Http\Client('127.0.0.1', 1);
    s('cohttp.getDefer', fn() => $http->getDefer());
    s('cohttp.setDefer', fn() => $http->setDefer());
    s('cohttp.getDefer.set', fn() => $http->getDefer());
    s('cohttp.setDefer.off', fn() => $http->setDefer(false));
    s('cohttp.getDefer.off', fn() => $http->getDefer());
    s('cohttp.getpeername', fn() => $http->getpeername());
    $h2 = new Swoole\Coroutine\Http2\Client('127.0.0.1', 1);
    s('cohttp2.isStreamExist', fn() => $h2->isStreamExist(1));
    s('cohttp2.isStreamExist.zero', fn() => $h2->isStreamExist(0));
    s('cohttp2.isStreamExist.negative', fn() => $h2->isStreamExist(-1));
    s('cohttp2.stats', fn() => $h2->stats());
    s('cohttp2.stats.key', fn() => $h2->stats('current_stream_id'));
    s('cohttp2.stats.missing', fn() => $h2->stats('swr_missing'));
});
$client = new Swoole\Client(SWOOLE_SOCK_TCP);
s('client.isConnected', fn() => $client->isConnected());
s('client.getPeerCert', fn() => $client->getPeerCert());
s('client.verifyPeerCert', fn() => $client->verifyPeerCert());
s('client.errCode', fn() => $client->errCode);
