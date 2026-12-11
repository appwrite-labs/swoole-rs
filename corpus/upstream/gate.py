#!/usr/bin/env python3
"""Merge sharded run.py reports and gate cargo on upstream.

Every PHPT that passes on upstream must pass on every other engine; anything else
exits 1. Tests failing on upstream too are reported, not hidden. Only the official
runner's PASSED counts as passed. Prints a Markdown summary; --output writes every
row as JSON, marking `rerun: passed` on an engine's row when the engine passed a re-run
of a test the re-runs don't gate.

A flagged test may be re-run (--recheck: up to 3 re-runs per engine, 9 for cargo until
it passes one, or one cargo re-run when cargo's first failure timed out). If upstream fails a re-run, the test
is flaky on upstream if cargo passes one of its re-runs (up to 9 then), or if
upstream then passes fewer than a third of 9 re-runs (a test both engines almost always
fail, #998, #1948: 2 passes in 9 against cargo's 0 is no evidence of a regression);
otherwise it is a regression. If upstream passes every re-run, any failed cargo re-run is a regression
and passing them all is a pass on re-run. Cargo re-runs until it has both passed and
failed, so one failed re-run of a test racy on both engines doesn't decide it. When cargo both passed and failed its
re-runs, upstream gets more re-runs (up to 48 in all) before that verdict: a test racy
on both engines then shows an upstream failure too. Only regressions fail the gate, and
a flagged test without cargo re-runs stays one.

A re-run whose test passed but whose runner then aborted with the heap-corruption
signature both engines hit at the same rate (#200, #406) is inconclusive: it is left out
of the verdict and re-run once more. A test whose re-runs on an engine are all
inconclusive fails the gate, labelled inconclusive.

A shard report is named <engine>-<index>.json (phpt.yml). When none of the tests in upstream's
shard N has a result on an engine, that engine's shard N died or was cancelled before writing its
report: the gate fails with one line naming it, not with each of its tests as a regression (#5616).

On a debug PHP (debug.yml) a failure may carry Zend's leak report or a failed assertion;
the summary lists those per engine, upstream's own too, and gates them as any failure.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from tools.annotations import annotate

# First match wins; the reason is the official runner's SKIPIF text.
CATEGORIES = [
    ('service', r'mysql|redis|pgsql|postgres|mongo|database|ftp|ssh|httpbin|docker|kafka|odbc|oracle'),
    ('network', r'online|offline|internet|network|dns|ipv6|proxy'),
    ('zts', r'\bn?zts\b|\bnts\b|thread'),
    ('stdext', r'stdext'),
    ('platform', r'darwin|macos|linux|windows|freebsd|arm|x86|io_uring|root'),
    ('extension', r'extension|not exist|not loaded|not support'),
]
ANSI = re.compile(r'\x1b\[[0-9;]*m')
# PHP's run-tests timeout marker, and run.py's own group deadline.
TIMED_OUT = re.compile(r'process timed out|exceeded its isolated group deadline')
# The official runner's own abort after a passing test (#200).
ABORTED = re.compile(r'corrupted double-linked list[\s\S]*Aborted')
# A debug PHP's report at request end, and a failed ZEND_ASSERT, in the test's output.
REPORTS = [('leak', re.compile(r'memory leaks? detected')), ('assertion', re.compile(r'Assertion .* failed'))]
RERUNS = 3
# Upstream re-runs for a test cargo failed every re-run of after upstream failed
# one (#998, #1948), and for a test cargo both passed and failed on re-run (#1285: an
# upstream race failing 5-10% of runs shows in 24 runs far more often than in 9; at 10%,
# 24 clean passes still happen 8% of the time, 48 under 1%: array_method/method.phpt).
EXTENDED_RERUNS = 9
MIXED_RERUNS = 48
# More flagged tests than this is a broad breakage, not flakiness: they aren't re-run.
RECHECK_LIMIT = 20
STATUSES = ['passed', 'failed', 'skipped', 'excluded']
# phpt.yml's shard report name, <engine>-<index>.json.
SHARD_REPORT = re.compile(r'(.+)-(\d+)')
# The annotation title for a shard that produced no results; ci.py stuck reads it as a runner death.
LOST_SHARD = 'PHPT shard lost'
# Pinned tests of upstream fixes to code that is Rust now, by the open issue porting them
# (#1905 moved the pin to v6.2.5 ahead of the ports). The gate lists them instead of
# failing on them, and lists those cargo already passes so their entries go.
PENDING_PORTS = {
    6193: [
        'swoole_http2_client_coro/discarded_data_window.phpt',
        'swoole_http2_client_coro/discarded_headers_hpack.phpt',
        'swoole_http2_client_coro/gzip_members.phpt',
        'swoole_http2_client_coro/hpack_receive_capacity.phpt',
        'swoole_http2_client_coro/invalid_status_closes_connection.phpt',
        'swoole_http2_client_coro/recv_timeout_control_frames.phpt',
    ],
    6194: [
        'swoole_http2_client_coro/goaway_draining.phpt',
        'swoole_http2_client_coro/reset_while_sending.phpt',
        'swoole_http2_client_coro/socket_close.phpt',
        'swoole_http2_client_coro/upload_flow_control.phpt',
    ],
    6195: [
        'swoole_http2_server/header_array_many_values.phpt',
        'swoole_http2_server/header_block_order.phpt',
        'swoole_http2_server/header_turn_error.phpt',
        'swoole_http2_server/hpack_table_size_capped.phpt',
        'swoole_http2_server/peer_settings_initial_values.phpt',
    ],
    6196: [
        'swoole_http2_server/sync_write_backpressure.phpt',
        'swoole_http2_server/sync_write_flow_control.phpt',
    ],
    6197: [
        'swoole_http_client_coro/sse_backpressure.phpt',
        'swoole_http_client_coro/sse_close_delimited.phpt',
        'swoole_http_client_coro/sse_socket_handoff.phpt',
        'swoole_http_client_coro/websocket/reconnect_clears_fragments.phpt',
        'swoole_http_client_coro/websocket/upgrade_frame_prefix.phpt',
    ],
    6198: [
        'swoole_feature/cross_close/http.phpt',
        'swoole_http_client_coro/bug_2661.phpt',
        'swoole_http_client_coro/defer_pending_request.phpt',
        'swoole_http_client_coro/write_func_close_socket.phpt',
        'swoole_http_client_coro/write_func_closes_socket.phpt',
    ],
    6199: [
        'swoole_http_client_coro/content_encoding_layers.phpt',
        'swoole_http_client_coro/download_retries.phpt',
        'swoole_http_client_coro/multipart_field_snapshot.phpt',
    ],
    6200: [
        'swoole_http_server/response_create_rebind.phpt',
        'swoole_http_server_coro/websocket_auto_close.phpt',
        'swoole_websocket_server/push_before_handshake.phpt',
    ],
    6201: [
        'swoole_pdo_pgsql/copy_cancel.phpt',
        'swoole_pdo_pgsql/copy_send_async.phpt',
    ],
    6202: [
        'swoole_server/admin_get_all_unix_sockets_task_ipc_modes.phpt',
        'swoole_server/command_base_shutdown.phpt',
        'swoole_server/command_cancel_shutdown.phpt',
        'swoole_server/command_pipe_lifetime.phpt',
        'swoole_server/command_task_stats.phpt',
        'swoole_server/command_worker_exit.phpt',
        'swoole_server/task/finish_unpack_failure.phpt',
    ],
    6203: [
        'swoole_redis_server/pipeline.phpt',
    ],
    6204: [
        'swoole_ssh2/ssh2_sftp_append_create_modes.phpt',
        'swoole_ssh2/ssh2_sftp_read_then_write.phpt',
        'swoole_ssh2/ssh2_sftp_rename_destination.phpt',
        'swoole_ssh2/ssh2_sftp_seek.phpt',
    ],
    6205: [
        'swoole_ssh2/ssh2_shell_wrapper_terminal.phpt',
        'swoole_ssh2/ssh2_wrapper_terminal_options.phpt',
    ],
    6206: [
        'swoole_client_async/buffer_full_late_bind.phpt',
        'swoole_client_async/proxy_initial_send_failure.phpt',
    ],
    6207: [
        'swoole_client_sync/keep_tls_unread_data.phpt',
        'swoole_client_sync/ssl_verify_peer_name.phpt',
    ],
    6208: [
        'swoole_coroutine/serialize_context_isolation.phpt',
        'swoole_coroutine_system/aio_reconfigure_after_reactor_exit.phpt',
    ],
    6209: [
        'swoole_socket_coro/import_buffered_stream.phpt',
        'swoole_socket_coro/protocol/recv_eof_packet_timeout.phpt',
        'swoole_socket_coro/ssl_protocol_reapply.phpt',
    ],
    6210: [
        'swoole_runtime/stream_sendto_backpressure.phpt',
        'swoole_iouring/sendfile_backpressure.phpt',
    ],
    6211: [
        'swoole_server/buffer_full_repeated.phpt',
        'swoole_server/pause_buffered_frames_with_write.phpt',
        'swoole_server/sendwait_output_order.phpt',
    ],
    6212: [
        'swoole_server/base_shutdown_close_callback.phpt',
        'swoole_server/dispatch_func_close.phpt',
        'swoole_server/event/shutdown_deadline.phpt',
        'swoole_server/isolation_settings.phpt',
        'swoole_server/protocol_error_close_reset.phpt',
    ],
}
PENDING = {f'tests/{test}': issue for issue, tests in PENDING_PORTS.items() for test in tests}


def skip_reason(detail):
    match = re.search(r'reason:\s*(.*)', ANSI.sub('', detail or ''))
    return match.group(1).strip() if match else ''


def category(reason):
    lowered = reason.lower()
    return next((name for name, pattern in CATEGORIES if re.search(pattern, lowered)), 'other')


def without_libraries(reports):
    """The reports whose sandbox had run.py's stub autoloader, not the composer libraries."""
    return [str(report) for report in reports
            if json.loads(Path(report).read_text()).get('upstream', {}).get('libraries') is False]


