<?php
// Each set retains its keys and repeated entries, including when the outputs alias.
Swoole\Runtime::enableCoroutine(SWOOLE_HOOK_STREAM_SELECT);
Swoole\Coroutine\run(function () {
    [$a, $b] = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, STREAM_IPPROTO_IP);
    fwrite($b, 'x');
    foreach ([0, 1] as $timeout) {
        $read = [9 => $b, 'ready' => $a, 11 => $a];
        $write = ['peer' => $b, 7 => $a];
        $except = null;
        var_dump(stream_select($read, $write, $except, $timeout));
        var_dump($read === ['ready' => $a, 11 => $a], $write === ['peer' => $b, 7 => $a]);
        $both = [$b, $a];
        var_dump(stream_select($both, $both, $except, $timeout));
        var_dump($both === [1 => $a]);
    }
});
