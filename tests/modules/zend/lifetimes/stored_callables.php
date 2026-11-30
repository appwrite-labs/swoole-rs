<?php
// Every native slot that stores a PHP callable or object installs the new one
// before it drops the old one, so a destructor that calls the same API again
// finds a slot it can replace, clear or free: timers, event handlers, signal
// handlers, process pool and Redis server handlers, coroutine HTTP server
// routes and name resolvers.
use Swoole\Coroutine;
use Swoole\Event;
use Swoole\Process;
use Swoole\Timer;

final class Guard
{
    public function __construct(private string $tag, private ?Closure $again)
    {
    }

    public function __destruct()
    {
        echo "  destruct {$this->tag}\n";
        if ($again = $this->again) {
            $this->again = null;
            $again();
        }
    }
}

function tagged(string $tag, ?Closure $again = null): Closure
{
    $guard = new Guard($tag, $again);
    return function (...$args) use ($guard, $tag) {
        echo "  called $tag\n";
        return 0;
    };
}

echo "timer\n";
Coroutine\run(function () {
    // A cleared timer's callable and bound arguments go while their destructors
    // add and clear other timers.
    $ids = [];
    $ids[] = Timer::after(60000, tagged('after a', function () use (&$ids) {
        echo '  clear in destructor: ', json_encode(Timer::clear($ids[1])), "\n";
        $ids[] = Timer::after(1, tagged('after c'));
    }));
    // 'after d' is added first (clearing tick b runs this argument's destructor), then
    // 'after c' in the next statement: d's delay is far longer than that takes on any
    // build, so c fires first, and the wait below ends when both have, not after a time.
    $ids[] = Timer::tick(60000, tagged('tick b'), new Guard('tick b argument', fn () => Timer::after(300, tagged('after d'))));
    Timer::clear($ids[0]);
    $ids[] = Timer::tick(60000, tagged('tick e', fn () => Timer::clearAll()));
    while (count(iterator_to_array(Timer::list())) > 1) {
        Coroutine::sleep(0.005);
    }
    echo "  clearAll\n";
    Timer::clearAll();
    echo '  timers left: ', count(iterator_to_array(Timer::list())), "\n";
});

echo "event\n";
function reader(string $tag, ?Closure $again = null): Closure
{
    $guard = new Guard($tag, $again);
    return function ($stream) use ($guard, $tag) {
        echo "  $tag read ", fread($stream, 8), "\n";
    };
}
[$read, $write] = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
Event::add($read, reader('a', fn () => Event::set($read, reader('b'), null, SWOOLE_EVENT_READ)));
Event::set($read, reader('c'), null, SWOOLE_EVENT_READ);
Event::set($read, reader('d', fn () => Event::set($read, reader('e', fn () => Event::set($read, reader('f'), null, SWOOLE_EVENT_READ)), null, SWOOLE_EVENT_READ)), null, SWOOLE_EVENT_READ);
Event::set($read, reader('g'), null, SWOOLE_EVENT_READ);
fwrite($write, 'one');
Event::defer(tagged('defer a', fn () => Event::defer(tagged('defer b'))));
Event::cycle(tagged('cycle a', fn () => Event::cycle(tagged('cycle b'))));
Event::cycle(tagged('cycle c'));
Timer::after(20, function () use ($read, $write) {
    fwrite($write, 'two');
    Event::cycle(null);
    Event::set($read, reader('h', fn () => print('  del in destructor: ' . json_encode(Event::del($read)) . "\n")), null, SWOOLE_EVENT_READ);
});
Event::wait();
fclose($read);
fclose($write);

echo "signal\n";
Process::signal(SIGUSR1, tagged('signal a', fn () => Process::signal(SIGUSR1, tagged('signal b'))));
Process::signal(SIGUSR1, tagged('signal c'));
Process::signal(SIGUSR1, tagged('signal d', fn () => Process::signal(SIGUSR1, null)));
Process::signal(SIGUSR1, tagged('signal e'));
Process::signal(SIGUSR1, null);
Event::wait();

echo "process pool\n";
$pool = new Process\Pool(1, SWOOLE_IPC_UNIXSOCK);
$pool->on('workerStart', tagged('pool a', fn () => $pool->on('workerStart', tagged('pool b'))));
$pool->on('workerStart', tagged('pool c'));
$pool->on('message', tagged('pool d', fn () => $pool->on('workerStop', tagged('pool e'))));
$pool->on('message', tagged('pool f'));
unset($pool);
gc_collect_cycles();

echo "redis server\n";
error_reporting(E_ALL & ~E_DEPRECATED);
$redis = new Swoole\Redis\Server('127.0.0.1', 0, SWOOLE_BASE);
$redis->setHandler('GET', tagged('get a', fn () => $redis->setHandler('GET', tagged('get b'))));
$redis->setHandler('GET', tagged('get c'));
$redis->setHandler('SET', tagged('set a', fn () => $redis->setHandler('GET', tagged('get d'))));
$redis->setHandler('SET', tagged('set b'));
echo '  GET handler: ', (new ReflectionFunction($redis->getHandler('GET')))->getStaticVariables()['tag'], "\n";
unset($redis);
gc_collect_cycles();
error_reporting(E_ALL);

echo "coroutine http server\n";
Coroutine\run(function () {
    $server = new Coroutine\Http\Server('127.0.0.1', 0);
    $server->handle('/', tagged('route a', fn () => $server->handle('/', tagged('route b'))));
    $server->handle('/', tagged('route c'));
    $server->handle('/x', tagged('route d', fn () => $server->handle('/', tagged('route e'))));
    $server->handle('/x', tagged('route f'));
    unset($server);
    gc_collect_cycles();
});

echo "name resolver\n";
final class Resolver extends Swoole\NameResolver
{
    public function __construct(private string $tag, private ?Closure $again = null)
    {
    }

    public function __destruct()
    {
        echo "  destruct {$this->tag}\n";
        if ($again = $this->again) {
            $this->again = null;
            $again();
        }
    }

    public function join(string $name, string $ip, int $port, array $options = []): bool
    {
        return true;
    }

    public function leave(string $name, string $ip, int $port): bool
    {
        return true;
    }

    public function getCluster(string $name): ?Swoole\NameResolver\Cluster
    {
        echo "  {$this->tag} asked for $name\n";
        return null;
    }
}
$kept = new Resolver('kept');
$first = new Resolver('first', function () use ($kept) {
    echo '  add in destructor: ', json_encode(swoole_name_resolver_add($kept)), "\n";
});
swoole_name_resolver_add($first);
echo '  remove: ', json_encode(swoole_name_resolver_remove($first)), "\n";
unset($first);
Coroutine\run(fn () => swoole_name_resolver_lookup('service', new Swoole\NameResolver\Context()));
$second = new Resolver('second', function () use ($kept) {
    echo '  remove in destructor: ', json_encode(swoole_name_resolver_remove($kept)), "\n";
});
swoole_name_resolver_add($second);
swoole_name_resolver_remove($second);
unset($second);
Coroutine\run(fn () => swoole_name_resolver_lookup('service', new Swoole\NameResolver\Context()));
echo "done\n";
