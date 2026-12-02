"""tools/ci.py against a fake gh: run states, failure annotations and phases, following replaced runs."""
from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from urllib.parse import parse_qs, urlsplit

ROOT = Path(__file__).resolve().parents[2]
# Runs are scripted per commit in FAKE_RUNS: {sha: [conclusion, ...]}, one entry
# consumed per `run list`.
FAKE_GH = '''#!/usr/bin/env python3
import json, os, sys, urllib.parse
from pathlib import Path
args = sys.argv[1:]
state = Path(os.environ['FAKE_STATE'])
data = json.loads(state.read_text())
with open(os.environ['FAKE_GH_LOG'], 'a') as log:
    log.write(' '.join(args) + '\\n')
def save():
    state.write_text(json.dumps(data))
call = ' '.join(args)
if call.startswith('api rate_limit --jq .resources.'):
    import time
    print(int(time.time()) + data.get('reset_in', 3600))
    sys.exit(0)
for kind, error in [('flaky', 'HTTP 502: Bad Gateway'), ('limited', 'API rate limit exceeded for user ID 1. (HTTP 403)')]:
    for prefix, count in data.get(kind, {}).items():
        if call.startswith(prefix) and count > 0:
            data[kind][prefix] = count - 1
            save()
            sys.stderr.write(error + '\\n')
            sys.exit(1)
rev = next((arg[4:] for arg in args if arg.startswith('rev=')), None)
query = args[-1]
if args[:3] == ['api', '-i', 'graphql'] and 'object(expression' in query:
    # A commit by name; a branch auto-merge deleted is no object.
    found = None
    if rev not in data.get('deleted', []) and 'checkSuites' not in query:
        found = {'oid': 'c' * 40}
    elif 'checkSuites' in query:
        # Its runs: the next of data['runs'][rev] (id 7), and main's completed runs (history) on it,
        # each under both workflows, with data['jobs'][run id] and their data['annotations'].
        queue = data['runs'].get(rev, [])
        conclusion = queue.pop(0) if len(queue) > 1 else (queue[0] if queue else None)
        save()
        runs = [(7, conclusion, 'u')] if conclusion is not None else []
        for row in data.get('history', []):
            if row.get('headSha', 'h' * 40) == rev and 'databaseId' in row:
                states = data.get('run_states', {}).get(str(row['databaseId']), [row['conclusion']])
                conclusion = states.pop(0) if len(states) > 1 else states[0]
                runs.append((row['databaseId'], conclusion, row['url']))
        save()
        def job(index, name, conclusion):
            return {'name': name, 'databaseId': index + 100, 'status': 'COMPLETED' if conclusion else 'IN_PROGRESS',
                    'conclusion': conclusion.upper() or None, 'startedAt': '2026-10-25T21:00:00Z',
                    'completedAt': '2026-10-25T21:00:31Z' if conclusion else None,
                    'annotations': {'nodes': data.get('annotations', {}).get(str(index + 100), [])}}
        found = {'checkSuites': {'nodes': [
            {'status': 'IN_PROGRESS' if conclusion == 'running' else 'COMPLETED',
             'conclusion': None if conclusion == 'running' else conclusion.upper(),
             'workflowRun': {'databaseId': run, 'url': url, 'workflow': {'resourcePath': '/o/r/actions/workflows/' + workflow}},
             'checkRuns': {'nodes': [job(index, *row) for index, row in
                                     enumerate(data.get('jobs', {}).get(str(run), [['rust', 'success']]))]}}
            for run, conclusion, url in runs for workflow in ('merge.yml', 'pr.yml', 'bench.yml')]}}
    print('HTTP/2.0 200 OK')
    print()
    print(json.dumps({'data': {'repository': {'object': found}}}))
elif args[0] == 'api' and args[1].endswith('/pulls'):
    print(json.dumps(data.get('commit_pulls', [])))
elif args[0] == 'api' and '/pulls?' in args[1]:
    print('e' * 40)
elif args[0] == 'api' and '/pulls/' in args[1]:
    queue = data['pulls'][args[1].rsplit('/', 1)[1]]
    pull = queue.pop(0) if len(queue) > 1 else queue[0]
    save()
    print(json.dumps({'html_url': 'p', 'merged': False, 'merge_commit_sha': None, **pull}))
elif args[0] == 'api' and args[1].startswith('search/issues?q='):
    if data.get('search') is None:
        sys.stderr.write('HTTP 403: API rate limit exceeded\\n')
        sys.exit(1)
    term = urllib.parse.unquote(args[1].split('=', 1)[1]).split('"')[1]
    print(json.dumps(data['search'].get(term, [])))
elif args[0] == 'api' and '/annotations' in args[1]:
    print(json.dumps(data.get('annotations', {}).get(args[1].split('/')[-2], [])))
elif args[:3] == ['api', '-i', 'graphql']:
    print('HTTP/2.0 200 OK')
    if 'scopes' in data:
        print('X-Oauth-Scopes: ' + data['scopes'])
    print()
    kind, key = ('issues', 'issues') if 'issues(' in args[-1] else ('pullRequests', 'queue')
    print(json.dumps({'data': {'repository': {kind: {'nodes': data.get(key, [])}}}}))
elif args[0] == 'api' and '-X' in args:
    pass
elif args[0] == 'api' and '/compare/' in args[1]:
    print(data.get('compare', 'ahead'))
elif args[0] == 'api' and '/actions/artifacts?' in args[1]:
    for row in data.get('artifacts', []):
        print(json.dumps({'expired': False, 'head_branch': 'main', 'repository_id': 1, 'head_repository_id': 1, **row}))
elif args[0] == 'api' and '/actions/workflows/' in args[1] and '/runs?' in args[1]:
    params = urllib.parse.parse_qs(urllib.parse.urlsplit(args[1]).query)
    rows = [row for row in data.get('history', [])
            if ('branch' not in params or row.get('headBranch', 'main') == params['branch'][0])
            and ('status' not in params or row.get('status', 'completed') == params['status'][0])
            and ('event' not in params or row.get('event') == params['event'][0])]
    size, page = int(params['per_page'][0]), int(params.get('page', ['1'])[0])
    rows = rows[(page - 1) * size:page * size]
    if '--jq' in args:
        print(json.dumps(rows))
    else:
        print(json.dumps({'workflow_runs': [dict(
            id=row['databaseId'], run_attempt=row['attempt'], head_sha=row.get('headSha', 'h' * 40),
            head_branch=row.get('headBranch', 'main'), html_url=row.get('url', 'u'), event=row['event'],
            created_at=row.get('createdAt', '2026-11-16T00:00:00Z'),
            run_started_at=row.get('startedAt', '2026-11-16T00:00:10Z'),
            updated_at=row.get('updatedAt', '2026-11-16T00:01:00Z'),
            status=row.get('status', 'completed'), conclusion=row.get('conclusion', 'success')) for row in rows]}))
elif args[0] == 'api':
    print('c' * 40)
elif args[:2] == ['run', 'list'] and '--json' in args and 'attempt' in args[args.index('--json') + 1].split(','):
    sys.stderr.write('Unknown JSON field: "attempt"')
    sys.exit(1)
elif args[:2] == ['run', 'list'] and '--commit' not in args:
    # History rows are completed runs unless they say otherwise.
    status = args[args.index('--status') + 1] if '--status' in args else None
    if status == 'pending':
        sys.stderr.write('invalid argument "pending" for "-s, --status" flag\\n')
        sys.exit(1)
    event = args[args.index('--event') + 1] if '--event' in args else None
    limit = int(args[args.index('--limit') + 1])
    print(json.dumps([{'headSha': 'h' * 40, **row} for row in data.get('history', [])
                      if (status is None or row.get('status', 'completed') == status)
                      and (event is None or row.get('event') == event)][:limit]))
elif args[:2] == ['run', 'download'] and '-n' in args:
    report = Path(args[args.index('-D') + 1]) / data['report']
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps({'engines': [{'name': 'upstream', 'php': data['php'][args[2]]}]}))
elif args[:2] == ['run', 'download']:
    rows = data.get('phases', {}).get(args[2])
    if rows is None:
        sys.exit(1)
    # A run's phases are one list, or one list per full-gates shard (artifacts phases-1, phases-2, ...).
    shards = rows if rows and isinstance(rows[0][0], list) else [rows]
    for index, shard in enumerate(shards, 1):
        loop = Path(args[args.index('-D') + 1]) / f'phases-{index}/target/reports/dev/x/loop.json'
        loop.parent.mkdir(parents=True)
        loop.write_text(json.dumps({'phases': [{'phase': row[0], 'failed': not row[1], **({'log_tail': row[2]} if len(row) > 2 else {})}
                                               for row in shard]}))
elif args[:2] == ['run', 'list']:
    sha = args[args.index('--commit') + 1]
    queue = data['runs'].get(sha, [])
    conclusion = queue.pop(0) if len(queue) > 1 else (queue[0] if queue else None)
    save()
    if conclusion is not None:
        running = conclusion == 'running'
        print(json.dumps([{'databaseId': 7, 'status': 'in_progress' if running else 'completed',
                           'conclusion': '' if running else conclusion, 'url': 'u'}]))
    else:
        print('[]')
elif args[:2] == ['run', 'view']:
    jobs = data.get('jobs', {}).get(args[2], [['rust', 'success']])
    # A job without a conclusion is still waiting for a runner.
    print(json.dumps({'jobs': [{'name': name, 'databaseId': index + 100, 'status': 'queued' if conclusion is None else 'completed',
                                'conclusion': conclusion,
                                'startedAt': '2026-10-25T21:00:00Z', 'completedAt': '2026-10-25T21:00:31Z'}
                               for index, (name, conclusion) in enumerate(jobs)]}))
'''


