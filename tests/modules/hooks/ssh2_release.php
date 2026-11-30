<?php
// A channel and a remote-forward listener freed while another coroutine is parked reading on
// their session (#5840). Needs an SSH server: TEST_SSH2_HOSTNAME, TEST_SSH2_USER and
// TEST_SSH2_PASS (and TEST_SSH2_PORT), as upstream's tests/swoole_ssh2 take them.
function check(bool $ok, string $what): void {
    if (!$ok) {
        throw new RuntimeException("ssh2 release: $what");
    }
}

function session() {
    $session = ssh2_connect(getenv('TEST_SSH2_HOSTNAME'), (int) (getenv('TEST_SSH2_PORT') ?: 22));
    check($session !== false && ssh2_auth_password($session, getenv('TEST_SSH2_USER'), getenv('TEST_SSH2_PASS')),
        'no session: set TEST_SSH2_HOSTNAME, TEST_SSH2_USER and TEST_SSH2_PASS');
    return $session;
}

// A port the server can forward: free on the server's loopback, which is this host's.
function free_port(): int {
    $probe = stream_socket_server('tcp://127.0.0.1:0');
    $port = (int) substr(strrchr(stream_socket_get_name($probe, false), ':'), 1);
    fclose($probe);
    return $port;
}

function connects(int $port) {
    return @stream_socket_client("tcp://127.0.0.1:$port", $code, $message, 2);
}

// A cancel has no reply, so the server may act on it a moment after it was sent.
function refuses(int $port): bool {
    for ($tries = 0; $tries < 100 && connects($port) !== false; $tries++) {
        Co::sleep(0.02);
    }
    return $tries < 100;
}

$started = microtime(true);
Co\run(function (): void {
    // Each release needs the server's answer: the close of a channel whose command is still
    // running, which arrives while the reader holds the socket, and the close of a connection
    // the listener has queued.
    $session = session();
    $port = free_port();
    $reader = ssh2_exec($session, 'sleep 2; printf done');
    $channel = ssh2_exec($session, 'sleep 1');
    $listener = ssh2_forward_listen($session, $port);
    check($reader !== false && $channel !== false && $listener !== false, 'no channels or listener');

    $state = 'created';
    $contents = null;
    go(function () use ($reader, &$state, &$contents): void {
        $state = 'reading';
        $contents = stream_get_contents($reader);
        $state = 'complete';
    });
    check($state === 'reading', "the reader is $state, not parked");
    $queued = connects($port);
    check($queued !== false, 'the forwarded port refused a connection');
    // The reader wakes for the connection's open, which libssh2 queues on the listener.
    Co::sleep(0.2);
    check($state === 'reading', "the reader is $state after the forwarded connection");

    fclose($channel);
    unset($listener);
    // Both waited for the session and finished: nothing is left for a later call to retry.
    check($state === 'complete' && $contents === 'done', "released beside a reader that is $state");
    check(fread($queued, 1) === '' && feof($queued), 'the queued connection is still open');
    check(refuses($port), 'the forward still accepts connections');
    $again = ssh2_forward_listen($session, $port);
    check($again !== false, 'the forwarded port cannot be listened on again');
    check(connects($port) !== false, 'the second forward refused a connection');
    unset($again);
    check(refuses($port), 'the second forward still accepts connections');

    $usable = ssh2_exec($session, 'printf usable');
    check($usable !== false && stream_get_contents($usable) === 'usable', 'the session is unusable');
    fclose($usable);
    fclose($reader);
    ssh2_disconnect($session);
});

Co\run(function (): void {
    // A session closed under a waiting release: the release ends without its libssh2 call,
    // and the session frees the channel.
    $session = session();
    $reader = ssh2_exec($session, 'sleep 5');
    $channel = ssh2_exec($session, 'sleep 5');
    check($reader !== false && $channel !== false, 'no channels');
    $done = [];
    go(function () use ($reader, &$done): void {
        stream_get_contents($reader);
        $done[] = 'reader';
    });
    go(function () use (&$channel, &$done): void {
        fclose($channel);
        $done[] = 'release';
    });
    Co::sleep(0.2);
    check($done === [], 'finished beside a parked reader: ' . implode(', ', $done));
    ssh2_disconnect($session);
    Co::sleep(0.2);
    sort($done);
    check($done === ['reader', 'release'], 'still waiting on a closed session: ' . implode(', ', $done));
    fclose($reader);
});
check(microtime(true) - $started < 10, 'the releases waited out their timeouts');
echo "ssh2 release passed\n";
