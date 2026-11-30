"""A Coroutine\\Http\\Server with package_length_func serves three connections: each owns its length function."""
from pathlib import Path

from tools.harness import run_isolated


def test_coro_length_func(engine):
    result = run_isolated(engine.command(Path(__file__).with_name('coro_length_func.php')), timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, 'get 0 = 200 ok\nget 1 = 200 ok\nget 2 = 200 ok\nafter\n', '')