LIBRARIES = ("Composer libraries missing: run.py's stub autoloader stood in for them, so any "
             'guzzle, symfony or httpbin case in these reports ran without its libraries')


def rows(reports):
    for report in reports:
        data = json.loads(Path(report).read_text())
        if data.get('execution_status', 'complete') != 'complete':
            raise ValueError(f'{report}: run {data["execution_status"]}')
        shard = SHARD_REPORT.fullmatch(Path(report).stem)
        for row in data['results']:
            entry = {'test': row['test'], 'family': row['module'], 'engine': row.get('engine', 'upstream'),
                     'status': row['status'], 'upstream_status': row.get('upstream_status')}
            if shard:
                entry['shard'] = int(shard[2])
            if 'leftovers' in row:
                entry['leftovers'] = row['leftovers']
            if row.get('racy'):
                entry['racy'] = row['racy']
            if row['status'] in ('excluded', 'unsupported'):
                entry['reason'] = row.get('detail', '')
            elif row['status'] == 'skipped':
                entry['reason'] = skip_reason(row.get('detail'))
                entry['category'] = category(entry['reason'])
            elif row['status'] == 'failed':
                entry['timed_out'] = bool(TIMED_OUT.search(row.get('detail') or ''))
                # WARNED failed its first attempt: that failure counts, whatever the runner did next.
                entry['inconclusive'] = (row.get('upstream_status') == 'PASSED'
                                         and bool(ABORTED.search(row.get('detail') or '')))
                entry['report'] = next((name for name, pattern in REPORTS if pattern.search(row.get('detail') or '')), None)
            yield entry


