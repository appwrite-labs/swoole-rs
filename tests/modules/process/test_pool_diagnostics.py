"""Process-pool IPC and worker ID diagnostics from final Swoole 6.3."""
import json

import pytest

from tools.harness import run_isolated


@pytest.mark.parametrize('ipc', [0, 1])
def test_pool_send_message(engine, ipc):
    code = r'''
    $pool = new Swoole\Process\Pool(1, (int) $argv[1]);
    $pool->on('workerStart', static function ($pool) {
        $warnings = [];
        set_error_handler(static function ($severity, $message) use (&$warnings) {
            $warnings[] = $message;
        });
        $results = [];
        foreach ([-1, 1, PHP_INT_MAX] as $worker) {
            $results[] = $pool->sendMessage('data', $worker);
        }
        restore_error_handler();
        echo json_encode([$results, $warnings]), "\n";
        $pool->shutdown();
    });
    $pool->start();
    '''
    result = run_isolated(engine.command('-r', code, '--', ipc), timeout=10)
    assert result.returncode == 0 and not result.stderr, result
    results, warnings = json.loads(result.stdout)
    assert results == [False] * 3
    expected = ([f'invalid worker_id[{worker}]' for worker in (-1, 1, 2**63 - 1)] if ipc == 1 else
                ['unsupported ipc type[0], sendMessage requires SWOOLE_IPC_UNIXSOCK'] * 3)
    assert warnings == ['Swoole\\Process\\Pool::sendMessage(): ' + message for message in expected]
