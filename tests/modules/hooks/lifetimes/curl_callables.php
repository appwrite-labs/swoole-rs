<?php
// A cURL handle's callable options: setting one puts the new callable in its slot
// before the old one goes, so a destructor that sets the same option again, on the
// easy handle or the multi handle's push function, replaces a live slot.
use Swoole\Coroutine;

final class Guard
{
    public function __construct(private string $tag, private ?Closure $again)
    {
    }

    public function __destruct()
    {
        echo "  destruct {$this->tag}\n";
        if ($again = $this->again) {
            $this->again = null;
            $again();
        }
    }
}

function tagged(string $tag, ?Closure $again = null): Closure
{
    $guard = new Guard($tag, $again);
    return function ($handle, string $data = '') use ($guard, $tag) {
        if ($data === 'ok') {
            echo "  $tag wrote $data\n";
        }
        return strlen($data);
    };
}

Coroutine\run(function () {
    echo get_class(curl_init()), "\n";
    echo "multi push function\n";
    $multi = curl_multi_init();
    $push = fn (?Closure $callable) => curl_multi_setopt($multi, CURLMOPT_PUSHFUNCTION, $callable);
    $push(tagged('a', fn () => $push(tagged('b'))));
    $push(tagged('c'));
    $push(tagged('d', fn () => $push(tagged('e', fn () => $push(tagged('f'))))));
    $push(tagged('g'));
    $push(tagged('h'));
    unset($multi, $push);
    gc_collect_cycles();

    echo "easy options\n";
    $listener = new Coroutine\Socket(AF_INET, SOCK_STREAM, 0);
    $listener->bind('127.0.0.1', 0);
    $listener->listen();
    Coroutine::create(function () use ($listener) {
        while ($conn = $listener->accept(2)) {
            $conn->recv(1024, 2);
            $conn->sendAll("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            $conn->close();
        }
    });
    $handle = curl_init('http://127.0.0.1:' . $listener->getsockname()['port'] . '/');
    $options = ['write' => CURLOPT_WRITEFUNCTION, 'header' => CURLOPT_HEADERFUNCTION, 'read' => CURLOPT_READFUNCTION,
        'progress' => CURLOPT_PROGRESSFUNCTION, 'xferinfo' => CURLOPT_XFERINFOFUNCTION];
    foreach ($options as $name => $option) {
        $set = fn (string $tag, ?Closure $again = null) => curl_setopt($handle, $option, tagged("$name $tag", $again));
        $set('a', fn () => $set('b', fn () => $set('c')));
        $set('d');
        $set('e');
    }
    // One option's destructor sets another's.
    curl_setopt($handle, CURLOPT_HEADERFUNCTION, tagged('header f', fn () => curl_setopt($handle, CURLOPT_WRITEFUNCTION, tagged('write g'))));
    curl_setopt($handle, CURLOPT_HEADERFUNCTION, tagged('header h'));
    curl_exec($handle);
    $copy = curl_copy_handle($handle);
    curl_setopt($handle, CURLOPT_WRITEFUNCTION, tagged('write i', fn () => curl_setopt($copy, CURLOPT_WRITEFUNCTION, tagged('write j'))));
    curl_setopt($handle, CURLOPT_WRITEFUNCTION, tagged('write k'));
    curl_exec($copy);
    curl_exec($handle);
    // A freed handle drops its read function before its header function up to PHP 8.3 and
    // after it from 8.4, so the read function goes first here.
    curl_setopt($handle, CURLOPT_READFUNCTION, null);
    curl_setopt($copy, CURLOPT_READFUNCTION, null);
    echo "free\n";
    unset($handle, $copy, $set);
    gc_collect_cycles();
    $listener->close();
    echo "done\n";
});