def resource_regressions(results):
    """Compare measurements for the same PHPT when it ended the same way on both engines.

    A run that fails leaves whatever it had open when it stopped, so a failure on one engine
    against a pass on the other compares a stopped run with a finished one. The pass/fail
    gate and its re-runs judge that difference.
    """
    upstream = {row['test']: row for row in results
                if row['engine'] == 'upstream' and row['status'] in ('passed', 'failed') and 'leftovers' in row}
    regressions = []
    for row in results:
        baseline = upstream.get(row['test'])
        if row['engine'] != 'cargo' or baseline is None or row['status'] != baseline['status']:
            continue
        for metric, count in row.get('leftovers', {}).items():
            allowed = baseline['leftovers'][metric]
            if allowed is not None and (count is None or count > allowed):
                regressions.append(f"{row['test']} ({metric}: cargo {count}, upstream {allowed})")
    return sorted(regressions)


def lost_shards(results):
    """(engine, index) for each upstream shard none of whose tests has a result on that engine."""
    others = {row['engine'] for row in results} - {'upstream'}
    tested = {(row['test'], row['engine']) for row in results}
    shards = defaultdict(set)
    for row in results:
        if row['engine'] == 'upstream' and 'shard' in row:
            shards[row['shard']].add(row['test'])
    return sorted((engine, index) for index, tests in shards.items() for engine in others
                  if not any((test, engine) in tested for test in tests))


def lost_messages(results):
    return [f'{engine} shard {index} produced no results (its runner died or was cancelled)'
            for engine, index in lost_shards(results)]


