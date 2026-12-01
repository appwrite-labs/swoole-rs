"""Library service startup preserves failures and only retries the observed Oracle race."""
from pathlib import Path
import json
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from corpus.library import run

ORACLE_FAILURE = """ORA-00442: Oracle Database Express Edition (XE) single instance violation error
ORA-27300: OS system dependent operation:read failed with status: 3
ORA-27301: OS failure message: No such process
ORA-27302: failure occurred at: sxecheck2
"""


class LibraryServices(unittest.TestCase):
    def start(self, stopped, log=ORACLE_FAILURE, ready=True, recreate=0):
        evidence = Path('target/reports/library-test/services')
        def compose(*args):
            return subprocess.CompletedProcess(args, recreate if args[0] == 'up' else 0,
                                               stdout=log, stderr='')
        with patch.object(run.subprocess, 'run'), patch.object(run, 'stopped', side_effect=stopped), \
                patch.object(run, 'ready', return_value=ready) as probe, \
                patch.object(run, 'compose', side_effect=compose) as commands, \
                patch.object(run, 'keep_evidence') as keep, patch.object(run.time, 'sleep'):
            result = run.start_services(evidence, attempts=len(stopped), interval=0)
        return result, commands, keep, probe

    def test_recovers_once_before_testing_readiness(self):
        result, commands, keep, probe = self.start([['oracle'], []])
        self.assertTrue(result)
        self.assertEqual(probe.call_count, 1)
        commands.assert_any_call('up', '-d', '--no-deps', '--force-recreate',
                                 '--renew-anon-volumes', 'oracle')
        keep.assert_called_once_with(Path('target/reports/library-test/services/oracle-first-start'))

    def test_repeated_failure_is_not_ready_even_with_old_ready_log(self):
        result, commands, keep, probe = self.start([['oracle'], ['oracle']])
        self.assertFalse(result)
        probe.assert_not_called()
        self.assertEqual(sum(c.args[0] == 'up' for c in commands.call_args_list), 1)
        self.assertEqual(keep.call_count, 2)

    def test_other_failures_do_not_retry(self):
        for stopped, log in [(['mysql'], ORACLE_FAILURE), (['mysql', 'oracle'], ORACLE_FAILURE),
                             (['oracle'], 'ORA-00442: different cause')]:
            with self.subTest(stopped=stopped, log=log):
                result, commands, keep, probe = self.start([stopped], log)
                self.assertFalse(result)
                self.assertFalse(any(c.args[0] == 'up' for c in commands.call_args_list))
                probe.assert_not_called()
                keep.assert_called_once()

    def test_failed_recreation_and_readiness_timeout_fail(self):
        for stopped, ready, recreate in [([['oracle']], True, 1), ([[], []], False, 0)]:
            with self.subTest(stopped=stopped):
                result, _, keep, _ = self.start(stopped, ready=ready, recreate=recreate)
                self.assertFalse(result)
                self.assertEqual(keep.call_args.args, (Path('target/reports/library-test/services'),))


class LibraryGate(unittest.TestCase):
    """main()'s exits: failed tests are 1, a control that passed nothing is 3 (#5432)."""
    def run_main(self, control, other=None):
        import os, tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'source/vendor/bin').mkdir(parents=True)
            (root / 'source/vendor/bin/counit').write_text('')
            engines = {'upstream': control, **({'cargo': other} if other else {})}
            seen = []
            def engine(name, _path, output, _php, _timeout):
                seen.append(output)
                (output / name).mkdir(parents=True, exist_ok=True)
                return engines[name]
            argv = ['run.py', '--output', 'relative-out', *[f'--engine={n}=/{n}.so' for n in engines]]
            cwd = os.getcwd()
            os.chdir(root)
            try:
                with patch.object(sys, 'argv', argv), patch.object(run, 'SOURCE', root / 'source'), \
                        patch.object(run, 'run_engine', side_effect=engine), \
                        patch.object(run, 'git', return_value='abc'), patch.object(run, 'summary'), \
                        self.assertRaises(SystemExit) as exit:
                    run.main()
            finally:
                os.chdir(cwd)
        # A relative --output reaches the engine run absolute, so its ini is found from SOURCE.
        self.assertTrue(all(output.is_absolute() for output in seen), seen)
        return exit.exception.code

    def test_control_that_passes_nothing_exits_3(self):
        self.assertEqual(self.run_main({'t': ('failed', '')}), 3)

    def test_failed_tests_exit_1_and_none_exit_0(self):
        self.assertEqual(self.run_main({'t': ('passed', '')}, {'t': ('failed', '')}), 1)
        self.assertEqual(self.run_main({'t': ('passed', '')}, {'t': ('passed', '')}), 0)


