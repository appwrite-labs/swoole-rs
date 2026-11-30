<?php
foreach ([true, false] as $before) {
    Swoole\Event::cycle(static function () {}, $before);
    s('cycle.invalid', fn() => Swoole\Event::cycle('missing_cycle_callback', $before));
    s('cycle.remove', fn() => Swoole\Event::cycle(null, $before));
}
Swoole\Event::wait();
