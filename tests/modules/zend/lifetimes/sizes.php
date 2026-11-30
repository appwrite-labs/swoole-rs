<?php
// A size or count PHP passes never drives an unbounded or overflowing allocation:
// each call works on a bounded size, or fails with an exception, a warning or a
// fatal error, in a child process that exits by itself. A size past PHP's memory
// limit is PHP's own fatal error, whose text and exit status are PHP's: "exits".
use Swoole\Coroutine;
use Swoole\Process;

const SIZES = ['PHP_INT_MAX' => PHP_INT_MAX, 'PHP_INT_MIN' => PHP_INT_MIN, '-1' => -1, '0' => 0, '1<<40' => 1 << 40];

// A server that starts with the setting, reports it and shuts down.
function server(string $key, int $value): string
{
    $server = new Swoole\Server('127.0.0.1', 0, SWOOLE_BASE);
    $server->set(['log_file' => '/dev/null', 'worker_num' => 1, $key => $value]);
    $server->on('receive', fn () => null);
    $server->on('workerStart', function (Swoole\Server $server) use ($key) {
        echo 'started with ', $server->setting[$key], ' ';
        $server->shutdown();
    });
    return json_encode($server->start());
}

function in_coroutine(Closure $body): mixed
{
    $result = null;
    Coroutine\run(function () use ($body, &$result) {
        $result = $body();
    });
    return $result;
}

function pair(): array
{
    return swoole_coroutine_socketpair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
}

// A child that writes five bytes to its pipe, for the parent to read.
function writer(int $type): Process
{
    $process = new Process(fn (Process $process) => $process->write('hello'), false, $type, false);
    $process->start();
    Process::wait();
    return $process;
}

$cases = [
    // The row count is the table's once it is created; 2^32 - 1 rows are left
    // unmapped, since whether the system maps them is the system's.
    'Table' => function (int $n) {
        $table = new Swoole\Table($n);
        $table->column('number', Swoole\Table::TYPE_INT);
        return ($n & 0xffffffff) === 0xffffffff ? 'made' : json_encode($table->create()) . ' ' . $table->size;
    },
    'Table string column' => function (int $n) {
        $table = new Swoole\Table(8);
        return json_encode($table->column('text', Swoole\Table::TYPE_STRING, $n)) . ' ' . json_encode($table->create());
    },
    'Table int column' => function (int $n) {
        $table = new Swoole\Table(8);
        return json_encode($table->column('number', Swoole\Table::TYPE_INT, $n)) . ' ' . json_encode($table->create());
    },
    'Table conflict proportion' => function (int $n) {
        $table = new Swoole\Table(8, (float) $n);
        $table->column('number', Swoole\Table::TYPE_INT);
        return json_encode($table->create()) . ' ' . $table->size;
    },
    'Atomic' => fn (int $n) => (new Swoole\Atomic($n))->get(),
    'Atomic\Long' => fn (int $n) => (new Swoole\Atomic\Long($n))->get(),
    'Channel' => fn (int $n) => in_coroutine(function () use ($n) {
        $channel = new Coroutine\Channel($n);
        return $channel->capacity . ' ' . json_encode($channel->push(1, 0.001)) . ' ' . $channel->length();
    }),
    'Process\Pool' => fn (int $n) => get_class(new Process\Pool($n)),
    'Process\Pool queue key' => fn (int $n) => get_class(new Process\Pool(1, SWOOLE_IPC_MSGQUEUE, $n)),
    'Process::read datagram' => fn (int $n) => json_encode(writer(SOCK_DGRAM)->read($n)),
    'Process::read stream' => fn (int $n) => json_encode(writer(SOCK_STREAM)->read($n)),
    'Server max_conn' => fn (int $n) => server('max_conn', $n),
    'Server buffer_output_size' => fn (int $n) => server('buffer_output_size', $n),
    'Server input_buffer_size' => fn (int $n) => server('input_buffer_size', $n),
    'Server package_max_length' => fn (int $n) => server('package_max_length', $n),
    'Server socket_buffer_size' => fn (int $n) => server('socket_buffer_size', $n),
    'Coroutine stack_size' => fn (int $n) => json_encode(Coroutine::set(['stack_size' => $n])) . ' ' . in_coroutine(fn () => 'ran'),
    'Coroutine c_stack_size' => fn (int $n) => json_encode(Coroutine::set(['c_stack_size' => $n])) . ' ' . in_coroutine(fn () => 'ran'),
    'Coroutine max_coroutine' => fn (int $n) => json_encode(Coroutine::set(['max_coroutine' => $n])) . ' ' . in_coroutine(fn () => 'ran'),
    'Coroutine socket_buffer_size' => fn (int $n) => json_encode(Coroutine::set(['socket_buffer_size' => $n])) . ' ' . in_coroutine(fn () => 'ran'),
    'Coroutine\Socket::recv' => fn (int $n) => in_coroutine(function () use ($n) {
        $pair = pair();
        $pair[0]->send('data');
        return json_encode($pair[1]->recv($n, 0.1));
    }),
    'Coroutine\Socket::recvAll' => fn (int $n) => in_coroutine(function () use ($n) {
        $pair = pair();
        $pair[0]->send('data');
        return json_encode($pair[1]->recvAll($n, 0.1));
    }),
    'Coroutine\Socket package_max_length' => fn (int $n) => in_coroutine(function () use ($n) {
        $pair = pair();
        $pair[1]->setProtocol(['open_length_check' => true, 'package_length_type' => 'N', 'package_body_offset' => 4, 'package_max_length' => $n]);
        $pair[0]->send(pack('N', 4) . 'data');
        return json_encode(substr((string) $pair[1]->recvPacket(0.1), 4));
    }),
    'Coroutine\Socket SO_RCVBUF' => fn (int $n) => in_coroutine(function () use ($n) {
        $pair = pair();
        $pair[1]->setOption(SOL_SOCKET, SO_RCVBUF, $n);
        $pair[0]->send('data');
        return json_encode($pair[1]->recv(8, 0.1));
    }),
    'Coroutine\System::readFile' => fn (int $n) => in_coroutine(fn () => strlen(Coroutine\System::readFile(__FILE__, $n)) === filesize(__FILE__)),
    'swoole_substr_unserialize' => fn (int $n) => json_encode(swoole_substr_unserialize(serialize([1, 2]), $n, $n)),
    'swoole_substr_json_decode' => fn (int $n) => json_encode(swoole_substr_json_decode('[1,2]', $n, $n)),
];

