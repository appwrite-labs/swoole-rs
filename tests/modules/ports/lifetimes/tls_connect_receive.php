<?php
// A completed TLS handshake obeys receive policy changed by its Connect callback.
$key = openssl_pkey_new(['private_key_bits' => 2048]);
$csr = openssl_csr_new(['commonName' => 'localhost'], $key);
$certificate = openssl_csr_sign($csr, null, $key, 1);
$certFile = tempnam(sys_get_temp_dir(), 'receive-cert-');
$keyFile = tempnam(sys_get_temp_dir(), 'receive-key-');
openssl_x509_export_to_file($certificate, $certFile);
openssl_pkey_export_to_file($key, $keyFile);
$ready = new Swoole\Atomic(0);
$connected = new Swoole\Atomic(0);
$received = new Swoole\Atomic(0);
$server = new Swoole\Server('127.0.0.1', 0, SWOOLE_BASE, SWOOLE_SOCK_TCP | SWOOLE_SSL);
$server->set([
    'worker_num' => 1,
    'enable_coroutine' => false,
    'enable_delay_receive' => true,
    'ssl_cert_file' => $certFile,
    'ssl_key_file' => $keyFile,
    'log_file' => '/dev/null',
]);
$server->on('WorkerStart', fn () => $ready->set(1));
$server->on('Connect', function ($server, $fd) use ($connected) {
    $case = $connected->add(1);
    if ($case === 2) {
        $server->close($fd);
        return;
    }
    if (!$server->confirm($fd)) { throw new RuntimeException('confirm failed'); }
    if ($case === 3) {
        if (!$server->pause($fd)) { throw new RuntimeException('pause failed'); }
        Swoole\Timer::after(20, function () use ($server, $fd) {
            if (!$server->resume($fd)) { throw new RuntimeException('resume failed'); }
        });
    }
});
$server->on('Receive', function ($server, $fd, $reactor, $data) use ($received) {
    $received->add(1);
    $server->send($fd, $data);
});
$master = (new Swoole\Process(fn () => $server->start()))->start();
try {
    for ($i = 0; $i < 5000 && !$ready->get(); $i++) { usleep(1000); }
    if (!$ready->get()) { throw new RuntimeException('worker did not start'); }
    foreach (['resume', 'close', 'pause-resume'] as $case) {
        $context = stream_context_create(['ssl' => ['verify_peer' => false, 'verify_peer_name' => false]]);
        $client = stream_socket_client("tls://127.0.0.1:{$server->port}", $errno, $error, 5, STREAM_CLIENT_CONNECT, $context);
        stream_set_timeout($client, 5);
        if ($case === 'close') {
            $reply = @stream_get_contents($client);
            if ($reply !== '' || !feof($client)) { throw new RuntimeException('Connect close did not finish'); }
            echo "close: eof\n";
        } else {
            fwrite($client, "hello\n");
            if (fgets($client) !== "hello\n") { throw new RuntimeException("$case did not receive"); }
            echo "$case: received\n";
        }
        fclose($client);
    }
    echo 'connects=', $connected->get(), ' receives=', $received->get(), "\n";
} finally {
    Swoole\Process::kill($master, SIGTERM);
    $exit = Swoole\Process::wait();
    unlink($certFile);
    unlink($keyFile);
    if ($exit['code'] !== 0 || $exit['signal'] !== 0) { throw new RuntimeException('server did not exit cleanly'); }
}
