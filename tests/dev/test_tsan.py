"""tools/tsan.py's LIMIT counts every report outside upstream's runs, exit_guard's included, and
their text reaches the artifact under the PHPT that wrote it."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from tools import tsan  # noqa: E402


class OutsideUpstream(unittest.TestCase):
    def test_upstream_runs_are_left_out(self):
        counts = {'upstream': 5, 'upstream-guard': 3, 'cargo': 2, 'cargo-guard': 1}
        self.assertEqual(tsan.outside_upstream(counts), 3)


RACE = """==================
WARNING: ThreadSanitizer: data race (pid=4242)
  Write of size 8 at 0x7b0400000010 by thread T1:
    #0 swoole_rs::thread::map::set crates/thread/src/map.rs:41 (cargo.so+0x1234)
SUMMARY: ThreadSanitizer: data race crates/thread/src/map.rs:41 in swoole_rs::thread::map::set
==================
"""


class Canary(unittest.TestCase):
    def test_timeout_fails_and_retains_the_partial_report(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            reports = root / 'reports'
            (root / 'phpt').mkdir()

            def timeout(command, **kwargs):
                (reports / 'canary/report.1').write_text('partial report')
                raise subprocess.TimeoutExpired(command, kwargs['timeout'])

            with mock.patch.object(subprocess, 'run', side_effect=timeout):
                self.assertFalse(tsan.check_canary('php', 'canary.so', {}, root, 5))
            self.assertIn('partial report', (root / 'phpt/reports.txt').read_text())

    def test_only_the_preload_probe_runs_without_the_symbolizer(self):
        with tempfile.TemporaryDirectory() as directory:
            reports = Path(directory)
            self.assertIn('symbolize=0', tsan.sanitized(reports, 'canary')['TSAN_OPTIONS'].split(':'))
            for run in ('cargo', 'upstream', 'cargo-guard'):
                self.assertNotIn('symbolize=0', tsan.sanitized(reports, run)['TSAN_OPTIONS'].split(':'))

    def test_requires_a_data_race_in_the_canary_itself(self):
        with tempfile.TemporaryDirectory() as directory:
            reports = Path(directory)
            self.assertFalse(tsan.canary_reported(reports))
            log = reports / 'report.1'
            for text in ('', 'Failed to use external symbolizer', RACE,
                         RACE + 'WARNING: ThreadSanitizer: deadlock in canary.so'):
                log.write_text(text)
                self.assertFalse(tsan.canary_reported(reports))
            for frame in ('canary.so+0x1234', 'tools/tsan_canary.rs:12'):
                log.write_text(RACE.replace('cargo.so+0x1234', frame))
                self.assertTrue(tsan.canary_reported(reports))


class Kept(unittest.TestCase):
    def test_a_cargo_report_keeps_its_text_and_test_and_upstream_stays_out(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            reports = root / 'reports'
            # The PHP every run.py process starts, standing in for the instrumented one: it prints
            # where TSan would write.
            php = root / 'php'
            php.write_text('#!/bin/sh\necho "$TSAN_OPTIONS"\n')
            php.chmod(0o755)
            named = root / 'named-php'
            named.write_text(tsan.named(php, reports / 'cargo'))
            named.chmod(0o755)

            def log_path(*args, **env):
                return subprocess.run([named, *args], env=env, capture_output=True, text=True, check=True).stdout.strip()

            self.assertEqual(log_path('/s/tests/run-tests.php', '-p', '/t/php', '/s/tests/swoole_thread/map.phpt',
                                      TSAN_OPTIONS='log_path=/r/report'), 'log_path=/r/report')
            for section in ('map.php', 'map.skip.php', 'map.clean.php'):
                self.assertEqual(log_path('-d', 'auto_prepend_file=/s/prepend.php', '-f', f'/s/tests/swoole_thread/{section}',
                                          TSAN_OPTIONS='log_path=/r/report'),
                                 f'log_path=/r/report:log_path={reports}/cargo/swoole_thread-map')
            # A server the test starts is still that test's.
            self.assertTrue(log_path('/s/tests/include/server.php', TSAN_PHPT='swoole_thread-map', TSAN_OPTIONS='')
                            .endswith(f'{reports}/cargo/swoole_thread-map'))

            (reports / 'cargo').mkdir(parents=True)
            (reports / 'cargo/swoole_thread-map.4242').write_text(RACE)
            (reports / 'upstream').mkdir()
            (reports / 'upstream/swoole_thread-map.17').write_text('upstream race in swoole_thread.cc')
            output = root / 'reports.txt'
            tsan.kept(reports, output)
            text = output.read_text()
            self.assertIn('==== cargo: swoole_thread-map (swoole_thread-map.4242)', text)
            self.assertIn(RACE, text)
            self.assertNotIn('upstream', text)


if __name__ == '__main__':
    unittest.main()