def compare(results):
    """(regressions, failing on both): a missing result counts as not passed, unless its whole
    shard is missing on that engine (lost_shards)."""
    status = defaultdict(dict)
    # A racy original run with --run-racy is reported (racy_listing), not gated.
    racy = {row['test'] for row in results if row.get('racy')}
    for row in results:
        if row['test'] not in racy:
            status[row['test']][row['engine']] = row['status']
    others = sorted({row['engine'] for row in results} - {'upstream'})
    lost = lost_shards(results)
    shard = {row['test']: row.get('shard') for row in results if row['engine'] == 'upstream'}
    regressions = sorted(f'{test} ({engine}: {engines.get(engine, "missing")})' for test, engines in status.items()
                         if engines.get('upstream') == 'passed' and test not in PENDING
                         for engine in others if engines.get(engine) != 'passed' and (engine, shard[test]) not in lost)
    both = sorted(test for test, engines in status.items() if others and engines.get('upstream') == 'failed'
                  and all(engines.get(engine) == 'failed' for engine in others))
    return regressions, both


def flagged(results):
    """Tests that pass on upstream and not on some other engine."""
    return sorted({entry.split(' (')[0] for entry in compare(results)[0]})


def reruns(rechecked):
    runs = defaultdict(lambda: defaultdict(list))
    for row in rechecked:
        runs[row['test']][row['engine']].append('inconclusive' if row.get('inconclusive') else row['status'])
    return runs


def conclusive(statuses):
    return [status for status in statuses if status != 'inconclusive']


def recheck(tests, rechecked):
    """(regressions, flaky on upstream, passed on re-run, inconclusive) for flagged tests,
    from their re-runs. Regressions and inconclusive tests fail the gate."""
    runs = reruns(rechecked)
    regressions, flaky, recovered, inconclusive = [], [], [], []
    for test in tests:
        if any(statuses and not conclusive(statuses) for statuses in runs[test].values()):
            inconclusive.append(test)
            continue
        upstream = conclusive(runs[test].get('upstream', []))
        others = [status for engine, statuses in runs[test].items() if engine != 'upstream' for status in conclusive(statuses)]
        if any(status != 'passed' for status in upstream):
            # Upstream is noisy; a cargo pass shows cargo isn't simply broken, and so does
            # upstream failing most of its extended re-runs: the first run's pass was the outlier.
            outlier = others and len(upstream) >= EXTENDED_RERUNS and 3 * upstream.count('passed') < len(upstream)
            (flaky if 'passed' in others or outlier else regressions).append(test)
        elif not upstream or not others or any(status != 'passed' for status in others):
            regressions.append(test)
        else:
            recovered.append(test)
    return regressions, flaky, recovered, inconclusive


def pending(tests, rechecked, engine='upstream', results=()):
    """Flagged tests still worth re-running on `engine`. Upstream stops at its first failed
    re-run; `upstream-extended` continues upstream, to 48 re-runs for a test cargo
    both passed and failed, or to 9 for one it failed every re-run of after upstream
    failed one. Another engine stops once its verdict is settled (a pass after an upstream
    failure, otherwise both a pass and a failure, which earns those upstream re-runs) or its
    budget is spent: one re-run if its first failure timed out (unless an upstream re-run timed
    out too), nine once upstream failed a
    re-run or while it has passed none (a test racy on both engines may fail several cargo
    re-runs in a row on a busy runner before one passes, #2815), else three. A failure alone
    doesn't settle it: a test racy on both engines (#862) fails a cargo re-run as often as
    the first run. Inconclusive re-runs don't use the budget, but each engine stops
    after twice its budget in all."""
    runs = reruns(rechecked)

    def within(statuses, budget):
        return len(conclusive(statuses)) < budget and len(statuses) < 2 * budget
    if engine == 'upstream':
        return [test for test in tests if all(status in ('passed', 'inconclusive') for status in runs[test]['upstream'])
                and within(runs[test]['upstream'], RERUNS)]
    if engine == 'upstream-extended':
        def budget(test):
            others = [conclusive(statuses) for engine, statuses in runs[test].items() if engine != 'upstream']
            upstream = conclusive(runs[test].get('upstream', []))
            if 'failed' not in upstream:
                return MIXED_RERUNS if any('passed' in other and 'failed' in other for other in others) else 0
            return EXTENDED_RERUNS if any(other and 'passed' not in other for other in others) else 0
        return [test for test in tests if within(runs[test]['upstream'], budget(test))]
    timed_out = {row['test'] for row in results if row['engine'] == engine and row.get('timed_out')}
    # A hang upstream shares (#2815's sendfile_client_reset) is no reason to cut cargo's re-runs short.
    timed_out -= {row['test'] for row in rechecked if row['engine'] == 'upstream' and row.get('timed_out')}
    left = []
    for test in tests:
        statuses = runs[test].get(engine, [])
        upstream_failed = any(status not in ('passed', 'inconclusive') for status in runs[test].get('upstream', []))
        settled = 'passed' in statuses and (upstream_failed or 'failed' in statuses)
        failing = 'failed' in statuses and 'passed' not in statuses
        budget = 1 if test in timed_out else EXTENDED_RERUNS if upstream_failed or failing else RERUNS
        if not settled and within(statuses, budget):
            left.append(test)
    return left


