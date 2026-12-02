#!/usr/bin/env python3
"""Process/pool failure handling with real descriptors and callable dispatch."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT))
from tools.harness import parse_engines, run_isolated, write_report

SIGNALS = ('SigPnd', 'ShdPnd', 'SigBlk', 'SigCgt')


def group_state(group):
    """Each live process of a timed-out case's group, as the kernel has it before cleanup: whether
    a worker or the parent sleeps in poll or wait4, and with which signals pending (#6033)."""
    state = []
    for proc in sorted(Path('/proc').glob('[0-9]*'), key=lambda path: int(path.name)):
        try:
            stat = (proc / 'stat').read_text().rsplit(')', 1)[1].split()
            if int(stat[2]) != group:
                continue
            status = dict(line.split(':', 1) for line in (proc / 'status').read_text().splitlines())
            state.append(dict(pid=int(proc.name), ppid=int(stat[1]), state=stat[0],
                              comm=(proc / 'comm').read_text().strip(), wchan=(proc / 'wchan').read_text(),
                              syscall=(proc / 'syscall').read_text().split()[0],
                              **{name: status[name].strip() for name in SIGNALS}))
        except (OSError, ValueError, KeyError):
            continue  # exited meanwhile, or a field this kernel doesn't show
    return state


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--engine', action='append', required=True)
    parser.add_argument('--php', default='php')
    parser.add_argument('--php-extension', action='append', default=[])
    parser.add_argument('--case', action='append', choices=['callback', 'pipe', 'listen', 'flags', 'worker-stop', 'message-worker-stop'])
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    report = dict(passed=False, engines=[], cases=[])
    if sys.platform != 'linux':
        report['unsupported'] = 'Linux fcntl interposition required'
        write_report(args.output, report)
        return 2
    directory = ROOT / 'target/process-failures'
    directory.mkdir(parents=True, exist_ok=True)
    fault = directory / 'fcntl_fault.so'
    cases = args.case or ['callback', 'pipe', 'listen', 'flags', 'worker-stop', 'message-worker-stop']
    # Parallel gates may already have the published library loaded in PHP.
    with tempfile.TemporaryDirectory(dir=directory) as build:
        compiled = Path(build) / fault.name
        subprocess.run(['cc', '-shared', '-fPIC', '-Wall', '-Wextra', '-Werror',
                        str(Path(__file__).with_name('fcntl_fault.c')), '-ldl', '-o', str(compiled)], check=True)
        compiled.replace(fault)
    for engine in parse_engines(args.engine, args.php, args.php_extension):
        report['engines'].append(engine.metadata())
        for case in cases:
            env = dict(os.environ)
            if case in ('flags', 'worker-stop', 'message-worker-stop'):
                env['SWR_TEST_FAULT_EXTENSION'] = str(engine.extension)
                original = env.get('LD_PRELOAD', '')
                env['SWR_TEST_ORIGINAL_PRELOAD'] = original
                env['LD_PRELOAD'] = str(fault) + (':' + original if original else '')
            snapshot = []
            try:
                result = run_isolated(engine.command(Path(__file__).with_suffix('.php'), case), timeout=20, env=env,
                                      before_cleanup=lambda group: snapshot.extend(group_state(group)))
            except subprocess.TimeoutExpired as error:
                def text(value):
                    return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
                row = dict(engine=engine.name, case=case, timed_out=True, stdout=text(error.stdout),
                           stderr=text(error.stderr), processes=snapshot)
                report['cases'].append(row)
                write_report(args.output, report)
                print(json.dumps(row), file=sys.stderr)
                return 1
            row = dict(engine=engine.name, case=case, exit=result.returncode,
                       stdout=result.stdout, stderr=result.stderr)
            report['cases'].append(row)
            write_report(args.output, report)
            if (result.returncode, result.stdout, result.stderr) != (0, 'OK\n', ''):
                print(json.dumps(row), file=sys.stderr)
                return 1
    report['passed'] = True
    write_report(args.output, report)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
