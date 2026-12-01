<?php
function check(bool $ok): void {
    if (!$ok) {
        throw new RuntimeException('unsafe function guard mismatch');
    }
}

$names = ['pcntl_fork', 'pcntl_rfork', 'pcntl_wait', 'pcntl_waitpid',
    'pcntl_sigtimedwait', 'pcntl_sigwaitinfo', 'http_get_last_response_headers'];
$present = array_values(array_filter($names, 'function_exists'));
$absent = array_values(array_diff($names, $present));
check(function_exists('pcntl_waitpid'));

function enabled(): void {
    $status = 123;
    check(pcntl_waitpid(-1, $status, WNOHANG) === -1);
    try {
        pcntl_waitpid();
        throw new RuntimeException('argument validation was lost');
    } catch (ArgumentCountError $expected) {
    }
}

enabled();
for ($round = 0; $round < 2; $round++) {
    Swoole\Coroutine\run(function () use ($present, $absent): void {
        foreach ($absent as $name) {
            check(!function_exists($name));
        }
        foreach ($present as $name) {
            $warning = $name === 'http_get_last_response_headers'
                ? "$name() is not supported in Swoole coroutines"
                : "$name() has been disabled for security reasons";
            $warnings = [];
            set_error_handler(function ($level, $message) use (&$warnings): bool {
                check($level === E_WARNING);
                $warnings[] = $message;
                return true;
            });
            check($name() === null);
            restore_error_handler();
            check($warnings === [$warning]);

            set_error_handler(function ($level, $message): never {
                throw new RuntimeException($message);
            });
            try {
                $name();
                throw new RuntimeException('warning handler did not run');
            } catch (RuntimeException $error) {
                check($error->getMessage() === $warning);
            } finally {
                restore_error_handler();
            }
        }
    });
    enabled();
}
echo "DONE\n";
