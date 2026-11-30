<?php
// epoll reports a peer hangup even when only socket errors are requested.
if (PHP_OS_FAMILY !== 'Linux') {
    return;
}
[$reader, $peer] = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
$callback = new class {
    public function __invoke() { echo "unexpected read\n"; }
};
$ref = WeakReference::create($callback);
Swoole\Event::add($reader, $callback);
unset($callback);
const SOCKET_ERROR = 1 << 11; // SW_EVENT_ERROR in swoole.h
Swoole\Event::set($reader, null, null, SOCKET_ERROR);
fclose($peer);
$timer = Swoole\Timer::after(1000, static function () { echo "hangup timed out\n"; });
Swoole\Event::dispatch();
s('callback.released', fn() => $ref->get() === null);
s('event.readd', fn() => Swoole\Event::add($reader, static function () {}) !== false);
Swoole\Event::del($reader);
Swoole\Timer::clear($timer);
Swoole\Event::wait();
