"""Unsafe functions dispatch normally between coroutine runs and remain absent when disabled by PHP."""
from pathlib import Path

import pytest

from tools.harness import run_isolated


@pytest.mark.parametrize('disabled', ['', 'pcntl_fork,pcntl_wait,http_get_last_response_headers'])
def test_unsafe_functions(engine, disabled):
    fixture = Path(__file__).with_name('unsafe_functions.php')
    result = run_isolated(engine.command('-d', f'disable_functions={disabled}', fixture), timeout=30)
    assert (result.returncode, result.stdout, result.stderr) == (0, 'DONE\n', '')