def flaky_listing(tests, rechecked):
    runs = reruns(rechecked)
    lines = [f'<details><summary>{len(tests)} flaky on upstream (failed an upstream re-run; cargo passed one, or upstream passed under a third of 9; not gated)</summary>', '']
    for test in tests:
        lines.append(f'- `{test}`: ' + '; '.join(f'{engine} {", ".join(statuses)}' for engine, statuses in sorted(runs[test].items())))
    return lines + ['', '</details>', '']


def clearance_evidence(results, rechecked):
    """One count per cleared PHPT, plus observed upstream failures for cross-run triage."""
    _, shared, cargo_only, _ = recheck(flagged(results), rechecked)
    upstream_failed = {row['test'] for row in [*results, *rechecked] if row['engine'] == 'upstream'
                       and row['status'] == 'failed' and not row.get('inconclusive')}
    return {'cargo_only': cargo_only, 'also_upstream': shared, 'upstream_failed': sorted(upstream_failed)}


def mark_reruns(results, rechecked):
    """Mark `rerun: passed` on each non-upstream row whose engine passed a re-run of an ungated test."""
    confirmed, _, _, inconclusive = recheck(flagged(results), rechecked)
    runs = reruns(rechecked)
    for row in results:
        if row['engine'] != 'upstream' and row['test'] not in confirmed + inconclusive and 'passed' in runs[row['test']].get(row['engine'], []):
            row['rerun'] = 'passed'


def racy_listing(results):
    """The racy originals run with --run-racy, each engine's status: reported, not gated."""
    runs = defaultdict(dict)
    for row in results:
        if row.get('racy'):
            runs[row['test']][row['engine']] = row['status']
    return listing('racy originals run (reported, not gated)',
                   [f'{test}: ' + ', '.join(f'{engine} {status}' for engine, status in sorted(engines.items()))
                    for test, engines in sorted(runs.items())])


def listing(title, tests):
    return [f'<details><summary>{len(tests)} {title}</summary>', '', *[f'- `{test}`' for test in tests], '', '</details>', '']


