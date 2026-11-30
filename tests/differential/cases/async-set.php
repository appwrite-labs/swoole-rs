<?php
s('async.set.backtrace', fn() => swoole_async_set(['print_backtrace_on_error' => false]));
Swoole\Coroutine\run(function () {
    try {
        swoole_async_set([]);
    } catch (Swoole\Exception $error) {
        echo $error->getCode(), ' ', $error->getMessage(), "\n";
    }
    echo "continued\n";
});
