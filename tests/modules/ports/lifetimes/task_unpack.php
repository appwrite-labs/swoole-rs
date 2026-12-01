<?php
// Task::unpack uses Zend's string parameter conversion and validates the package
// before decoding it, including warnings delivered to a user error handler.
set_error_handler(function ($level, $message) {
    echo "warning:$level:$message\n";
    return true;
});
$packed = Swoole\Server\Task::pack('value');
foreach (['empty' => '', 'short' => 'bad', 'array' => [], 'number' => 42,
    'stringable' => new class($packed) {
        function __construct(private string $value) {}
        function __toString() { return $this->value; }
    }, 'valid' => $packed, 'trailing' => $packed . 'extra',
    'truncated' => substr($packed, 0, -1)] as $name => $value) {
    echo "$name:";
    try { echo json_encode(Swoole\Server\Task::unpack($value)), "\n"; }
    catch (Throwable $e) { echo get_class($e), ':', $e->getMessage(), "\n"; }
}
foreach ([str_repeat('x', 32768), ['key' => 'value']] as $value) {
    echo 'roundtrip:', Swoole\Server\Task::unpack(Swoole\Server\Task::pack($value)) === $value ? 'same' : 'different', "\n";
}
set_error_handler(function () { throw new RuntimeException('package warning'); });
try { Swoole\Server\Task::unpack(''); }
catch (RuntimeException $e) { echo $e->getMessage(), "\n"; }
