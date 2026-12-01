<?php
$pool = s('pool.new', fn() => new Swoole\Process\Pool(1));
s('pool.stop', fn() => $pool->stop());
s('pool.getProcess', fn() => $pool->getProcess());
// A socket pool listens once: a second listen() warns and returns false.
$listening = new Swoole\Process\Pool(1, SWOOLE_IPC_SOCKET);
s('pool.listen', fn() => $listening->listen('127.0.0.1', 0));
s('pool.listen.again', fn() => $listening->listen('127.0.0.1', 0));
unset($listening);
$process = new Swoole\Process(fn() => null);
s('process.read.zero', fn() => $process->read(0));
s('process.read.negative', fn() => $process->read(-1));
s('process.exec.missing', fn() => $process->exec('/swr/no/such/program', ['a']));
s('process.exec.relative', fn() => $process->exec('echo', ['a']));
// Last: a successful exec replaces this PHP process with echo.
s('process.exec', fn() => $process->exec('/bin/echo', ['exec', 'ran']));
