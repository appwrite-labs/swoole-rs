"""A real msgget permission failure reports its key, effective uid and errno."""
import ctypes
import errno
import os
import secrets
import sys

import pytest

from tools.harness import run_isolated


@pytest.mark.skipif(sys.platform != 'linux' or os.geteuid() == 0, reason='requires Linux SysV IPC permission checks as a non-root user')
def test_msgget_warning(engine, tmp_path):
    libc = ctypes.CDLL(None, use_errno=True)
    key = secrets.randbelow(2**30) + 1
    queue = libc.msgget(key, 0o1000 | 0o2000 | 0o200)  # IPC_CREAT | IPC_EXCL, write only
    assert queue >= 0, os.strerror(ctypes.get_errno())
    log = tmp_path / 'queue.log'
    code = r'''
    Swoole\Coroutine::set(['log_file' => $argv[1]]);
    $process = new Swoole\Process(static function () {});
    echo json_encode($process->useQueue((int) $argv[2])), "\n";
    '''
    try:
        result = run_isolated(engine.command('-r', code, '--', log, key), timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (0, 'false\n', ''), result
        lines = log.read_text().splitlines()
        assert len(lines) == 1, lines
        assert lines[0].split('WARNING\t', 1)[1] == (
            f'MsgQueue::MsgQueue(): msgget(key={key}, uid={os.geteuid()}) failed, '
            f'Error: {os.strerror(errno.EACCES)}[{errno.EACCES}]')
    finally:
        assert libc.msgctl(queue, 0, None) == 0  # IPC_RMID