class Ci(unittest.TestCase):
    def ci(self, *args, runs, flags=('--poll', '0', '--json'), cwd=None, **extra):
        with tempfile.TemporaryDirectory() as temp:
            gh = Path(temp) / 'gh'
            gh.write_text(FAKE_GH)
            gh.chmod(0o755)
            state, log = Path(temp) / 'state.json', Path(temp) / 'gh.log'
            state.write_text(json.dumps({'runs': runs, **extra}))
            env = {**os.environ, 'PATH': temp + os.pathsep + os.environ['PATH'],
                   'FAKE_STATE': str(state), 'FAKE_GH_LOG': str(log)}
            result = subprocess.run([sys.executable, ROOT / 'tools/ci.py', *args, *flags],
                                    env=env, capture_output=True, text=True, cwd=cwd)
            self.gh_calls = log.read_text().splitlines() if log.exists() else []
        self.out = result.stdout
        return result.returncode, json.loads(result.stdout) if result.stdout.startswith(('{', '[')) else {}, result.stderr

    def test_timings_reports_an_incomplete_sample_without_claiming_success(self):
        for count, expected in [(1, 0), (20, 2)]:
            with self.subTest(count=count):
                code, result, _ = self.ci('timings', '--count', str(count), runs={}, flags=(),
                    history=[{'databaseId': 7, 'attempt': 1, 'status': 'success', 'event': 'pull_request'}],
                    jobs={'7': [['phpt / cargo 1', 'success'], ['required', 'success']]})
                self.assertEqual(code, expected)
                self.assertEqual(result['sample_count'], 1)
                self.assertEqual(result['median_seconds_to_required'], 31)

    def test_wait_defaults_to_the_merge_tier_on_main(self):
        code, result, stderr = self.ci('wait', runs={'c' * 40: ['running', 'success']})
        self.assertEqual((code, result['workflow'], result['state']), (0, 'merge.yml', 'passed'))
        self.assertTrue(any(' -f rev=main ' in call for call in self.gh_calls))
        self.assertIn('rust: success in 31s', stderr)

    def test_wait_follows_the_run_that_replaced_its_commit(self):
        history = [{'headSha': 'd' * 40}]
        code, result, stderr = self.ci('wait', runs={'c' * 40: ['cancelled'], 'd' * 40: ['success']}, history=history)
        self.assertEqual((code, result['commit'], result['state']), (0, 'd' * 40, 'passed'))
        self.assertIn('replaced by the run on ddddddd', stderr)
        code, result, _ = self.ci('wait', runs={'c' * 40: ['cancelled']}, history=history, compare='diverged')
        self.assertEqual((code, result['commit'], result['state']), (3, 'c' * 40, 'cancelled'))

    def test_merge_tier_failure_lists_failed_new_and_fixed_phases(self):
        history = [{'databaseId': 7, 'conclusion': 'failure', 'url': 'u7'}, {'databaseId': 6, 'conclusion': 'cancelled', 'url': 'u6'},
                   {'databaseId': 5, 'conclusion': 'failure', 'url': 'u5'}, {'databaseId': 4, 'conclusion': 'failure', 'url': 'u4'}]
        phases = {'7': [['build', False], ['timer-model', True], ['http-native', False], ['tls-native', True],
                        ['ports-added', False]],
                  '4': [['build', False], ['timer-model', False], ['http-native', True]]}
        code, result, _ = self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases)
        self.assertEqual((code, result['failed_phases']), (1, ['build', 'http-native', 'ports-added']))
        # Run 6 was cancelled and run 5 has no phases artifact, so run 4 is the comparison.
        # ports-added didn't exist in run 4, so its failure is new as well.
        self.assertEqual((result['previous_run'], result['new_failures'], result['fixed']),
                         ('u4', ['http-native', 'ports-added'], ['timer-model']))
        # Each new failure names the open issues that mention it, so Red main's p0 is filed once.
        self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases, flags=('--poll', '0'),
                search={'http-native': [40, 41]})
        self.assertIn('new failures: http-native (open: #40, #41), ports-added (no open issue); fixed: timer-model',
                      self.out)
        self.assertIn('search/issues?q=%22ports-added%22%20is:issue%20is:open%20-label:kind:goal%20repo:{owner}/{repo} '
                      '--jq [.items[].number]', ' '.join(self.gh_calls))
        self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases, flags=('--poll', '0'))
        self.assertIn('http-native (issue search failed), ports-added (issue search failed)', self.out)

    def test_shard_artifacts_are_merged(self):
        history = [{'databaseId': 7, 'conclusion': 'failure', 'url': 'u7'}, {'databaseId': 4, 'conclusion': 'failure', 'url': 'u4'}]
        phases = {'7': [[['build', True], ['timer-model', False]], [['build', False], ['http-native', True]]],
                  '4': [[['build', True], ['timer-model', True]], [['build', True], ['http-native', True]]]}
        code, result, _ = self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases)
        # build passed in one shard and failed in the other, so it failed.
        self.assertEqual(result['failed_phases'], ['build', 'timer-model'])
        self.assertEqual(result['new_failures'], ['build', 'timer-model'])

    def test_new_failures_bring_their_log_tails(self):
        history = [{'databaseId': 7, 'conclusion': 'failure', 'url': 'u7'}, {'databaseId': 4, 'conclusion': 'failure', 'url': 'u4'}]
        phases = {'7': [['old', False, ['still broken']], ['new', False, ['first line', 'why it broke']]],
                  '4': [['old', False], ['new', True]]}
        code, result, _ = self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases)
        self.assertEqual(result['new_failures'], ['new'])
        self.assertEqual(result['phase_logs'], {'new': ['first line', 'why it broke']})

    def test_a_job_failing_without_failed_phases_is_new_when_it_passed_before(self):
        history = [{'databaseId': 7, 'conclusion': 'failure', 'url': 'u7'}, {'databaseId': 4, 'conclusion': 'failure', 'url': 'u4'}]
        phases = {'7': [['old', False]], '4': [['old', False]]}
        jobs = {'7': [['full-gates (1)', 'failure'], ['phpt / gate', 'failure'], ['tooling', 'failure']],
                '4': [['full-gates (1)', 'failure'], ['phpt / gate', 'success'], ['tooling', 'failure']]}
        # The gate job is run 7's second job, id 101; gate.py annotates each regressed test.
        def gate(*tests):
            return {'101': [{'title': 'PHPT regression', 'message': f'{test} (cargo: failed)'} for test in tests]
                    + [{'title': 'PHPT flaky on upstream', 'message': 'tests/c/flaky.phpt'},
                       {'title': '', 'message': 'Process completed with exit code 1.'}]}
        annotations = gate('tests/a/one.phpt', 'tests/b/two.phpt')
        code, result, _ = self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases,
                                  jobs=jobs, annotations=annotations)
        # full-gates and tooling were already failing; the PHPT gate passed in run 4.
        self.assertEqual(result['new_failures'], ['phpt / gate job (tests/a/one.phpt, tests/b/two.phpt)'])
        # A gate failure's issues are those naming its regressed tests.
        code, result, _ = self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases,
                                  jobs=jobs, annotations=annotations, search={'a/one.phpt': [12], 'b/two.phpt': [12, 13]})
        self.assertEqual(result['issues'], {result['new_failures'][0]: [12, 13]})
        # Only the first five tests are searched, and the line says so: an issue may name a later one.
        self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases, flags=('--poll', '0'),
                jobs=jobs, annotations=gate(*[f'tests/t/{n}.phpt' for n in range(7)]), search={})
        self.assertIn('.phpt) (no open issue; searched 5 of 7 tests)', self.out)
        self.assertEqual(sum('search/issues' in call for call in self.gh_calls), 5)

    def test_full_gates_shards_speak_through_their_phases_and_unseen_jobs_are_new(self):
        history = [{'databaseId': 7, 'conclusion': 'failure', 'url': 'u7'}, {'databaseId': 4, 'conclusion': 'success', 'url': 'u4'}]
        phases = {'7': [['timer-model', False]], '4': [['timer-model', True]]}
        jobs = {'7': [['full-gates (1)', 'failure'], ['brand-new', 'failure']], '4': [['full-gates (1)', 'success']]}
        code, result, _ = self.ci('status', runs={'c' * 40: ['failure']}, history=history, phases=phases, jobs=jobs)
        # One breakage, one entry: the shard's failure is its phase; a job the previous run
        # didn't have is new, as a phase would be.
        self.assertEqual(result['new_failures'], ['timer-model', 'brand-new job'])

    def test_runs_without_phases_show_their_failed_jobs_annotations(self):
        annotations = {'100': [{'title': 'build failed', 'message': 'exit 101, target/reports/dev/x/build.log'},
                               None, {'title': None, 'message': 'Process completed with exit code 1.'}]}
        code, result, _ = self.ci('status', runs={'c' * 40: ['failure']}, jobs={'7': [['rust', 'failure']]},
                                  annotations=annotations, flags=('--poll', '0'))
        self.assertIn('--- rust annotations\nbuild failed: exit 101, target/reports/dev/x/build.log\n'
                      'Process completed with exit code 1.', self.out)
        self.assertNotIn('failed phases', self.out)

    def test_next_orders_claimable_issues_by_priority_then_age(self):
        def issue(number, created, *labels, blocked_by=0, **extra):
            return {'number': number, 'title': extra.pop('title', f't{number}'), 'createdAt': created,
                    'labels': {'nodes': [{'name': name} for name in ('status:ready', *labels)]},
                    'issueDependenciesSummary': {'blockedBy': blocked_by}, **extra}
        issues = [issue(1, '2026-10-01T00:00:00Z', 'p2'), issue(2, '2026-10-05T00:00:00Z', 'p1'),
                  issue(3, '2026-10-02T00:00:00Z', 'p1'), issue(4, '2026-10-09T00:00:00Z', 'p0'),
                  issue(5, '2026-09-01T00:00:00Z'), issue(6, '2026-09-01T00:00:00Z', 'p0', blocked_by=1),
                  issue(7, '2026-09-01T00:00:00Z', 'p0', 'needs:decision'),
                  # A tracking goal or Renovate's dashboard labelled ready by mistake is still no task,
                  # and a scheduled run's failure filed by another bot still is (#5962).
                  issue(8, '2026-09-01T00:00:00Z', 'p0', 'kind:goal'),
                  issue(9, '2026-09-01T00:00:00Z', 'p0', author={'login': 'renovate-appwrite'}),
                  issue(10, '2026-10-10T00:00:00Z', 'p2', 'kind:bug', author={'login': 'github-actions'})]
        code, result, _ = self.ci('next', runs={}, flags=('--json',), issues=issues)
        self.assertEqual((code, [row['number'] for row in result]), (0, [4, 3, 2, 1, 10, 5]))
        # One GraphQL query, which also carries the token's scopes: no REST call (#2508).
        self.assertEqual([call.split(' -F')[0] for call in self.gh_calls if call.startswith(('api', 'run'))], ['api -i graphql'])
        code, result, _ = self.ci('next', runs={}, flags=('--json',), issues=[])
        self.assertEqual((code, result), (2, []))
        # A classic token without workflow scope can't do the issues whose title says they need it.
        issues = [issue(1, '2026-10-01T00:00:00Z', 'p1', title='pr.yml: x (needs workflow scope)'),
                  issue(2, '2026-10-02T00:00:00Z', 'p1', title='fuzz: y (needs a token with workflow scope)'),
                  issue(3, '2026-10-03T00:00:00Z', 'p1')]
        for scopes, expected in [('gist, repo', [3]), ('repo, workflow', [1, 2, 3]), (None, [1, 2, 3])]:
            code, result, err = self.ci('next', runs={}, flags=('--json',), issues=issues,
                                        **({'scopes': scopes} if scopes else {}))
            self.assertEqual([row['number'] for row in result], expected, scopes)
            self.assertEqual('hiding 2 issues that need a workflow-scoped token: #1, #2' in err, expected == [3])

    def test_stuck_lists_auto_merge_prs_that_conflict_or_failed_a_required_check(self):
        def suite(status, workflow='PR', required=()):
            return {'status': status, 'workflowRun': {'workflow': {'name': workflow}} if workflow else None,
                    'checkRuns': {'nodes': [{'conclusion': conclusion} for conclusion in required]}}
        def pull(number, created, mergeable, suites, auto=True):
            return {'number': number, 'title': f't{number}', 'createdAt': created, 'isDraft': False,
                    'isInMergeQueue': False, 'mergeable': mergeable, 'autoMergeRequest': {'enabledAt': 'x'} if auto else None,
                    'timelineItems': {'nodes': []}, 'commits': {'nodes': [{'commit': {'checkSuites': {'nodes': suites}}}]}}
        queue = [pull(1, '2026-11-03T00:00:00Z', 'CONFLICTING', []),
                 pull(2, '2026-11-01T00:00:00Z', 'MERGEABLE', [suite('COMPLETED', required=['FAILURE'])]),
                 # 3 only fails an informative check, 4 has no auto-merge and 5 is still running.
                 pull(3, '2026-11-02T00:00:00Z', 'MERGEABLE', [suite('COMPLETED', required=['SUCCESS']),
                                                               suite('COMPLETED', 'Sanitizers')]),
                 pull(4, '2026-10-01T00:00:00Z', 'CONFLICTING', [], auto=False),
                 # 8 passed but was never put on auto-merge; 9 is the same held back as a draft.
                 pull(8, '2026-10-03T00:00:00Z', 'MERGEABLE', [suite('COMPLETED', required=['SUCCESS'])], auto=False),
                 dict(pull(9, '2026-10-04T00:00:00Z', 'MERGEABLE', [suite('COMPLETED', required=['SUCCESS'])], auto=False),
                      isDraft=True),
                 pull(5, '2026-10-02T00:00:00Z', 'MERGEABLE', [suite('IN_PROGRESS', required=[None])]),
                 # 6's PR-tier run finished without creating `required` (GitHub abandoned its jobs); 7's is still starting.
                 pull(6, '2026-11-04T00:00:00Z', 'MERGEABLE', [suite('COMPLETED'), suite('QUEUED', None)]),
                 pull(7, '2026-11-05T00:00:00Z', 'UNKNOWN', [suite('QUEUED')]),
                 pull(10, '2026-11-05', 'MERGEABLE', [None, suite('COMPLETED')]),
                 pull(11, '2026-11-06', 'MERGEABLE', [None, suite('COMPLETED', required=['SUCCESS'])], auto=False),
                 pull(12, '2026-11-07', 'MERGEABLE', [dict(suite('COMPLETED'), checkRuns={'nodes': [None, {'conclusion': 'FAILURE'}]})]),
                 dict(pull(13, '2026-11-08', 'UNKNOWN', [], auto=False), commits={'nodes': [{'commit': None}]})]
        code, result, _ = self.ci('stuck', runs={}, flags=('--json',), queue=queue)
        self.assertEqual((code, [(row['number'], row['blocking']) for row in result]),
                         (0, [(8, ['passed, not on auto-merge']), (2, ['required']), (1, ['conflicts']),
                              (6, ['no required check']), (12, ['required'])]))
        # The PRs in one GraphQL query, and main's merge-tier runs for a stalled one.
        self.assertEqual([call.split(' -F')[0].split(' --')[0] for call in self.gh_calls if call.startswith(('api', 'run'))],
                         ['api -i graphql'] + [
                             'api repos/{owner}/{repo}/actions/workflows/merge.yml/runs'
                             f'?branch=main&event=schedule&status={status}&per_page=5'
                             for status in ('pending', 'queued', 'in_progress')])
        code, result, _ = self.ci('stuck', runs={}, flags=('--json',), queue=[])
        self.assertEqual((code, result), (2, []))

    def test_stuck_lists_prs_the_merge_queue_dropped_with_their_group_run(self):
        def pull(number, created, events, queued=False, auto=None):
            return {'number': number, 'title': f't{number}', 'createdAt': created, 'isDraft': False, 'isInMergeQueue': queued,
                    'mergeable': 'MERGEABLE', 'autoMergeRequest': auto, 'timelineItems': {'nodes': events},
                    'commits': {'nodes': []}}
        removed = [{'__typename': 'RemovedFromMergeQueueEvent', 'reason': 'failed status checks'}]
        queue = [pull(8, '2026-10-15T00:00:00Z', removed), pull(9, '2026-10-16T00:00:00Z', [{'__typename': 'AddedToMergeQueueEvent'}], queued=True),
                 pull(10, '2026-10-17T00:00:00Z', []), pull(11, '2026-10-18T00:00:00Z', removed, auto={'enabledAt': 'x'}),
                 pull(12, '2026-10-19T00:00:00Z', [{'__typename': 'RemovedFromMergeQueueEvent', 'reason': None}])]
        history = [{'headBranch': 'gh-readonly-queue/main/pr-8-abc', 'url': 'u8', 'event': 'merge_group',
                    'databaseId': 20, 'conclusion': 'failure'},
                   {'headBranch': 'main', 'url': 'm', 'event': 'schedule'}]
        code, result, _ = self.ci('stuck', runs={}, flags=('--json',), queue=queue, history=history)
        # 9 is queued, 10 never was, and 11 was queued again: its auto-merge waits on a new PR-tier run.
        self.assertEqual((code, [(row['number'], row['blocking']) for row in result]),
                         (0, [(8, ['left the merge queue: failed status checks', 'u8']),
                              (12, ['left the merge queue: no reason given'])]))
        # A group run whose gate found a PHPT shard without results lost a runner (#5616): queue the PR again.
        lost = 'cargo shard 9 produced no results (its runner died or was cancelled)'
        jobs = {'20': [['phpt / cargo 9', 'cancelled'], ['phpt / gate', 'failure']]}
        annotations = {'101': [{'title': 'PHPT shard lost', 'message': lost},
                               {'title': 'PHPT regression', 'message': 'tests/a/x.phpt (cargo: failed)'}]}
        code, result, _ = self.ci('stuck', runs={}, flags=('--json',), queue=queue[:1], history=history,
                                  jobs=jobs, annotations=annotations)
        self.assertEqual(result[0]['blocking'], ['left the merge queue: failed status checks', 'u8',
                                                 f'PHPT shard lost: {lost}: queue it again'])
        # A merge-tier run on main held open by a job no runner took (#3553) comes first, with no PR stuck
        # too: 5 holds main's group, since 6 waits behind it, while 3 is a run GitHub abandoned long before.
        ago = lambda hours: (datetime.now(timezone.utc) - timedelta(hours=hours)).strftime('%Y-%m-%dT%H:%M:%SZ')
        history = [{'databaseId': 6, 'status': 'pending', 'createdAt': ago(1), 'url': 'u6', 'event': 'schedule'},
                   {'databaseId': 5, 'status': 'queued', 'createdAt': ago(5), 'url': 'u5', 'event': 'schedule'},
                   {'databaseId': 3, 'status': 'in_progress', 'createdAt': ago(24 * 7), 'url': 'u3', 'event': 'schedule'}]
        jobs = {'5': [['rust', 'success'], ['phpt / cargo 2', None]], '3': [['phpt-gate', None]]}
        code, result, _ = self.ci('stuck', runs={}, flags=('--json',), queue=[], history=history, jobs=jobs)
        self.assertEqual((code, result['pulls'], result['stalled_main']['run'], result['stalled_main']['waiting']),
                         (0, [], 5, ['phpt / cargo 2']))
        # With no run waiting behind it, an abandoned run blocks nothing; nor does an abandoned pair a week
        # old (GitHub fails a job queued a day, so a stall that old is no stall).
        for rows in (history[2:], [dict(history[0], createdAt=ago(24 * 7 - 1)), history[2]]):
            code, result, _ = self.ci('stuck', runs={}, flags=('--json',), queue=[], history=rows, jobs=jobs)
            self.assertEqual((code, result), (2, []))

    def test_phpt_baseline_answers_from_the_saved_cache_without_the_api(self):
        with tempfile.TemporaryDirectory() as repo, tempfile.TemporaryDirectory() as cache:
            def commit(path, text):
                (Path(repo) / path).parent.mkdir(parents=True, exist_ok=True)
                (Path(repo) / path).write_text(text)
                for args in (['add', '-A'], ['-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-qm', path]):
                    subprocess.run(['git', '-C', repo, *args], check=True, capture_output=True)
                return subprocess.run(['git', '-C', repo, 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()
            subprocess.run(['git', 'init', '-q', repo], check=True)
            sha = commit('tools/build_upstream.py', 'pin 1')
            commit('README.md', 'unrelated')
            (Path(cache) / 'meta.json').write_text(json.dumps({'run': '77', 'sha': sha}))
            (Path(cache) / 'upstream-1.json').write_text(json.dumps({'engines': [{'name': 'upstream', 'php': '8.3.6'}]}))
            code, _, _ = self.ci('phpt-baseline', '--saved', cache, '--php', '8.3.6', runs={}, flags=(), cwd=repo)
            self.assertEqual((code, self.out.split(), self.gh_calls), (0, ['77', sha], []))
            # Another PHP release, or a key path changed since, and upstream runs again.
            code, _, _ = self.ci('phpt-baseline', '--saved', cache, '--php', '8.3.7', runs={}, flags=(), cwd=repo)
            self.assertEqual((code, self.gh_calls), (2, []))
            commit('corpus/upstream/services.yml', 'another image')
            code, _, _ = self.ci('phpt-baseline', '--saved', cache, runs={}, flags=(), cwd=repo)
            self.assertEqual((code, self.gh_calls), (2, []))
            # A cache saved before meta.json existed falls back to the API.
            (Path(cache) / 'meta.json').unlink()
            self.ci('phpt-baseline', '--saved', cache, runs={}, flags=(), cwd=repo)
            self.assertTrue(self.gh_calls)

    def test_phpt_baseline_is_the_newest_run_whose_upstream_shards_passed_while_its_key_holds(self):
        with tempfile.TemporaryDirectory() as repo:
            def git(*args):
                return subprocess.run(['git', '-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@t', *args],
                                      check=True, capture_output=True, text=True).stdout.strip()

            def commit(path, text):
                (Path(repo) / path).parent.mkdir(parents=True, exist_ok=True)
                (Path(repo) / path).write_text(text)
                git('add', '-A')
                git('commit', '-qm', path)
                return git('rev-parse', 'HEAD')
            git('init', '-q')
            old = commit('tools/build_upstream.py', 'pin 1')
            base = commit('README.md', 'unrelated')
            # A fork's branch named main, a shard still running, a shard an outage dropped: none of
            # them stands. A failed cargo shard doesn't matter.
            artifacts = [{'id': 11, 'head_sha': base, 'head_repository_id': 2}, {'id': 10, 'head_sha': base},
                         {'id': 9, 'head_sha': base}, {'id': 8, 'head_sha': base}, {'id': 8, 'head_sha': base},
                         {'id': 7, 'head_sha': old}]
            # As many upstream shards as phpt.yml runs by default (#2775 made it nine, not six).
            sys.path.insert(0, str(ROOT))
            from tools.ci import PHPT_SHARDS
            shards = [[f'phpt / upstream {index}', 'success'] for index in range(1, PHPT_SHARDS + 1)]
            jobs = {'11': shards, '10': shards[:-1] + [[f'phpt / upstream {PHPT_SHARDS}', '']], '9': shards[1:],
                    '8': shards + [['phpt / cargo 1', 'failure'], ['phpt / gate', 'failure']], '7': shards}
            php = {'8': '8.3.6'}
            state = {'runs': {}, 'flags': (), 'cwd': repo, 'artifacts': artifacts, 'jobs': jobs, 'php': php,
                     'report': 'upstream-1.json'}
            code, _, _ = self.ci('phpt-baseline', **state)
            self.assertEqual((code, self.out), (0, f'8 {base}\n'))
            self.assertEqual(sum(call.startswith('run view 8 ') for call in self.gh_calls), 1)
            code, _, _ = self.ci('phpt-baseline', '--php', '8.3.6', **state)
            self.assertEqual((code, self.out), (0, f'8 {base}\n'))
            # Another PHP release, or a changed key path since the baseline: upstream runs again.
            code, _, _ = self.ci('phpt-baseline', '--php', '8.3.7', **state)
            self.assertEqual((code, self.out), (2, ''))
            for path, text in [('.github/actions/upstream/action.yml', 'builds upstream'), ('tools/build_upstream.py', 'pin 2')]:
                git('checkout', '-q', base)
                commit(path, text)
                code, _, _ = self.ci('phpt-baseline', **state)
                self.assertEqual((code, self.out), (2, ''), path)
            # A variant's own workflow is part of its key, and its one job makes its report.
            variant = {**state, 'jobs': {'8': [['cares / phpt', 'success']]}, 'report': 'results/upstream.json'}
            git('checkout', '-q', base)
            code, _, _ = self.ci('phpt-baseline', '--variant', 'cares', '--php', '8.3.6', **variant)
            self.assertEqual((code, self.out), (0, f'8 {base}\n'))
            self.assertIn('run download 8 -n phpt-cares', ' '.join(self.gh_calls))
            commit('.github/workflows/variant.yml', 'families')
            code, _, _ = self.ci('phpt-baseline', '--variant', 'cares', **variant)
            self.assertEqual((code, self.out), (2, ''))
            # ZTS's report comes from its own artifact, and the thread-safe PHP it runs on
            # (.devcontainer/php.sh) is part of its key.
            zts = {**state, 'jobs': {'8': [['zts / phpt', 'success']]}, 'report': 'results/upstream.json'}
            git('checkout', '-q', base)
            code, _, _ = self.ci('phpt-baseline', '--variant', 'zts', '--php', '8.3.6', **zts)
            self.assertEqual((code, self.out), (0, f'8 {base}\n'))
            self.assertIn('run download 8 -n phpt-zts', ' '.join(self.gh_calls))
            commit('.devcontainer/php.sh', 'another PHP')
            code, _, _ = self.ci('phpt-baseline', '--variant', 'zts', **zts)
            self.assertEqual((code, self.out), (2, ''))

    def test_transient_gh_failures_are_retried(self):
        with unittest.mock.patch.dict(os.environ, GITHUB_ACTIONS='true'):
            code, result, stderr = self.ci('wait', runs={'c' * 40: ['success']}, flaky={'api -i graphql': 3})
        self.assertEqual(stderr.count('::warning title=GitHub CLI retry::Retrying gh api graphql'), 3)
        self.assertEqual((code, result['state']), (0, 'passed'))
        self.assertEqual(stderr.count('HTTP 502: Bad Gateway; retrying'), 3)

    def test_an_exhausted_rate_limit_is_waited_out_within_the_deadline_and_named_beyond_it(self):
        code, result, stderr = self.ci('wait', runs={'c' * 40: ['success']}, limited={'api -i graphql': 1}, reset_in=0)
        self.assertEqual((code, result['state']), (0, 'passed'))
        self.assertIn('API rate limit exceeded; waiting until', stderr)
        # `next` has no deadline: it stops at once and says when the limit resets.
        code, _, stderr = self.ci('next', runs={}, flags=(), limited={'api': 1})
        self.assertEqual(code, 1)
        self.assertRegex(stderr, r'API rate limit exceeded .*; it resets at \d\d:\d\d:\d\d')
        self.assertIn('api rate_limit --jq .resources.graphql.reset', self.gh_calls)

    def test_a_search_call_waits_on_the_search_limit(self):
        sys.path.insert(0, str(ROOT))
        from tools import ci
        with tempfile.TemporaryDirectory() as temp:
            gh = Path(temp) / 'gh'
            gh.write_text(FAKE_GH)
            gh.chmod(0o755)
            state, log = Path(temp) / 'state.json', Path(temp) / 'gh.log'
            state.write_text(json.dumps({'runs': {}, 'limited': {'api search/issues': 1}, 'reset_in': 0, 'search': {}}))
            env = {'PATH': temp + os.pathsep + os.environ['PATH'], 'FAKE_STATE': str(state), 'FAKE_GH_LOG': str(log)}
            with unittest.mock.patch.dict(os.environ, env), unittest.mock.patch.object(ci, 'RETRY_DEADLINE', float('inf')):
                ci.gh('api', 'search/issues?q=%22x%22')
            self.assertIn('api rate_limit --jq .resources.search.reset', log.read_text().splitlines())

    def test_a_deleted_branch_resolves_through_its_pull_request(self):
        code, result, _ = self.ci('wait', '--workflow', 'pr.yml', '--commit', 'socket-timeout',
                                  runs={'e' * 40: ['success']}, deleted=['socket-timeout'])
        self.assertEqual((code, result['commit'], result['state']), (0, 'e' * 40, 'passed'))
        self.assertIn('api repos/{owner}/{repo}/pulls?state=all&head={owner}:socket-timeout -q .[0].head.sha // ""',
                      self.gh_calls)
        # The 422 is permanent, though the branch name contains 'timeout': resolved once, not retried.
        self.assertNotIn('retrying', _)

    def test_a_conflicting_pr_returns_at_once(self):
        pulls = {'9': [{'state': 'open', 'mergeable_state': 'dirty'}]}
        # The PR tier never starts for a conflicting head: no five-minute wait for it to appear.
        code, result, stderr = self.ci('wait', '--workflow', 'pr.yml', '--commit', 'a' * 40, runs={},
                                       pulls=pulls, commit_pulls=[9])
        self.assertEqual((code, result['state'], result['pr']), (4, 'conflicts', 9))
        self.assertIn('PR #9 conflicts with main', stderr)

    def test_status_without_a_run_is_none(self):
        code, result, _ = self.ci('status', '--commit', 'abc1234', runs={})
        self.assertEqual((code, result['state']), (2, 'none'))
        from tools import ci
        # GraphQL's partial result: a null node, a suite without a run, a run whose workflow is null.
        partial = [{'object': {'checkSuites': {'nodes': [None, {'workflowRun': None},
                                                         {'workflowRun': {'workflow': None}}]}}}]
        with unittest.mock.patch.object(ci, 'graphql', return_value=partial):
            self.assertEqual(ci.status('pr.yml', 'abc1234')['state'], 'none')

    def test_latest_schedule_selects_run_id_even_with_a_newer_dispatch_on_the_same_commit(self):
        history = [dict(databaseId=9, headSha='h' * 40, conclusion='success', event='workflow_dispatch',
                        attempt=1, createdAt='2026-11-16T04:00:00Z', url='u9'),
                   dict(databaseId=8, headSha='h' * 40, conclusion='failure', event='schedule',
                        attempt=2, createdAt='2026-11-16T03:00:00Z', url='u8')]
        code, result, _ = self.ci('status', '--workflow', 'bench.yml', '--latest', '--event', 'schedule',
                                  runs={'c' * 40: ['success']}, history=history)
        self.assertEqual((code, result['commit'], result['run'], result['state']), (1, 'h' * 40, 8, 'failed'))
        self.assertEqual((result['event'], result['attempt'], result['created_at'], result['url']),
                         ('schedule', 2, '2026-11-16T03:00:00Z', 'u8'))
        self.assertFalse(any('rev=main ' in call for call in self.gh_calls))
        # The default still asks for the current commit, not that older nightly.
        code, result, _ = self.ci('status', '--workflow', 'bench.yml', runs={}, history=history)
        self.assertEqual((code, result['commit'], result['state']), (2, 'c' * 40, 'none'))
        self.assertFalse(any(call.startswith('run list') for call in self.gh_calls))
        code, result, _ = self.ci('status', '--workflow', 'bench.yml', '--latest', runs={}, history=history)
        self.assertEqual((code, result['run'], result['event']), (0, 9, 'workflow_dispatch'))

    def test_latest_wait_stays_on_its_selected_run(self):
        history = [dict(databaseId=9, headSha='h' * 40, conclusion='success', event='workflow_dispatch',
                        attempt=1, createdAt='2026-11-16T04:00:00Z', url='u9'),
                   dict(databaseId=8, headSha='h' * 40, conclusion='success', event='schedule',
                        attempt=1, createdAt='2026-11-16T03:00:00Z', url='u8')]
        for state, expected in [('success', 0), ('cancelled', 3)]:
            with self.subTest(state=state):
                code, result, _ = self.ci('wait', '--workflow', 'bench.yml', '--latest', '--event', 'schedule',
                    runs={}, history=history, run_states={'8': ['running', state]})
                self.assertEqual((code, result['run']), (expected, 8))
                self.assertEqual(sum('/actions/workflows/bench.yml/runs?' in call for call in self.gh_calls), 1)

    def test_latest_without_a_matching_run_does_not_substitute_main_or_another_event(self):
        history = [dict(databaseId=9, headSha='h' * 40, conclusion='success', event='workflow_dispatch',
                        attempt=1, createdAt='2026-11-16T04:00:00Z', url='u9')]
        for command in ['status', 'wait']:
            with self.subTest(command=command):
                code, result, _ = self.ci(command, '--latest', '--event', 'schedule', runs={}, history=history)
                self.assertEqual((code, result['state'], result['commit'], result['event']), (2, 'none', None, 'schedule'))
                self.assertNotIn('last_completed', result)
                self.assertEqual(len(self.gh_calls), 1)
        code, _, _ = self.ci('status', '--latest', '--event', 'schedule', runs={}, history=history, flags=())
        self.assertEqual(code, 2)
        self.assertIn('merge.yml latest: none', self.out)

    def test_latest_and_commit_are_exclusive_and_event_requires_latest(self):
        for flags in [('--latest', '--commit', 'main'), ('--event', 'schedule')]:
            with self.subTest(flags=flags):
                code, _, error = self.ci('status', *flags, runs={})
                self.assertEqual(code, 2)
                self.assertIn('error:', error)
                self.assertEqual(self.gh_calls, [])

    def test_unfinished_head_shows_completed_failures_without_changing_its_state(self):
        history = [{'databaseId': 6, 'conclusion': 'cancelled', 'url': 'u6', 'headSha': 'f' * 40},
                   {'databaseId': 5, 'conclusion': 'failure', 'status': 'completed', 'url': 'u5', 'headSha': 'e' * 40},
                   {'databaseId': 4, 'conclusion': 'cancelled', 'url': 'u4', 'headSha': 'd' * 40},
                   {'databaseId': 3, 'conclusion': 'success', 'url': 'u3', 'headSha': 'b' * 40}]
        phases = {'5': [['socket', False, ['actual failure']]], '3': [['socket', True]]}
        jobs = {'5': [['full-gates', 'failure']], '3': [['full-gates', 'success']]}
        for conclusion, state, expected_code in [('running', 'running', 2), (None, 'none', 2),
                                                  ('cancelled', 'cancelled', 3)]:
            with self.subTest(conclusion=conclusion):
                code, result, _ = self.ci('status', runs={'c' * 40: [] if conclusion is None else [conclusion]},
                                          history=history, phases=phases, jobs=jobs)
                self.assertEqual((code, result['state'], result['commit']), (expected_code, state, 'c' * 40))
                completed = result['last_completed']
                self.assertEqual((completed['commit'], completed['url'], completed['state']), ('e' * 40, 'u5', 'failed'))
                self.assertEqual((completed['previous_run'], completed['new_failures']), ('u3', ['socket']))
                self.assertEqual(completed['phase_logs'], {'socket': ['actual failure']})

    def test_pr_status_does_not_query_main_history(self):
        code, result, _ = self.ci('status', '--workflow', 'pr.yml', runs={'c' * 40: ['running']})
        self.assertEqual(code, 2)
        self.assertNotIn('last_completed', result)
        self.assertFalse(any('--branch main' in call for call in self.gh_calls))

    def test_failed_job_annotations_are_visible_while_siblings_run(self):
        annotations = {'100': [{'title': 'PHPT regression', 'message': 'tests/a.phpt (cargo: failed)'}]}
        code, result, _ = self.ci('status', '--workflow', 'pr.yml', runs={'c' * 40: ['running']},
                                  jobs={'7': [['hybrid', 'failure'], ['cares', '']]}, annotations=annotations)
        self.assertEqual((code, result['state']), (2, 'running'))
        self.assertEqual(result['annotations'], {'hybrid': ['PHPT regression: tests/a.phpt (cargo: failed)']})
        # They come with the run's jobs, in its one GraphQL query: no call per job.
        self.assertEqual([call.split(' -F')[0] for call in self.gh_calls if call.startswith(('api', 'run'))],
                         ['api -i graphql', 'api -i graphql'])


class TimingTests(unittest.TestCase):
    def test_sample_excludes_skips_and_stops_at_requested_count(self):
        sys.path.insert(0, str(ROOT))
        from tools import ci

        def job(name, start, end, conclusion='success'):
            return {'name': name, 'conclusion': conclusion,
                    'startedAt': f'2026-11-15T12:{start}:00Z',
                    'completedAt': f'2026-11-15T12:{end}:00Z'}

        runs = [dict(id=n, run_attempt=2, head_sha=f'sha{n}', head_branch='topic', html_url=f'u{n}',
                     event='pull_request', created_at='2026-11-15T12:00:00Z',
                     run_started_at='2026-11-15T12:01:00Z', updated_at='2026-11-15T12:10:00Z',
                     status='completed', conclusion='success') for n in (5, 4, 3, 2, 1)]
        skipped = [job('phpt / cargo 1', '00', '00', 'skipped'), job('required', '01', '02')]
        missing_gate = [job('phpt / cargo 1', '00', '01')]
        first = [job('changes', '01', '02'), job('phpt / cargo 1', '03', '04'),
                 job('required', '04', '05'), job('informative', '02', '10')]
        second = [job('phpt / cargo 2', '02', '04'), job('required', '04', '08')]
        with unittest.mock.patch.object(ci, 'gh', side_effect=[json.dumps({'workflow_runs': runs}), *[
                json.dumps({'jobs': jobs}) for jobs in (skipped, missing_gate, first, second)]]) as gh:
            result = ci.timings(2, 5)
        self.assertEqual(result['sample_count'], 2)
        self.assertEqual(result['median_seconds_to_required'], 300)
        self.assertEqual([run['databaseId'] for run in result['runs']], [3, 2])
        self.assertEqual(result['runs'][0]['jobs'], first)
        self.assertEqual(gh.call_count, 5)
        self.assertEqual(parse_qs(urlsplit(gh.call_args_list[0].args[1]).query)['event'], ['pull_request'])
        self.assertEqual(gh.call_args_list[1].args[3:5], ('--attempt', '2'))

    def test_empty_history_has_no_median(self):
        sys.path.insert(0, str(ROOT))
        from tools import ci
        with unittest.mock.patch.object(ci, 'gh', return_value='{"workflow_runs": []}'):
            result = ci.timings(20, 100)
        self.assertEqual(result['sample_count'], 0)
        self.assertIsNone(result['median_seconds_to_required'])

    def test_since_filters_by_creation_time(self):
        sys.path.insert(0, str(ROOT))
        from tools import ci
        with unittest.mock.patch.object(ci, 'gh', return_value='{"workflow_runs": []}') as gh:
            result = ci.timings(20, 100, '2026-11-15T17:13:42Z')
        self.assertEqual(result['since'], '2026-11-15T17:13:42Z')
        args = gh.call_args_list[0].args
        self.assertEqual(parse_qs(urlsplit(args[1]).query)['created'], ['>=2026-11-15T17:13:42Z'])
        with unittest.mock.patch.object(ci, 'gh', return_value='{"workflow_runs": []}') as gh:
            ci.timings(20, 100)
        self.assertNotIn('created', parse_qs(urlsplit(gh.call_args_list[0].args[1]).query))


if __name__ == '__main__':
    unittest.main()