foreach ($cases as $name => $case) {
    foreach (SIZES as $label => $size) {
        echo "$name($label): ";
        $child = new Process(function () use ($case, $size) {
            ini_set('log_errors', '0');
            ini_set('display_errors', '0');
            swoole_async_set(['log_level' => SWOOLE_LOG_NONE]);
            // PHP reports its memory limit on the standard error stream, in its own words.
            fclose(STDERR);
            $discard = fopen('/dev/null', 'w');
            // A warning's or a fatal error's own text, without the script's path.
            set_error_handler(function (int $severity, string $message) {
                echo 'warning(', $message, ') ';
                return true;
            });
            register_shutdown_function(function () {
                $error = error_get_last();
                if ($error !== null && !str_starts_with($error['message'], 'Allowed memory size')) {
                    echo 'fatal(', strtok($error['message'], "\n"), ')';
                }
            });
            try {
                $result = $case($size);
                echo is_string($result) ? $result : json_encode($result);
            } catch (Throwable $error) {
                echo get_class($error), '(', $error->getMessage(), ')';
            }
        });
        $child->start();
        $status = Process::wait();
        echo $status['signal'] ? " signal {$status['signal']}" : ($status['code'] ? ' exits' : ''), "\n";
    }
}

// Worker counts whose records pass what the pool's allocator takes.
foreach ([1 << 10, 1 << 25, (1 << 32) - 1] as $count) {
    swoole_async_set(['log_level' => SWOOLE_LOG_NONE]);
    try {
        echo "Process\\Pool($count): ", get_class(new Process\Pool($count)), "\n";
    } catch (Throwable $error) {
        echo get_class($error), '(', $error->getMessage(), ")\n";
    }
}
