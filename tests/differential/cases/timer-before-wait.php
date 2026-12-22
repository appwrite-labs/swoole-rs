<?php
// A timer created before the temporary wait reactor stays live when the run ends.
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_BASE);
$id = Swoole\Timer::tick(60000, static function () {});
Swoole\Coroutine\run(function () {
    s('sys.exec', fn() => Swoole\Coroutine\System::exec('printf done'));
    s('sys.waitPid', fn() => Swoole\Coroutine\System::waitPid(-1, 0.001));
});
s('timer.exists', fn() => Swoole\Timer::exists($id));
s('timer.clear', fn() => Swoole\Timer::clear($id));
