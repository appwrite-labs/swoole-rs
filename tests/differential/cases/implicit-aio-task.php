<?php
Swoole\Coroutine\run(function () {
    $id = go(function () {
        s('aio.sleep', fn() => swoole_implicit_fn('aio_task', ['sleep' => 0.001]));
    });
    echo "caller resumed\n";
    Swoole\Coroutine::join([$id]);
    s('aio.default', fn() => swoole_implicit_fn('aio_task'));
    s('aio.scalar', fn() => swoole_implicit_fn('aio_task', -1));
    s('aio.time', fn() => swoole_implicit_fn('aio_task', ['time' => 0]));
});
