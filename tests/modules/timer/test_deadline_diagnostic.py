"""Timer overflow warning and unchanged live timers, including the next ID."""
import json

from tools.harness import run_isolated


def test_deadline_warning(engine, tmp_path):
    log = tmp_path / 'timer.log'
    code = r'''
    Swoole\Coroutine::set(['log_file' => $argv[1]]);
    Co\run(static function () {
        Co::sleep(0.002);
        $id = Swoole\Timer::after(1000, static function () {});
        $before = Swoole\Timer::info($id);
        $count = Swoole\Timer::stats()['num'];
        $warnings = [];
        set_error_handler(static function ($severity, $message) use (&$warnings) { $warnings[] = $message; });
        $failed = Swoole\Timer::after(PHP_INT_MAX, static function () {});
        restore_error_handler();
        $same = Swoole\Timer::info($id) === $before && Swoole\Timer::stats()['num'] === $count;
        $next = Swoole\Timer::after(1000, static function () {});
        Swoole\Timer::clearAll();
        echo json_encode([$failed, $warnings === ['Swoole\\Timer::after(): add timer failed'], $same, $next === $id + 1]), "\n";
    });
    '''
    result = run_isolated(engine.command('-r', code, '--', log), timeout=10)
    assert result.returncode == 0 and not result.stderr, result
    assert json.loads(result.stdout) == [False, True, True, True]
    lines = log.read_text().splitlines()
    assert len(lines) == 1, lines
    assert lines[0].split('WARNING\t', 1)[1] == (
        'Timer::add() (ERRNO 505): msec value[9223372036854775807] overflows the timer deadline')
