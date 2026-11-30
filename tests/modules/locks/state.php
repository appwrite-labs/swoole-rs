<?php
// Independent PHP boundary observations, compared verbatim per native/Rust pair.
if (PHP_ZTS && class_exists('Swoole\Thread')) {
    $arguments = Swoole\Thread::getArguments();
    if ($arguments && $arguments[0] === 'atomic-worker') {
        for ($i = 0; $i < 10000; $i++) {
            $arguments[1]->add();
            $arguments[2]->add();
        }
        exit(0);
    }
}
if (PHP_ZTS && class_exists('Swoole\Thread\Atomic') && ($argv[1] ?? '') === 'unconstructed') {
    // An object whose constructor has not set it up yet: the float's deprecation runs
    // this handler while the constructor parses its argument. `call` calls a method on
    // it, `store` shares it through a Thread\Map, `queue` pushes it to a Thread\Queue.
    $action = $argv[3] ?? 'call';
    set_error_handler(function () use ($action) {
        foreach (debug_backtrace(DEBUG_BACKTRACE_PROVIDE_OBJECT) as $frame) {
            if (($frame['function'] ?? '') === '__construct' && isset($frame['object'])) {
                if ($action === 'store') {
                    $map = new Swoole\Thread\Map();
                    $map['shared'] = $frame['object'];
                } elseif ($action === 'queue') {
                    // Nothing is enqueued (or notified) once the cast failed: the count
                    // is read after the fatal error, at shutdown.
                    $queue = new Swoole\Thread\Queue();
                    register_shutdown_function(function () use ($queue) {
                        echo 'queued=', $queue->count(), "\n";
                    });
                    $queue->push($frame['object'], Swoole\Thread\Queue::NOTIFY_ONE);
                } else {
                    $frame['object']->get();
                }
                echo "survived\n";
            }
        }
        return true;
    });
    new ($argv[2])(1.5);
    exit(0);
}
function atomic_values($class): array {
    $a = new $class(-1);
    $values = [$a->get(), $a->add(), $a->sub(), $a->cmpset(-1, 123), $a->get()];
    $a->set(PHP_INT_MAX);
    $values[] = $a->get();
    $values[] = $a->add();
    $values[] = $a->sub();
    $values[] = $a->cmpset(7, 8);
    $values[] = $a->get();
    return $values;
}
$observations = [];
foreach (['Swoole\Atomic', 'Swoole\Atomic\Long'] as $class) {
    $observations[$class] = atomic_values($class);
}
foreach (['MUTEX', 'RWLOCK', 'SPINLOCK'] as $kind) {
    if (!defined('Swoole\Lock::' . $kind)) {
        $observations['locks'][$kind] = 'unavailable';
        continue;
    }
    $lock = new Swoole\Lock(constant('Swoole\Lock::' . $kind));
    foreach ([0, -1, 0.005] as $timeout) {
        $observations['locks'][$kind][] = [$lock->lock(LOCK_EX | LOCK_NB, $timeout), $lock->unlock()];
    }
}
if (PHP_ZTS && class_exists('Swoole\Thread\Atomic')) {
    foreach (['Swoole\Thread\Atomic', 'Swoole\Thread\Atomic\Long'] as $class) {
        $observations[$class] = atomic_values($class);
    }
    $a = new Swoole\Thread\Atomic();
    $b = new Swoole\Thread\Atomic\Long();
    $workers = [new Swoole\Thread(__FILE__, 'atomic-worker', $a, $b), new Swoole\Thread(__FILE__, 'atomic-worker', $a, $b)];
    foreach ($workers as $worker) {
        if (!$worker->join() || $worker->getExitStatus() !== 0) {
            throw new RuntimeException('Atomic worker failed');
        }
    }
    if ($a->get() !== 20000 || $b->get() !== 20000) {
        throw new RuntimeException('Concurrent atomic increments lost');
    }
    $observations['thread_counts'] = [$a->get(), $b->get()];
}
$coLock = new Swoole\Coroutine\Lock();
$events = [];
Swoole\Coroutine\run(function () use ($coLock, &$events) {
    if (!$coLock->lock() || !$coLock->lock()) {
        throw new RuntimeException('Coroutine owner reentrancy failed');
    }
    $events[] = 'held';
    Swoole\Coroutine::create(function () use ($coLock, &$events) {
        if (!$coLock->lock()) {
            throw new RuntimeException('Contender failed to acquire');
        }
        $events[] = 'contender';
        if (!$coLock->unlock()) {
            throw new RuntimeException('Contender failed to release');
        }
    });
    Swoole\Coroutine::sleep(0.005);
    // The second lock() nested: only the second unlock() releases.
    if (!$coLock->unlock()) {
        throw new RuntimeException('Owner failed to leave its nested lock');
    }
    Swoole\Coroutine::sleep(0.005);
    $events[] = 'release';
    if (!$coLock->unlock()) {
        throw new RuntimeException('Owner failed to release');
    }
});
if ($events !== ['held', 'release', 'contender']) {
    throw new RuntimeException('Coroutine mutual exclusion order failed');
}
$observations['coroutine_sequence'] = $events;
// Constructor and PHP object rules are part of the migrated class, too.
$observations['coroutine_object'] = [];
foreach ([false, true] as $shared) {
    $lock = new Swoole\Coroutine\Lock($shared);
    try {
        $lock->__construct();
        throw new RuntimeException('Repeated coroutine constructor succeeded');
    } catch (Error $e) {
        $observations['coroutine_object'][] = $e->getMessage();
    }
    try {
        clone $lock;
        throw new RuntimeException('Coroutine lock clone succeeded');
    } catch (Error $e) {
        $observations['coroutine_object'][] = $e->getMessage();
    }
    try {
        serialize($lock);
        throw new RuntimeException('Coroutine lock serialization succeeded');
    } catch (Exception $e) {
        $observations['coroutine_object'][] = $e->getMessage();
    }
    Swoole\Coroutine\run(function () use ($lock, &$observations) {
        if (!$lock->lock()) throw new RuntimeException('Initial owner failed');
        Swoole\Coroutine::create(function () use ($lock, &$observations) {
            if ($lock->lock(LOCK_EX | LOCK_NB) || $lock->errCode !== 16) {
                throw new RuntimeException('Nonblocking contender did not preserve EBUSY');
            }
            $observations['coroutine_object'][] = $lock->errCode;
        });
        $cid = Swoole\Coroutine::create(function () use ($lock, &$observations) {
            if ($lock->lock() || $lock->errCode !== SWOOLE_ERROR_CO_CANCELED) {
                throw new RuntimeException('Canceled contender changed ownership or error');
            }
            $observations['coroutine_object'][] = $lock->errCode;
        });
        if (!Swoole\Coroutine::cancel($cid)) throw new RuntimeException('Contender cancellation failed');
        if (!$lock->lock(LOCK_EX | LOCK_NB) || !$lock->unlock() || !$lock->unlock() || !$lock->unlock()) {
            throw new RuntimeException('Canceled waiter changed owner reentrancy or empty unlock');
        }
        // A successful operation deliberately leaves the last failure code in place.
        if ($lock->errCode !== SWOOLE_ERROR_CO_CANCELED) throw new RuntimeException('Success cleared errCode');
    });
}
echo json_encode($observations, JSON_THROW_ON_ERROR), "\n";
