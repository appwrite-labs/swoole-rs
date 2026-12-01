"""Client size exceptions, failure ordering and retained socket framing."""
from pathlib import Path

import pytest

from tools.harness import run_isolated


@pytest.mark.parametrize('kind', ['sync', 'coro', 'socket'])
def test_size_setting_failure(engine, kind):
    result = run_isolated(engine.command(Path(__file__).with_name('settings.php'), kind), timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, 'passed\n', ''), result
