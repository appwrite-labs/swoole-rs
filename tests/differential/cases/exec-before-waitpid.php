<?php
// Let exec use reactor timers if the pipe closes before the child exits.
// A subsequent waitPid must find no child left to reap.
Swoole\Coroutine\run(function () {
    s('sys.exec', fn() => Swoole\Coroutine\System::exec('printf done'));
    s('sys.waitPid', fn() => Swoole\Coroutine\System::waitPid(-1, 0.001));
});
