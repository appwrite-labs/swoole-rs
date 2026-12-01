<?php
/** Wait for the backing registry, without retrying the resolver under test. */
function swoole_tests_wait_for_nacos(string $url, string $service, string $ip, int $port): void
{
    $url = rtrim($url, '/') . '/nacos/v1/ns/instance/list?' . http_build_query([
        'serviceName' => $service, 'namespaceId' => '', 'groupName' => 'DEFAULT_GROUP',
        'clusters' => 'DEFAULT', 'healthyOnly' => 'true',
    ]);
    $deadline = hrtime(true) + 3_000_000_000;
    do {
        $remaining = ($deadline - hrtime(true)) / 1_000_000_000;
        if ($remaining <= 0) {
            break;
        }
        // This is the HTTP API's response, not NameResolver::getCluster(). Errors
        // fail immediately; only propagation of a successful registration waits.
        $body = file_get_contents($url, false, stream_context_create(['http' => [
            'timeout' => $remaining, 'ignore_errors' => true, 'follow_location' => 0,
        ]]));
        // A request cut off by the wait's own deadline is the deadline passing, not an
        // error of the endpoint's: only the last request can run into it.
        if ($body === false && hrtime(true) >= $deadline) {
            break;
        }
        if ($body === false || !preg_match('~^HTTP/\S+ 200(?: |$)~', $http_response_header[0] ?? '')) {
            throw new RuntimeException('Nacos readiness request failed: ' . ($http_response_header[0] ?? 'no response'));
        }
        $data = json_decode($body, true, 512, JSON_THROW_ON_ERROR);
        if (!is_array($data) || !isset($data['hosts']) || !is_array($data['hosts'])) {
            throw new RuntimeException('Nacos readiness returned an invalid instance list');
        }
        foreach ($data['hosts'] as $node) {
            if (($node['ip'] ?? null) === $ip && ($node['port'] ?? null) === $port
                && ($node['healthy'] ?? null) === true && ($node['enabled'] ?? null) === true) {
                return;
            }
        }
        if (Swoole\Coroutine::getCid() >= 0) {
            Swoole\Coroutine::sleep(0.02);
        } else {
            usleep(20_000);
        }
    } while (hrtime(true) < $deadline);
    throw new RuntimeException('Nacos registration was not visible within 3 seconds: ' . $service);
}
