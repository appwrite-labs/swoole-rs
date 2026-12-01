<?php
use Swoole\Thread;

$arguments = Thread::getArguments();
if ($arguments !== null) {
    [$ready, $done] = $arguments;
    $ready->set(1);
    while (!$done->get()) {
        // Compilation reads internal-function flags; no unsafe function is called.
        eval('return function () { pcntl_fork(); pcntl_waitpid(-1, $status, WNOHANG); };');
    }
    return;
}

$ready = new Thread\Atomic(0);
$done = new Thread\Atomic(0);
$thread = new Thread(__FILE__, $ready, $done);
while (!$ready->get()) {
    usleep(1000);
}
try {
    for ($i = 0; $i < 1000; $i++) {
        Swoole\Coroutine\run(function (): void {
            set_error_handler(function ($level, $message): bool {
                if ($level !== E_WARNING || $message !== 'pcntl_waitpid() has been disabled for security reasons') {
                    throw new RuntimeException($message);
                }
                return true;
            });
            try {
                if (pcntl_waitpid() !== null) {
                    throw new RuntimeException('unsafe function was not disabled');
                }
            } finally {
                restore_error_handler();
            }
        });
    }
} finally {
    $done->set(1);
    $thread->join();
}
if ($thread->getExitStatus() !== 0) {
    throw new RuntimeException('compiling worker failed');
}
echo "DONE\n";
