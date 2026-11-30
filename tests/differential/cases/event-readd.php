<?php
Swoole\Coroutine::set(['max_coroutine' => 1, 'log_level' => SWOOLE_LOG_NONE]);
[$reader, $writer] = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
$hold = new Swoole\Coroutine\Channel(1);
go(static fn() => $hold->pop());
$read = static function ($stream) { fread($stream, 1); };
Swoole\Event::add($reader, $read);
fwrite($writer, 'x');
// The parked coroutine occupies the only slot, so dispatch cannot start the callback.
set_error_handler(static fn() => true);
Swoole\Event::dispatch();
restore_error_handler();
s('event.readd', fn() => Swoole\Event::add($reader, $read) !== false);
Swoole\Event::del($reader);
$hold->push(true);
Swoole\Event::wait();
