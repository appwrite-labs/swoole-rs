"""Resource abuse sent to a whole server on the wire (#5707), judged against fixed bounds.

Each case is one abusive peer on a fresh server at default limits (abuse.php). It passes when
the server ends up in an expected state, its peak resident memory grows by at most RSS_BOUND
over its idle size, and the connection is answered or closed within the case's time bound.
No engine is the control: a bound comes from the limit that protects the case, and #5702's
rule that well-formed traffic never reaches one.
"""
import functools
import os
from pathlib import Path
import socket
import struct
import sys
import time
import zlib

import pytest

from corpus.run import WebSocket
from tests.modules.http2.test_client import PREFACE, frame
from tools.harness import request, server

pytestmark = pytest.mark.skipif(not sys.platform.startswith('linux'), reason='reads /proc')

MIB = 1 << 20
PACKAGE_MAX = 2 * MIB  # package_max_length's default: the body and decoded WebSocket message limit
HEADER_MAX = 64 * 1024  # SW_HTTP_HEADER_MAX_SIZE
RSS_BOUND = 32 * MIB  # a few times the largest buffer one of these limits allows
BOMB = 256 * MIB  # inflates to 128 times PACKAGE_MAX; deflates to about 256 KiB
PONG = b'\x8a\x00'
PING_ACK = frame(6, 1, 0, b'abuseend')
GET = b'\x82\x84\x86\x41\x09localhost'  # :method GET, :path /, :scheme http (RFC 7541 Appendix A), :authority


def kib(pid, field):
    for line in Path(f'/proc/{pid}/status').read_text().splitlines():
        if line.startswith(field + ':'):
            return int(line.split()[1]) * 1024
    raise AssertionError(f'{field} missing for {pid}')


def ending(conn, limit, done=lambda received: False):
    """Read until the server closes, DONE holds or LIMIT seconds pass: what it sent, and whether it closed."""
    received, deadline = b'', time.monotonic() + limit
    while not done(received) and (left := deadline - time.monotonic()) > 0:
        conn.settimeout(left)
        try:
            chunk = conn.recv(65536)
        except TimeoutError:
            break
        except ConnectionResetError:
            return received, True
        if not chunk:
            return received, True
        received += chunk
    return received, False


