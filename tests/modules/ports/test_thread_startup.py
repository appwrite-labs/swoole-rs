"""Thread startup failures must precede worker publication and preserve PHP exceptions."""
import os
from pathlib import Path
import shlex
import subprocess

import pytest

from tools.harness import run_isolated

HERE = Path(__file__).parent


@pytest.fixture
def thread_engine(engine):
    probe = run_isolated(engine.command('-r', 'exit(PHP_ZTS && defined("SWOOLE_THREAD") ? 0 : 3);'))
    if probe.returncode == 3:
        pytest.skip('requires ZTS with --enable-swoole-thread')
    assert (probe.returncode, probe.stdout, probe.stderr) == (0, '', '')
    return engine


def test_settings_exception_stops_startup(thread_engine):
    result = run_isolated(thread_engine.command(HERE / 'startup_exception.php'), timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, 'original exception\n', '')


def test_failed_listen_starts_no_workers(thread_engine, tmp_path):
    library = tmp_path / 'fail-listen.so'
    subprocess.run([*shlex.split(os.environ.get('CC', 'cc')), '-shared', '-fPIC',
                    str(HERE / 'fail_listen.c'), '-ldl', '-o', str(library)], check=True)
    marker = tmp_path / 'worker-started'
    result = run_isolated(thread_engine.command(HERE / 'listen_failure.php', marker),
                          env={**os.environ, 'LD_PRELOAD': str(library)}, timeout=10)
    assert not marker.exists(), 'a worker started before listen succeeded'
    assert (result.returncode, result.stdout, result.stderr) == (0, 'listen failed\n', '')


def test_failed_settings_restore_preserves_property(thread_engine, tmp_path):
    result = run_isolated(thread_engine.command(HERE / 'restore_settings.php', tmp_path / 'restored'), timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, 'settings preserved\n', '')


def test_before_start_helper_exception(engine):
    result = run_isolated(engine.command(HERE / 'helper_exception.php'), timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, 'helper exception\n', '')
