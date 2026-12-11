<?php
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_BASE);
$accepted = $server->set([
    'task_tmpdir' => sys_get_temp_dir(),
    'worker_num' => 1,
    'hook_flags' => 0,
    'log_level' => SWOOLE_LOG_NONE,
]);
if (!$accepted || Swoole\Runtime::getHookFlags() !== 0) {
    throw new RuntimeException('Failed to establish initial settings');
}
$settings = $server->setting;
foreach ([__FILE__, sys_get_temp_dir() . "\0suffix"] as $invalid) {
    $result = $server->set([
        'worker_num' => 2,
        'hook_flags' => SWOOLE_HOOK_SLEEP,
        'task_tmpdir' => $invalid,
    ]);
    if ($result !== false || $server->setting !== $settings || Swoole\Runtime::getHookFlags() !== 0) {
        throw new RuntimeException('Invalid directory must reject the whole settings update');
    }
}
