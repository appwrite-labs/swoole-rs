"""tools/badges.py counts passing PHPTs and speed."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from tools import badges  # noqa: E402

# `gh run download RUN -p 'callgrind-*' -D DIR`: writes callgrind-1, then fails on callgrind-2
# with the 502 of #6047 while the count in $FAKE_FAILURES lasts.
FAKE_GH = '''#!/bin/sh
for directory; do :; done
mkdir -p "$directory/callgrind-1" && echo '{"a": 1}' > "$directory/callgrind-1/callgrind.json"
left=$(cat "$FAKE_FAILURES")
if [ "$left" -gt 0 ]; then
    echo $((left - 1)) > "$FAKE_FAILURES"
    echo 'error downloading callgrind-2: HTTP 502: Server Error' >&2
    exit 1
fi
mkdir -p "$directory/callgrind-2" && echo '{"b": 2}' > "$directory/callgrind-2/callgrind.json"
'''


class Badges(unittest.TestCase):
    def test_phpt_counts_cargo_passes_over_every_pinned_test(self):
        rows = [{'test': 'a', 'engine': 'upstream', 'status': 'passed'}, {'test': 'a', 'engine': 'cargo', 'status': 'passed'},
                {'test': 'b', 'engine': 'upstream', 'status': 'passed'}, {'test': 'b', 'engine': 'cargo', 'status': 'failed'},
                {'test': 'c', 'engine': 'upstream', 'status': 'skipped'}, {'test': 'c', 'engine': 'cargo', 'status': 'skipped'},
                {'test': 'd', 'engine': 'upstream', 'status': 'passed'}, {'test': 'd', 'engine': 'cargo', 'status': 'failed', 'rerun': 'passed'}]
        self.assertEqual(badges.phpt_passing(rows), (2, 4))
        # Another job's gate (a build variant) passes b; c can't apply here.
        rows.append({'test': 'b', 'engine': 'cargo', 'status': 'passed'})
        self.assertEqual(badges.phpt_passing(rows, {'c': 'darwin only'}), (3, 3))

    def test_speed_counts_workloads_faster_than_upstream_and_names_the_slowest(self):
        result = {'requests': 10, 'instructions_per_request': {
            'plaintext': {'cargo': 103.0, 'upstream': 100.0}, 'timer': {'cargo': 80.0, 'upstream': 100.0},
            'websocket': {'cargo': 120.0, 'upstream': 100.0}}}
        badge, table = badges.speed(result, {'plaintext': 1.05, 'websocket': 1.1}, 'abcdef0123')
        self.assertEqual(badge['message'], '1/3 faster · slowest websocket 1.20×')
        self.assertEqual(badge['color'], 'orange')
        self.assertIn('| websocket | 120 | 100 | 1.2000× | 1.1× | ❌ |', table)
        self.assertIn('| timer | 80 | 100 | 0.8000× |  | ✅ |', table)
        self.assertIn('`abcdef0`', table)

    def test_merge_reads_the_newest_finished_run(self):
        self.assertEqual(badges.merge('abcdef0123:success'),
                         badges.endpoint('merge tier', 'passing @ abcdef0', 'brightgreen'))
        self.assertEqual(badges.merge('abcdef0123:failure'),
                         badges.endpoint('merge tier', 'failing @ abcdef0', 'red'))

    def test_unsafe_table_lists_crates_most_first_and_marks_forbid(self):
        table = badges.unsafe_table({'zend': 1200, 'clients': 0, 'server': 3400},
                                    {'zend': True, 'clients': False, 'server': True}, 'abcdef0123')
        self.assertLess(table.index('`server`'), table.index('`zend`'))
        self.assertLess(table.index('`zend`'), table.index('`clients`'))
        self.assertIn('| `server` | 3,400 |  |', table)
        self.assertIn('| `clients` | 0 | ✅ |', table)
        self.assertIn('`abcdef0`', table)
        self.assertIn('Total 4,600.', table)

    def test_artifact_downloads_retry_a_partial_shard_set_and_never_leave_one(self):
        """badges.yml takes the callgrind shards with tools/download.sh: a 502 partway through is
        retried from an empty directory, and failures that outlast the retries exit 1 with no
        directory, so no partial set reaches a badge (#6047)."""
        workflow = (ROOT / '.github/workflows/badges.yml').read_text()
        runs = workflow[workflow.index('- name: Find merge-tier runs'):workflow.index('- name: File callgrind ratchet')]
        self.assertNotIn('gh run download', runs)
        self.assertIn('tools/download.sh "$run" gate "${wanted[@]}"', runs)
        self.assertIn('tools/download.sh "$run" "$dir" -p \'callgrind-*\'', runs)
        for failures, code, shards in [(1, 0, ['callgrind-1', 'callgrind-2']), (5, 1, None)]:
            with self.subTest(failures=failures), tempfile.TemporaryDirectory() as temp:
                gh, counter, target = Path(temp) / 'gh', Path(temp) / 'failures', Path(temp) / 'cg'
                gh.write_text(FAKE_GH)
                gh.chmod(0o755)
                counter.write_text(str(failures))
                env = {**os.environ, 'PATH': temp + os.pathsep + os.environ['PATH'], 'FAKE_FAILURES': str(counter),
                       'DOWNLOAD_BACKOFF': '0'}
                result = subprocess.run([ROOT / 'tools/download.sh', '7', target, '-p', 'callgrind-*'],
                                        env=env, capture_output=True, text=True)
                self.assertEqual(result.returncode, code, result.stderr)
                self.assertEqual(sorted(path.name for path in target.iterdir()) if target.exists() else None, shards)


if __name__ == '__main__':
    unittest.main()