class NacosFixture(unittest.TestCase):
    def test_preparation_preserves_assertions_and_single_resolver_read(self):
        original = '''<?php
        $this->assertTrue($ns->join($service_name, $ip, $port));
        $rs = $ns->getCluster($service_name);
        $this->assertEquals(1, $rs->count());
        $node = $rs->pop();
        $this->assertNotEmpty($node);
        $this->assertEquals($ip, $node['host']);
        $this->assertEquals($port, $node['port']);
        $this->assertTrue($ns->leave($service_name, $ip, $port));
'''
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            path = source / 'tests/unit/NameResolverTest.php'
            path.parent.mkdir(parents=True)
            path.write_text(original)
            with patch.object(run, 'SOURCE', source):
                run.prepare_nacos_fixture()
                prepared = path.read_text()
                run.prepare_nacos_fixture()
                self.assertEqual(path.read_text(), prepared)
                self.assertEqual(prepared.count('$ns->getCluster('), 1)
                self.assertEqual([line for line in prepared.splitlines() if '$this->assert' in line],
                                 [line for line in original.splitlines() if '$this->assert' in line])
                self.assertLess(prepared.index('swoole_tests_wait_for_nacos'), prepared.index('$ns->getCluster'))
                self.assertEqual((source / 'nacos-ready.php').read_bytes(), (run.HERE / 'nacos-ready.php').read_bytes())
                path.write_text('<?php // changed upstream fixture')
                with self.assertRaisesRegex(RuntimeError, 'registration changed'):
                    run.prepare_nacos_fixture()

    @unittest.skipUnless(shutil.which('php'), 'PHP is required for the Nacos fixture protocol test')
    def test_readiness_waits_for_the_endpoint_and_fails_closed(self):
        node = {'ip': '127.0.0.1', 'port': 12345, 'healthy': True, 'enabled': True}
        ready = (200, json.dumps({'hosts': [node]}))
        empty = (200, '{"hosts":[]}')
        for case in [
                ([empty, (200, json.dumps({'hosts': [{**node, 'port': 9999}]})), ready], None),
                ([(503, 'unavailable'), ready], 'request failed'),
                ([(200, 'not json'), ready], 'Syntax error'),
                ([(200, '{}'), ready], 'invalid instance list'),
                ([empty], 'not visible within 3 seconds'),
                # A request still unanswered at the deadline is the deadline passing (#6000).
                ([(*empty, 3.5)], 'not visible within 3 seconds'),
                # PHP's stream timeout gives up up to a millisecond early, so a request
                # with the last few milliseconds fails just before the deadline (#6015).
                ([(*empty, 1.0)], 'not visible within 0.0115 seconds', '0.0115')]:
            responses, message, *timeout = case
            with self.subTest(responses=responses):
                requests = []
                class Handler(BaseHTTPRequestHandler):
                    def do_GET(self):
                        status, body, *stall = responses[min(len(requests), len(responses) - 1)]
                        requests.append(self.path)
                        if stall:
                            time.sleep(stall[0])
                        try:
                            self.send_response(status)
                            self.end_headers()
                            self.wfile.write(body.encode())
                        except BrokenPipeError:
                            pass  # The client gave up at its deadline.

                    def log_message(self, *_args):
                        pass

                with ThreadingHTTPServer(('127.0.0.1', 0), Handler) as server:
                    thread = threading.Thread(target=server.serve_forever)
                    thread.start()
                    try:
                        php = '''namespace Swoole { class Coroutine { static function getCid() { return -1; } } }
namespace { require $argv[1]; swoole_tests_wait_for_nacos($argv[2], 'fixture.service', '127.0.0.1', 12345, (float) ($argv[3] ?? 3.0)); }
'''
                        result = subprocess.run(['php', '-r', php, str(run.HERE / 'nacos-ready.php'),
                                                 f'http://127.0.0.1:{server.server_port}', *timeout],
                                                capture_output=True, text=True, timeout=6)
                    finally:
                        server.shutdown()
                        thread.join()
                if message is None:
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    self.assertEqual(len(requests), 3)
                else:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(message, result.stdout + result.stderr)
                    if len(responses) > 1:
                        self.assertEqual(len(requests), 1, 'protocol errors must not be retried')
                self.assertTrue(all('serviceName=fixture.service' in path and 'healthyOnly=true' in path
                                    for path in requests))


if __name__ == '__main__':
    unittest.main()
