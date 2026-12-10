"""Server\\Port set() and on() re-entered from an error handler and from a replaced callback's destructor."""
from pathlib import Path

from tools.harness import run_isolated

EXPECTED = '''server.new = Swoole\\Server
listen = Swoole\\Server\\Port
  warning(512): unsupported option [no_such_option]
  nested set = true
  nested on = true
#0 [internal function]: Swoole\\Server\\Helper::checkOptions()
#1 FIXTURE(31): Swoole\\Server\\Port->set()
#2 FIXTURE(7): CLOSURE()
#3 FIXTURE(31): s()
set = true
setting = {"open_eof_check":false,"no_such_option":1,"connection_max_memory":4096,"open_length_check":false}
on = true
  destruct
  nested on = true
on again = true
getCallback = true
after
'''


def test_callback_reentry(engine):
    fixture = Path(__file__).with_name('callback_reentry.php')
    result = run_isolated(engine.command(fixture), timeout=10)
    major, minor = map(int, engine.metadata()['php'].split('.')[:2])
    closure = f'{{closure:{fixture}:31}}' if (major, minor) >= (8, 4) else '{closure}'
    expected = EXPECTED.replace('FIXTURE', str(fixture)).replace('CLOSURE', closure)
    assert (result.returncode, result.stdout, result.stderr) == (0, expected, '')