def markdown(results, rechecked=None, stubbed=()):
    engines = sorted({row['engine'] for row in results}, key=lambda engine: (engine != 'upstream', engine))
    families = defaultdict(Counter)
    for row in results:
        families[row['family']][row['engine'], row['status']] += 1
    lines = [f'**{LIBRARIES}** ({len(stubbed)} report(s)).', ''] if stubbed else []
    for message in lost_messages(results):
        lines += [f'**{message}.**', '']
    for engine in engines:
        statuses = Counter(row['status'] for row in results if row['engine'] == engine)
        skips = Counter(row['category'] for row in results if row['engine'] == engine and row['status'] == 'skipped')
        # run.py's RACY lists: recorded unsupported and never run, so nothing gates them (#5358).
        never = sum(1 for row in results if row['engine'] == engine and row['status'] == 'unsupported'
                    and row.get('reason', '').startswith('racy original'))
        lines += [f'**{sum(statuses.values())} PHPTs** on {engine}: ' + ', '.join(f'{statuses[s]} {s}' for s in STATUSES),
                  '', 'Skips by reason: ' + ', '.join(f'{n} {c}' for c, n in skips.most_common())
                  + f'; {never} never run (racy originals)', '']
    exclusions = sorted({row['test'] + ': ' + row.get('reason', '') for row in results if row['status'] == 'excluded'})
    if exclusions:
        lines += listing('named originals excluded (not passed)', exclusions)
    regressions, both = compare(results)
    cargo = {row['test']: row['status'] for row in results if row['engine'] != 'upstream' and row['test'] in PENDING}
    lines += listing('pending a port (not gated)', [f'{test} (#{PENDING[test]}): {cargo[test]}' for test in sorted(cargo)
                                                    if cargo[test] != 'passed'])
    lines += listing('pending a port but passing here: drop them from PENDING_PORTS',
                     [test for test in sorted(cargo) if cargo[test] == 'passed'])
    if len(engines) > 1 and rechecked is not None:
        confirmed, flaky, recovered, inconclusive = recheck(flagged(results), rechecked)
        lines += listing('regressions: pass on upstream, fail on a re-run here', confirmed)
        lines += listing('inconclusive: every re-run on an engine ended in the runner abort (#200); gated', inconclusive)
        lines += flaky_listing(flaky, rechecked)
        lines += listing('passed on re-run on both engines (not gated)', recovered)
        lines += listing('failing on upstream too', both)
    elif len(engines) > 1:
        lines += listing('passing on upstream but not here (regressions)', regressions)
        lines += listing('failing on upstream too', both)
    lines += racy_listing(results)
    lines += listing('PHPT resource regressions', resource_regressions(results))
    reported = [f'{row["test"]} ({row["engine"]}: {row["report"]})' for row in results if row.get('report')]
    if reported:
        lines += listing('leak or assertion reports (gated like any failure)', reported)
    lines += ['| Family | ' + ' | '.join(f'{e} {s}' for e in engines for s in STATUSES) + ' |',
              '| --- |' + ' --- |' * (len(engines) * len(STATUSES))]
    lines += [f'| {family} | ' + ' | '.join(str(c[e, s]) for e in engines for s in STATUSES) + ' |'
              for family, c in sorted(families.items())]
    return '\n'.join(lines) + '\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reports', nargs='+', type=Path)
    parser.add_argument('--output', type=Path)
    parser.add_argument('--clearances', type=Path, help='Write the per-run PHPT clearance evidence')
    parser.add_argument('--recheck', type=Path, nargs='+', help='Reports of re-runs of the flagged tests')
    parser.add_argument('--print-regressions', action='store_true', help='Print flagged test paths and exit')
    parser.add_argument('--should-recheck', action='store_true',
                        help=f'Print true when 1 to {RECHECK_LIMIT} tests are flagged (worth re-running), else false, and exit')
    parser.add_argument('--print-pending', metavar='ENGINE',
                        help='Print flagged tests still worth re-running on ENGINE (with --recheck), and exit')
    args = parser.parse_args()
    results = sorted(rows(args.reports), key=lambda row: (row['test'], row['engine']))
    if args.print_regressions:
        print('\n'.join(flagged(results)))
        return 0
    if args.should_recheck:
        print(str(0 < len(flagged(results)) <= RECHECK_LIMIT).lower())
        return 0
    rechecked = list(rows(args.recheck)) if args.recheck else None
    if args.print_pending:
        print('\n'.join(pending(flagged(results), rechecked or [], args.print_pending, results)))
        return 0
    if args.clearances:
        args.clearances.write_text(json.dumps(clearance_evidence(results, rechecked or [])) + '\n')
    if args.output:
        if rechecked is not None:
            mark_reruns(results, rechecked)
        args.output.write_text(json.dumps(results, indent=1) + '\n')
    stubbed = without_libraries(args.reports)
    print(markdown(results, rechecked, stubbed))
    if stubbed:
        annotate('warning', 'PHPT libraries', f'{LIBRARIES}: {", ".join(stubbed)}')
    lost = lost_messages(results)
    for message in lost:
        annotate('error', LOST_SHARD, message)
    resources = resource_regressions(results)
    for regression in resources:
        annotate('error', 'PHPT regression', regression)
    if rechecked is not None:
        confirmed, flaky, recovered, inconclusive = recheck(flagged(results), rechecked)
        annotate_regressions(results, confirmed + inconclusive)
        for test in flaky:
            annotate('notice', 'PHPT flaky on upstream', test)
        for test in recovered:
            annotate('notice', 'PHPT passed on re-run', test)
        return int(bool(confirmed or inconclusive or resources or lost))
    regressions = compare(results)[0]
    for regression in regressions:
        annotate('error', 'PHPT regression', regression)
    return int(bool(regressions or resources or lost))


def annotate_regressions(results, tests):
    """`::error title=PHPT regression::<test> (<engine>: <status>)` per gated test, as compare() names them."""
    failed = defaultdict(list)
    for row in results:
        if row['engine'] != 'upstream' and row['status'] != 'passed':
            failed[row['test']].append(f"{row['engine']}: {row['status']}")
    for test in tests:
        annotate('error', 'PHPT regression', f"{test} ({', '.join(failed[test]) or 'failed'})")


if __name__ == '__main__':
    sys.exit(main())
