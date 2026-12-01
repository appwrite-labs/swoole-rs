<?php
// The Server owns and reports its dispatch callable, releases replaced callbacks
// after committing settings, and keeps each callable live until its last use.
function check(bool $ok, string $message): void {
    if (!$ok) throw new RuntimeException($message);
}
function cycle(): array {
    $server = new Swoole\Server('127.0.0.1', 0, SWOOLE_PROCESS);
    $callback = static function () use ($server): int { return 0; };
    check($server->set(['dispatch_func' => $callback]), 'set dispatch');
    check(($server->setting['dispatch_func'])() === 0, 'live callable');
    // Server::set also records the array in Co::getOptions, an external root.
    Swoole\Coroutine::set(['dispatch_func' => null]);
    return [WeakReference::create($server), WeakReference::create($callback)];
}
[$server, $callback] = cycle();
gc_collect_cycles();
check($server->get() === null && $callback->get() === null, 'dispatch cycle collected');
echo "cycle collected\n";

final class DispatchGuard {
    public static array $released = [];
    public function __construct(private string $name, private ?Closure $again = null) {}
    public function __destruct() {
        self::$released[] = $this->name;
        if ($again = $this->again) {
            $this->again = null;
            $again();
        }
    }
}
function callback(string $name, ?Closure $again = null): Closure {
    $guard = new DispatchGuard($name, $again);
    return static function () use ($guard, $name): string { return $name; };
}
function replace(): WeakReference {
    $server = new Swoole\Server('127.0.0.1', 0, SWOOLE_PROCESS);
    check($server->set(['dispatch_func' => callback('first', function () use ($server) {
        check($server->set(['dispatch_func' => callback('third')]), 'reentrant set');
    })]), 'first set');
    check($server->set(['dispatch_func' => callback('second')]), 'second set');
    check(($server->setting['dispatch_func'])() === 'third', 'reentrant replacement remains installed');
    check(DispatchGuard::$released === ['first', 'second'], 'replaced callables released once');
    return WeakReference::create($server);
}
$server = replace();
Swoole\Coroutine::set(['dispatch_func' => null]);
gc_collect_cycles();
check($server->get() === null, 'replacement server released');
check(DispatchGuard::$released === ['first', 'second', 'third'], 'final callable released once');
echo "replacement released\n";
