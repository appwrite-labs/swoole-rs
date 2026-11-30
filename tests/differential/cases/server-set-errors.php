<?php
// Server::set() failures that raise a setting exception: before start and on a running server.
$server = new Swoole\Http\Server('127.0.0.1', 0, SWOOLE_BASE);
s('document_root.long', fn() => $server->set(['document_root' => str_repeat('b', 4096)]));
s('document_root.missing', fn() => $server->set(['document_root' => '/nonexistent/swr-fuzz']));
s('upload_tmp_dir', fn() => $server->set(['upload_tmp_dir' => '/proc/nonexistent/swr-fuzz']));
s('upload_tmp_dir.nul', fn() => $server->set(['upload_tmp_dir' => "/proc/nonexistent\0/swr"]));
s('send_yield.dispatch_mode', fn() => $server->set(['dispatch_mode' => 1, 'send_yield' => true]));
s('setting', fn() => $server->setting);
$server->set(['worker_num' => 1, 'log_level' => SWOOLE_LOG_NONE]);
$server->on('request', function () {});
$server->on('workerStart', function ($server) {
    s('running.set', fn() => $server->set(['worker_num' => 2]));
    s('running.set.args', fn() => $server->set());
    s('running.getClientList', fn() => $server->getClientList());
    s('running.getClientList.0', fn() => $server->getClientList(0, 0));
    s('running.getClientList.missing', fn() => $server->getClientList(999));
    s('running.getClientList.max', fn() => $server->getClientList(0, 101));
    $server->shutdown();
});
$server->start();
