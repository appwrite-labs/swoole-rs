#!/usr/bin/env python3
"""Process/pool failure handling with real descriptors and callable dispatch."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT))
from tools.harness import parse_engines, run_isolated, write_report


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
    subprocess.run(['cc', '-shared', '-fPIC', '-Wall', '-Wextra', '-Werror',
                    str(Path(__file__).with_name('fcntl_fault.c')), '-ldl', '-o', str(fault)], check=True)
    for engine in parse_engines(args.engine, args.php, args.php_extension):
        report['engines'].append(engine.metadata())
        for case in cases:
            env = dict(os.environ)
            if case in ('flags', 'worker-stop', 'message-worker-stop'):
                env['SWR_TEST_FAULT_EXTENSION'] = str(engine.extension)
                env['LD_PRELOAD'] = str(fault) + (':' + env['LD_PRELOAD'] if env.get('LD_PRELOAD') else '')
            result = run_isolated(engine.command(Path(__file__).with_suffix('.php'), case), timeout=20, env=env)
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
