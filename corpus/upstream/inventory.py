#!/usr/bin/env python3
"""Write a run.py manifest for every pinned upstream PHPT, or one shard of them,
optionally of some families (tests/<family>/) only, or of those that skip up to some PHP release.

Every other file under tests/ (fixtures, helpers) becomes a support file, as do
the fixtures tests reach outside tests/ (examples/, package.xml, the HTTP fuzz
cases), so tests run with their original surroundings.
Tests and expectations are unchanged.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from tools.build_upstream import COMMIT, prepare_pin
from tools.harness import ROOT


def shard(paths, index, count):
    """Every count-th path from index (1-based), so slow families spread across shards."""
    return [path for position, path in enumerate(sorted(paths)) if position % count == index - 1]


# Outside tests/, but read by tests: config.php's TEST_IMAGE*, DOCUMENT_ROOT and
# SOURCE_ROOT_PATH fixtures, and the static handlers' document_root (examples/).
FIXTURES = ['README.md', 'docs/swoole-logo.svg', 'examples', 'package.xml', 'core-tests/fuzz/cases']
# Each shard pays about 2 minutes of runner start, services and setup, so the PR tier runs one
# per PER_SHARD tests (about 1.5 minutes of them), up to the merge tier's MAX_SHARDS. Nine,
# because the shards are the merge queue's longest chain and the whole corpus is 17 minutes
# of tests run one at a time: the slowest of nine takes 2.5 minutes, of six 3.7.
PER_SHARD, MAX_SHARDS = 150, 9


def blobs(source):
    listing = subprocess.check_output(['git', '-C', str(source), 'ls-tree', '-r', COMMIT, 'tests', *FIXTURES],
                                      text=True)
    for line in listing.splitlines():
        meta, path = line.split('\t', 1)
        if meta.split()[1] == 'blob':
            yield path


def blob(source, path):
    return subprocess.check_output(['git', '-C', str(source), 'cat-file', 'blob', f'{COMMIT}:{path}'])


def digest(source, path):
    return hashlib.sha256(blob(source, path)).hexdigest()


# How a SKIPIF section turns older PHP away: skipif.inc's helper, or a comparison of its own.
VERSION_SKIP = r"skip_if_php_version_lower_than\('([0-9.]+)'\)|PHP_VERSION_ID *< *([0-9]+)"


def minimum_php(phpt):
    """The oldest PHP release a PHPT's SKIPIF section lets through, as (major, minor); (0, 0) when any."""
    skipif = phpt.partition('--SKIPIF--')[2].partition('--FILE--')[0]
    return max(((*map(int, name.split('.')[:2]),) if name else (int(number) // 10000, int(number) // 100 % 100)
                for name, number in re.findall(VERSION_SKIP, skipif)), default=(0, 0))


def needing_php_above(source, version):
    """The PHPTs that skip on PHP `version` (major, minor) and older, so only a run on a newer PHP shows them.
    Whatever else such a test needs (a driver, a service, ZTS) stays with its SKIPIF, which that run executes."""
    listing = subprocess.check_output(['git', '-C', str(source), 'grep', '-lE', VERSION_SKIP, COMMIT, '--', 'tests'],
                                      text=True)
    paths = [line.split(':', 1)[1] for line in listing.splitlines() if line.endswith('.phpt')]
    return {path for path in paths if minimum_php(blob(source, path).decode(errors='replace')) > version}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, default=ROOT / 'target/upstream/src',
                        help='The pin checkout; cloned at the pinned tag when missing')
    parser.add_argument('--shard', default='1/1', help='INDEX/COUNT, 1-based')
    parser.add_argument('--module', action='append', help='Only this family; repeatable. Applied before sharding')
    parser.add_argument('--php-above', metavar='MAJOR.MINOR', help='Only the tests that skip on this PHP release and '
                        'older, which a run on a newer PHP alone shows. Applied before sharding')
    output = parser.add_mutually_exclusive_group(required=True)
    output.add_argument('--output', type=Path)
    output.add_argument('--plan', action='store_true', help="Print the shard matrix for these tests, a JSON list of indexes")
    args = parser.parse_args()
    index, count = map(int, args.shard.split('/'))
    if not 1 <= index <= count:
        parser.error('--shard must be INDEX/COUNT with 1 <= INDEX <= COUNT')
    if not args.source.exists():
        args.source.parent.mkdir(parents=True, exist_ok=True)
        prepare_pin(args.source)
    paths = list(blobs(args.source))
    newer = needing_php_above(args.source, tuple(map(int, args.php_above.split('.')))) if args.php_above else None
    tests = shard([path for path in paths if path.endswith('.phpt')
                   and (not args.module or path.split('/')[1] in args.module)
                   and (newer is None or path in newer)], index, count)
    if args.plan:
        print(json.dumps(list(range(1, min(MAX_SHARDS, max(1, -(-len(tests) // PER_SHARD))) + 1))))
        return 0
    support = [path for path in paths if not path.endswith('.phpt') and not path.startswith('tests/include/')]
    manifest = {'repository': 'https://github.com/swoole/swoole-src', 'commit': COMMIT,
                'tests': [{'path': path, 'sha256': digest(args.source, path), 'module': path.split('/')[1],
                           'requires': []} for path in tests],
                'support_files': [{'path': path, 'sha256': digest(args.source, path)} for path in support]}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(manifest, indent=1) + '\n')
    print(f'{len(tests)} tests, {len(support)} support files -> {args.output}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
