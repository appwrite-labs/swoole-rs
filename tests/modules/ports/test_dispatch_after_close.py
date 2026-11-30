"""A package dispatched after its worker closed the session leaves that worker's queued answer and close in order."""
from pathlib import Path

from tools.harness import run_isolated

EXPECTED = '''closed before the second dispatch = true
answer = "answer to first\\n"
eof = true
received = 1
server exit = 0
'''


def test_dispatch_after_close(engine):
    fixture = Path(__file__).with_name('dispatch_after_close.php')
    result = run_isolated(engine.command(fixture), timeout=30)
    assert (result.returncode, result.stdout, result.stderr) == (0, EXPECTED, '')
