<?php
function check(bool $ok): void {
    if (!$ok) { throw new RuntimeException('setting contract failed'); }
}
function rejected(callable $set, mixed $value): void {
    try {
        $set($value);
        throw new RuntimeException('invalid size was accepted');
    } catch (Swoole\Exception $error) {
        check($error->getCode() === SWOOLE_ERROR_INVALID_PARAMS);
        check(str_contains($error->getMessage(), "failed to parse '$value' to size"));
    }
}
Co\run(function () use ($argv) {
    Swoole\Coroutine::set(['log_file' => '/dev/null']);
    $invalid = ['xxx--2M', '9223372036854775808K'];
    if ($argv[1] === 'socket') {
        $streams = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
        [$reader, $writer] = array_map(Swoole\Coroutine\Socket::import(...), $streams);
        foreach ([-1, 0, 1, '64K', 4294967295, 4294967296, PHP_INT_MAX] as $value) {
            check($reader->setProtocol(['package_max_length' => $value]));
        }
        check($reader->setProtocol(['open_length_check' => true, 'package_length_type' => 'N',
            'package_length_offset' => 0, 'package_body_offset' => 4, 'package_max_length' => 16]));
        foreach ($invalid as $value) {
            rejected(fn ($v) => $reader->setProtocol(['package_max_length' => $v]), $value);
        }
        // A rejected conversion must leave the prior framing limit usable.
        check($writer->sendAll(pack('N', 5) . "kept!") === 9);
        check($reader->recvPacket(1) === pack('N', 5) . "kept!");
        check($writer->sendAll(pack('N', 17) . str_repeat('x', 17)) === 21);
        check(@$reader->recvPacket(1) === false);
        $reader->close();
        $writer->close();
    } else {
        $class = $argv[1] === 'sync' ? Swoole\Client::class : Swoole\Coroutine\Client::class;
        foreach (['package_max_length', 'socket_buffer_size', 'buffer_high_watermark', 'buffer_low_watermark'] as $option) {
            // Coroutine clients do not expose the async client's watermarks.
            if ($argv[1] === 'coro' && str_contains($option, 'watermark')) { continue; }
            foreach ($invalid as $value) {
                $client = new $class(SWOOLE_SOCK_TCP);
                check($client->set([$option => $value]));
                rejected(fn () => $client->connect('127.0.0.1', 1), $value);
                check(!$client->isConnected());
            }
        }
        $marker = new RuntimeException('conversion marker');
        $later = new class {
            public function __toString(): string { throw new LogicException('later setting was read'); }
        };
        $client = new $class(SWOOLE_SOCK_TCP);
        $client->set(['bind_port' => new stdClass(), 'bind_address' => $later]);
        set_error_handler(static function () use ($marker) { throw $marker; });
        try {
            $client->connect('127.0.0.1', 1);
            throw new LogicException('conversion did not throw');
        } catch (Throwable $caught) {
            check($caught === $marker);
        } finally {
            restore_error_handler();
        }
    }
});
echo "passed\n";
