"""An invalid task directory preserves server settings and process-wide hook flags."""
from pathlib import Path

from tools.harness import run_isolated


def test_invalid_task_tmpdir(engine):
    fixture = Path(__file__).with_name('task_tmpdir.php')
    result = run_isolated(engine.command(fixture), timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, '', ''), result