@functools.cache
def bomb(wbits):
    """BOMB zero bytes compressed: gzip for wbits 31, a permessage-deflate payload for -15."""
    compressor, zeros = zlib.compressobj(9, zlib.DEFLATED, wbits), bytes(MIB)
    data = b''.join(compressor.compress(zeros) for _ in range(BOMB // MIB))
    return data + compressor.flush() if wbits > 0 else (data + compressor.flush(zlib.Z_SYNC_FLUSH))[:-4]


@pytest.fixture(scope='module', autouse=True)
def bombs():
    """Compressed before any case's clock starts."""
    bomb(31), bomb(-15)


def http_header_count(port):
    """As many distinct headers as fit under the header limit, twenty times on one connection."""
    names = [b'h%x: v' % i for i in range(HEADER_MAX // 10)]
    head = b'\r\n'.join([b'GET / HTTP/1.1', b'Host: localhost', *names, b'', b''])
    assert len(head) < HEADER_MAX
    with socket.create_connection(('127.0.0.1', port), timeout=5) as conn:
        for _ in range(20):
            conn.sendall(head)
            received = b''
            while not received.endswith(b'\r\n\r\n%d 0' % (len(names) + 1)):
                if not (chunk := conn.recv(65536)):
                    return 'closed'
                received += chunk
    return received.split(b'\r\n', 1)[0].decode()


def http_slowloris(port):
    """A header line one byte every 250 ms for 8 s, never finishing the request."""
    with socket.create_connection(('127.0.0.1', port), timeout=5) as conn:
        conn.sendall(b'GET / HTTP/1.1\r\nHost: localhost\r\n')
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            try:
                conn.sendall(b'x')
            except OSError:
                return 'closed'
            if ending(conn, .25)[1]:
                return 'closed'
    return 'open'


def http_gzip_body(port):
    """A gzip request body that would inflate to 128 times package_max_length: the body stays as sent."""
    body = bomb(31)
    head = b'POST / HTTP/1.1\r\nHost: localhost\r\nContent-Encoding: gzip\r\nConnection: close\r\nContent-Length: %d\r\n\r\n'
    with socket.create_connection(('127.0.0.1', port), timeout=5) as conn:
        conn.sendall(head % len(body) + body)
        received, closed = ending(conn, 5)
    return received.split(b'\r\n', 1)[0].decode() if received.endswith(b' %d' % len(body)) else 'closed' if closed else 'open'


def ws_frame(payload, opcode=1, final=True, rsv1=False):
    """A client frame masked with zeros, so the payload goes on the wire unchanged."""
    size = len(payload)
    length = bytes([0x80 | size]) if size < 126 else b'\xfe' + size.to_bytes(2) if size < 65536 else b'\xff' + size.to_bytes(8)
    return bytes([(0x80 if final else 0) | (0x40 if rsv1 else 0) | opcode]) + length + bytes(4) + payload


def ws_outcome(port, data, deflate=False):
    """DATA, then a ping: a lone pong shows the server dropped DATA and kept the connection."""
    client = WebSocket(port, deflate=deflate)
    try:
        try:
            client.socket.sendall(data + ws_frame(b'', 9))
        except OSError:
            pass  # the server may close before reading everything
        received, closed = ending(client.socket, 10, lambda received: received.endswith(PONG))
    finally:
        client.close()
    if received.startswith(b'\x88'):
        return 'close %d' % int.from_bytes(received[2:4])
    if received.endswith(PONG):
        return 'dropped' if received == PONG else 'delivered'
    return 'closed' if closed else 'open'


def ws_deflate_bomb(port):
    return ws_outcome(port, ws_frame(bomb(-15), rsv1=True), deflate=True)


def ws_tiny_fragments(port):
    """One-byte fragments until the message is a byte over package_max_length."""
    return ws_outcome(port, ws_frame(b'a', final=False) + ws_frame(b'a', 0, False) * (PACKAGE_MAX - 1) + ws_frame(b'a', 0))


def h2_outcome(port, frames, settings=b'', until=PING_ACK):
    """FRAMES after the preface, then a PING: 'ack' once the server answers it, or how it ended the connection."""
    with socket.create_connection(('127.0.0.1', port), timeout=5) as conn:
        try:
            conn.sendall(PREFACE + frame(4, 0, 0, settings) + frames + frame(6, 0, 0, PING_ACK[9:]))
        except OSError:
            pass
        received, closed = ending(conn, 10, lambda received: until in received)
    at = 0
    while at + 9 <= len(received) and (end := at + 9 + int.from_bytes(received[at:at + 3])) <= len(received):
        if received[at + 3] == 7 and end - at >= 17:  # a whole GOAWAY: last stream id, then the error code
            return 'goaway %d' % int.from_bytes(received[at + 13:at + 17]) + ('' if closed else ', open')
        at = end
    return 'ack' if PING_ACK in received else 'closed' if closed else 'open'


def h2_hpack_references(port):
    """A 4000-byte dynamic-table entry referenced 200,000 times (800 MB decoded) in one header block."""
    block = GET + b'\x40\x01a\x7f\xa1\x1e' + b'x' * 4000 + b'\xbe' * 200_000
    chunks = [block[at:at + 16384] for at in range(0, len(block), 16384)]
    return h2_outcome(port, frame(1, 1, 1, chunks[0]) + b''.join(
        frame(9, 4 if chunk is chunks[-1] else 0, 1, chunk) for chunk in chunks[1:]))


def h2_stream_flood(port):
    """50,000 streams opened and never ended."""
    return h2_outcome(port, b''.join(frame(1, 4, stream, GET) for stream in range(1, 100_000, 2)))


def h2_rapid_reset(port):
    """50,000 streams each opened and at once cancelled."""
    return h2_outcome(port, b''.join(frame(1, 4, stream, GET) + frame(3, 0, stream, struct.pack('!I', 8))
                                     for stream in range(1, 100_000, 2)))


def h2_no_window_update(port):
    """SETTINGS_INITIAL_WINDOW_SIZE 0 and never a WINDOW_UPDATE: the response waits until send_timeout."""
    return h2_outcome(port, frame(1, 5, 1, GET), struct.pack('!HI', 4, 0), until=b'\0' * 64)


ENDED = {'close 1009', 'closed', 'dropped'}
CASES = {
    # name: (attack, outcomes that pass, seconds the connection may take)
    'http-slowloris': (http_slowloris, {'closed'}, 8),
    'http-header-count': (http_header_count, {'HTTP/1.1 200 OK'}, 2),
    'http-gzip-body': (http_gzip_body, {'HTTP/1.1 200 OK'}, 2),
    'ws-deflate-bomb': (ws_deflate_bomb, ENDED, 2),
    'ws-tiny-fragments': (ws_tiny_fragments, ENDED, 5),
    'h2-hpack-references': (h2_hpack_references, {'ack'}, 2),
    'h2-stream-flood': (h2_stream_flood, {'ack', 'goaway 11', 'closed'}, 5),
    'h2-rapid-reset': (h2_rapid_reset, {'ack', 'goaway 11', 'closed'}, 5),
    'h2-no-window-update': (h2_no_window_update, {'goaway 0'}, 3),
}
BLOCKED = {
    'http-slowloris': '#5702: nothing ends a request head that never completes; no ticket yet',
}
# Under tools/asan.py, ASan's quarantine (256 MiB by default) keeps freed blocks resident:
# peak growth was +42.5 MiB (http-header-count) and +184.9 MiB (h2-rapid-reset), and +1.2 and
# +0.1 MiB without it. An 8 MiB quarantine (+3.0 and +8.4 MiB) still catches recent
# use-after-free, so RSS_BOUND holds unchanged there.
SANITIZED = 'ASAN_OPTIONS' in os.environ
SERVER_ENV = {'ASAN_OPTIONS': os.environ['ASAN_OPTIONS'] + ':quarantine_size_mb=8'} if SANITIZED else None
UNSANITIZED = {
    # 0.16 s uninstrumented; ASan's realloc copies on every growth, so the 8-byte steps of
    # 2M one-byte fragments grow quadratically past 128K of them (1.4 s at 256K, 6.8 s at 512K).
    'ws-tiny-fragments': "ASan's realloc copies the growing fragment buffer: minutes, not 0.16 s",
}


@pytest.mark.parametrize('name', [pytest.param(name, marks=pytest.mark.xfail(strict=True, reason=BLOCKED[name]))
                                  if name in BLOCKED else name for name in CASES])
def test_abuse(engine, name):
    if SANITIZED and name in UNSANITIZED:
        pytest.skip(UNSANITIZED[name])
    attack, passing, seconds = CASES[name]
    with server(engine, Path(__file__).with_name('abuse.php'), SERVER_ENV) as (port, proc):
        assert request(port)[0] == 200
        pid = engine.pid(proc)
        Path(f'/proc/{pid}/clear_refs').write_text('5')  # restart VmHWM from the current RSS
        idle = kib(pid, 'VmRSS')
        start = time.monotonic()
        outcome = attack(port)
        elapsed = time.monotonic() - start
        growth = kib(pid, 'VmHWM') - idle
        print(f'{name} {engine.name}: {outcome}; {elapsed:.2f} s; peak RSS +{growth / MIB:.1f} MiB')
        assert request(port)[0] == 200, 'the server stops serving after the attack'
    assert outcome in passing
    assert elapsed < seconds
    assert growth < RSS_BOUND


# connection_max_memory (#5704): one connection's many streams, header blocks, fragments or
# body bytes, each under its own limit, together past a small budget. Ours: upstream has no
# budget, so this runs on Cargo only. Each case is a fresh server in base and in process
# mode. It passes when the connection is refused the way its protocol says, and the server
# serves a fresh connection afterwards.
KIB = 1024
PAD = b'\x00\x05x-pad\x7f\x81\x0f' + b'v' * 2048  # x-pad: 2 KiB, a literal never indexed (127 + 1 + 15 * 128)
METHOD = b'\x82'  # :method GET
PSEUDO = b'\x84\x86\x41\x09localhost'  # :path /, :scheme http, :authority localhost
STREAMS = range(1, 128, 2)  # 64 streams, opened and never ended


def h2_frames(data):
    """(type, stream, payload) of each whole frame in DATA."""
    at, frames = 0, []
    while at + 9 <= len(data) and (end := at + 9 + int.from_bytes(data[at:at + 3])) <= len(data):
        frames.append((data[at + 3], int.from_bytes(data[at + 5:at + 9]) & 0x7fffffff, data[at + 9:end]))
        at = end
    return frames


def h2_budget(port, after=None):
    """64 streams, each a 2 KiB header block split across HEADERS and a CONTINUATION that carries
    the other pseudo-headers, then a PING. 'reset 7', 'reset 11' or 'reset 7+11' when the budget
    reset streams (RST_STREAM REFUSED_STREAM for a stream, ENHANCE_YOUR_CALM for a header block)
    and the connection answered the PING; else how it ended. AFTER(conn, REFUSED_STREAM streams)
    goes on from a reset."""
    with socket.create_connection(('127.0.0.1', port), timeout=5) as conn:
        try:
            conn.sendall(PREFACE + frame(4, 0, 0) + b''.join(frame(1, 0, stream, METHOD + PAD) + frame(9, 4, stream, PSEUDO)
                                                             for stream in STREAMS) + frame(6, 0, 0, PING_ACK[9:]))
        except OSError:
            pass
        received, closed = ending(conn, 10, lambda received: PING_ACK in received)
        frames = h2_frames(received)
        if goaway := [int.from_bytes(payload[4:8]) for kind, _, payload in frames if kind == 7]:
            return 'goaway %d' % goaway[0]
        resets = {stream: int.from_bytes(payload[:4]) for kind, stream, payload in frames if kind == 3}
        if closed or PING_ACK not in received:
            return 'closed' if closed else 'open'
        if not resets or set(resets.values()) - {7, 11}:
            return 'resets %s' % sorted(set(resets.values()))
        if after:
            return after(conn, [stream for stream, code in resets.items() if code == 7])
        return 'reset ' + '+'.join(map(str, sorted(set(resets.values()))))


def h2_refused_reuse(conn, refused):
    """A refused stream's id again after its block's END_HEADERS: a closed stream, so the
    connection ends (its exemption from that check ended with the block)."""
    if not refused:
        return 'none refused'
    conn.sendall(frame(1, 5, refused[-1], METHOD + PSEUDO) + frame(6, 0, 0, PING_ACK[9:]))
    received, closed = ending(conn, 5, lambda received: PING_ACK in received)
    return 'reuse closed' if closed else 'reuse ack' if PING_ACK in received else 'reuse open'


def h2_recovery(conn, _refused):
    """Every stream cancelled, then a new one on the same connection: served."""
    conn.sendall(b''.join(frame(3, 0, stream, struct.pack('!I', 8)) for stream in STREAMS)
                 + frame(1, 5, STREAMS[-1] + 2, METHOD + PSEUDO))
    received, closed = ending(conn, 5, lambda received: any(kind == 0 for kind, *_ in h2_frames(received)))
    status = [payload for kind, _, payload in h2_frames(received) if kind == 1]
    return 'served' if status and status[0][:1] == b'\x88' else 'closed' if closed else 'open'


def ws_budget_fragments(port):
    """A 1 MiB message in 16 KiB fragments: under package_max_length, past the budget."""
    fragment = b'a' * (16 * KIB)
    return ws_outcome(port, ws_frame(fragment, final=False) + ws_frame(fragment, 0, False) * 62 + ws_frame(fragment, 0))


def http_status(port, head, body):
    with socket.create_connection(('127.0.0.1', port), timeout=5) as conn:
        try:
            conn.sendall(head % len(body) + body)
        except OSError:
            pass  # the server may answer before reading everything
        received, closed = ending(conn, 5, lambda received: b'\r\n\r\n' in received)
    return received.split(b'\r\n', 1)[0].decode() or ('closed' if closed else 'open')


def http_budget_body(port):
    """A 1 MiB body: under package_max_length, past the budget."""
    return http_status(port, b'POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: %d\r\n\r\n', b'b' * MIB)


def http_budget_upload(port):
    """A 1 MiB multipart upload: under package_max_length, past the budget."""
    body = (b'--b\r\nContent-Disposition: form-data; name="f"; filename="f.bin"\r\n'
            b'Content-Type: application/octet-stream\r\n\r\n' + b'm' * MIB + b'\r\n--b--\r\n')
    head = b'POST / HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary=b\r\nContent-Length: %d\r\n\r\n'
    return http_status(port, head, body)


TOO_LARGE = {'HTTP/1.1 413 Request Entity Too Large'}
# In process mode the reactor also admits what it dispatches to the worker beside what the
# worker holds, so a burst past the budget may close the connection before the worker resets
# any stream: either caps the connection.
CAPPED = {'reset 7', 'reset 11', 'reset 7+11', 'goaway 11', 'closed'}
BUDGET_CASES = {
    # name: (attack, connection_max_memory, outcomes that pass in base mode, in process mode)
    'h2-budget-session': (lambda port: h2_outcome(port, b''), 128 * KIB, {'goaway 11'}, {'goaway 11'}),
    'h2-budget-streams': (h2_budget, 384 * KIB, {'reset 7'}, CAPPED),
    'h2-budget-header-blocks': (h2_budget, 512 * KIB, {'reset 11'}, CAPPED),
    'h2-budget-refused-reuse': (functools.partial(h2_budget, after=h2_refused_reuse), 384 * KIB,
                                {'reuse closed'}, {'reuse closed', 'none refused', 'goaway 11', 'closed'}),
    'h2-budget-recovery': (functools.partial(h2_budget, after=h2_recovery), 512 * KIB, {'served'}, None),
    'ws-budget-fragments': (ws_budget_fragments, 256 * KIB, {'close 1009'}, {'close 1009'}),
    'http-budget-body': (http_budget_body, 256 * KIB, TOO_LARGE, TOO_LARGE),
    'http-budget-upload': (http_budget_upload, 256 * KIB, TOO_LARGE, TOO_LARGE),
}
BASE_ONLY = {
    'h2-budget-recovery': 'process mode: the reactor refuses dispatching the cancels themselves while the worker '
                          'holds the budget, and closes the connection',
}


@pytest.mark.parametrize('mode', ['base', 'process'])
@pytest.mark.parametrize('name', list(BUDGET_CASES))
def test_budget(engine, name, mode):
    attack, budget, base, process = BUDGET_CASES[name]
    if mode == 'process' and process is None:
        pytest.skip(BASE_ONLY[name])
    env = {**(SERVER_ENV or {}), 'TEST_MODE': mode, 'TEST_MEMORY': str(budget)}
    with server(engine, Path(__file__).with_name('abuse.php'), env) as (port, _):
        assert request(port)[0] == 200
        outcome = attack(port)
        print(f'{name} {mode} {engine.name}: {outcome}')
        assert request(port)[0] == 200, 'the server stops serving after the attack'
    assert outcome in (base if mode == 'base' else process)
