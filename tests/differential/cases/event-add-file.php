<?php
$file = tmpfile();
if (Swoole\Event::add($file, static function () {}) !== false) {
    Swoole\Event::del($file);
}
Swoole\Event::wait();
s('file.write', fn() => fwrite($file, 'ok'));
rewind($file);
s('file.read', fn() => fread($file, 2));
