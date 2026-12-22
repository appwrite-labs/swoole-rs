<?php
// A timer created before the temporary wait reactor stays live when the run ends.
// waitPid installs the signal cleanup hook even when there is no child to reap.
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_BASE);
$id = Swoole\Timer::tick(60000, static function () {});
Swoole\Coroutine\run(function () {
    s('sys.waitPid', fn() => Swoole\Coroutine\System::waitPid(-1, 0.001));
});
s('timer.exists', fn() => Swoole\Timer::exists($id));
s('timer.clear', fn() => Swoole\Timer::clear($id));
