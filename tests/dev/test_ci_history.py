"""Run history keeps failed attempts visible when a rerun is active or passes."""
import contextlib
import io
import json
import subprocess
import unittest
from urllib.parse import parse_qs, urlsplit
from unittest.mock import patch

from tools import ci


def run(number, attempt=1):
    return dict(databaseId=number, attempt=attempt, headSha=f'sha{number}', headBranch='topic',
                event='pull_request', url=f'u{number}', createdAt=f'2026-11-16T03:{number:02}:00Z',
                startedAt=f'2026-11-16T03:{number:02}:10Z', updatedAt='2026-11-16T04:00:00Z',
                status='completed', conclusion='success')


def api_run(row):
    return dict(id=row['databaseId'], run_attempt=row['attempt'], head_sha=row['headSha'],
                head_branch=row['headBranch'], html_url=row['url'], event=row['event'],
                created_at=row['createdAt'], run_started_at=row['startedAt'], updated_at=row['updatedAt'],
                status=row['status'], conclusion=row['conclusion'])


class History(unittest.TestCase):
    def test_cross_branch_runs_keep_failed_attempts_even_during_a_rerun(self):
        for status, conclusion in [('in_progress', None), ('completed', 'success')]:
            latest = run(9, 2)
            latest.update(status=status, conclusion=conclusion)
            queue = run(8)
            queue.update(headBranch='gh-readonly-queue/main/pr-8-base', event='merge_group', conclusion='cancelled')
            prior = dict(id=9, head_sha='sha9', head_branch='topic', html_url='u9', event='pull_request',
                         run_attempt=1, created_at=latest['createdAt'], run_started_at=latest['startedAt'],
                         updated_at='2026-11-16T03:30:00Z', status='completed', conclusion='failure')
            def gh(*args):
                self.assertEqual(args[0], 'api', 'Cloud gh rejects run list --json attempt')
                if '/attempts/' in args[1]:
                    self.assertEqual(args[1], 'repos/{owner}/{repo}/actions/runs/9/attempts/1')
                    return json.dumps(prior)
                url = urlsplit(args[1])
                self.assertEqual(parse_qs(url.query), {'created': ['>=2026-11-16T03:00:00Z'],
                                                      'per_page': ['1'], 'page': ['1']})
                row = latest if url.path.endswith('/pr.yml/runs') else queue
                return json.dumps({'workflow_runs': [api_run(row)]})
            with self.subTest(status=status), patch.object(ci, 'gh', side_effect=gh) as calls:
                result = ci.history(['pr.yml', 'merge.yml', 'pr.yml'], 1, '2026-11-16T03:00:00Z')
                self.assertEqual(result['limit_reached'], ['pr.yml', 'merge.yml'])
                self.assertEqual([(r['databaseId'], r['attempt'], r['conclusion']) for r in result['runs']],
                                 [(8, 1, 'cancelled'), (9, 1, 'failure'), (9, 2, conclusion)])
                self.assertEqual(result['runs'][1]['updatedAt'], prior['updated_at'])
                self.assertEqual(result['runs'][2]['status'], status)
                self.assertEqual(result['runs'][0]['headBranch'], queue['headBranch'])
                self.assertEqual(calls.call_count, 3)

    def test_cli_empty_history_and_invalid_limits(self):
        with patch.object(ci, 'gh', return_value='{"workflow_runs": []}') as calls, contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(ci.main(['history', '--workflow', 'merge.yml']), 2)
            result = json.loads(out.getvalue())
            self.assertEqual(result, {'limit_per_workflow': 30, 'since': None, 'limit_reached': [], 'runs': []})
            self.assertNotIn('created', parse_qs(urlsplit(calls.call_args.args[1]).query))
        for limit in ['0', '-1', '1001']:
            with self.subTest(limit=limit), patch.object(ci, 'gh') as calls, contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as error:
                    ci.main(['history', '--workflow', 'pr.yml', '--limit', limit])
                self.assertEqual(error.exception.code, 2)
                calls.assert_not_called()

    def test_pagination_keeps_a_fixed_page_size_and_the_requested_window(self):
        calls = []
        def gh(*args):
            self.assertEqual(args[0], 'api')
            params = parse_qs(urlsplit(args[1]).query)
            calls.append(params)
            page = int(params['page'][0])
            rows = range(120, 20, -1) if page == 1 else range(20, 0, -1)
            return json.dumps({'workflow_runs': [api_run(run(n)) for n in rows]})
        with patch.object(ci, 'gh', side_effect=gh):
            rows = ci.workflow_runs('pr.yml', 105)
        self.assertEqual([row['databaseId'] for row in rows], list(range(120, 15, -1)))
        self.assertEqual(calls, [{'per_page': ['100'], 'page': ['1']},
                                 {'per_page': ['100'], 'page': ['2']}])

    def test_unavailable_attempt_is_an_error_not_silently_dropped(self):
        failure = subprocess.CalledProcessError(1, ['gh', 'api', 'attempt'], stderr='HTTP 404')
        with patch.object(ci, 'gh', side_effect=[json.dumps({'workflow_runs': [api_run(run(9, 2))]}), failure]), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            with self.assertRaises(SystemExit) as error:
                ci.main(['history', '--workflow', 'pr.yml'])
            self.assertIn('HTTP 404', str(error.exception))
            self.assertEqual(out.getvalue(), '')


class StatusPages(unittest.TestCase):
    def test_requested_and_newest_runs_can_be_on_later_check_suite_pages(self):
        def page(number, conclusion, more):
            suite = dict(status='COMPLETED', conclusion=conclusion,
                         workflowRun=dict(databaseId=number, url=f'u{number}',
                                          workflow={'resourcePath': '/o/r/actions/workflows/php-versions.yml'}),
                         checkRuns={'nodes': []})
            return ({'object': {'checkSuites': {'nodes': [suite],
                     'pageInfo': {'hasNextPage': more, 'endCursor': f'cursor{number}'}}}}, None)
        for selected in (None, 2):
            with self.subTest(selected=selected), patch.object(ci, 'graphql', side_effect=[
                    page(1, 'SUCCESS', True), page(2, 'FAILURE', False)]) as query:
                result = ci.status('php-versions.yml', 'sha', selected)
                self.assertEqual((result['run'], result['state']), (2, 'failed'))
                self.assertEqual(query.call_args_list[1].kwargs, {'rev': 'sha', 'after': 'cursor1'})
        with patch.object(ci, 'graphql', return_value=page(1, 'SUCCESS', True)) as query:
            self.assertEqual(ci.status('php-versions.yml', 'sha', 1)['run'], 1)
            self.assertEqual(query.call_count, 1, 'a selected run needs no later page')


if __name__ == '__main__':
    unittest.main()
