"""Lifetime and ownership invariants of the Cargo build, as PHP can reach them.

Each `tests/modules/<module>/lifetimes/<case>.php` states its invariant, exits 0, writes
nothing to stderr and prints exactly `<case>.out`. A module's phase selects its own cases
(`-k <module>/`).
"""
import subprocess

import pytest

from tools.harness import ROOT, run_isolated

DIRECTORIES = ['tests/modules/clients/lifetimes', 'tests/modules/hooks/lifetimes', 'tests/modules/httpbindings/lifetimes',
               'tests/modules/ports/lifetimes', 'tests/modules/zend/lifetimes']
CASES = sorted(case for directory in DIRECTORIES for case in (ROOT / directory).glob('*.php'))
NATIVE_CURL = 'exit(SWOOLE_HOOK_ALL & SWOOLE_HOOK_NATIVE_CURL ? 0 : 3);'


@pytest.mark.parametrize('case', CASES, ids=lambda case: f'{case.parts[-3]}/{case.stem}')
def test_lifetime(engine, case):
    if case.stem.startswith('curl_') and subprocess.run(engine.command('-r', NATIVE_CURL)).returncode == 3:
        pytest.skip('this build has no native cURL hook (--enable-swoole-curl)')
    result = run_isolated(engine.command(case), timeout=120)
    assert (result.returncode, result.stderr) == (0, ''), result.stdout + result.stderr
    assert result.stdout == case.with_suffix('.out').read_text()
