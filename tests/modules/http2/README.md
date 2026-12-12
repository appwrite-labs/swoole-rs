# HTTP/2 tests

`crates/http2` holds the settings and frame codecs and the HTTP/2 policy;
`crates/phphttp/src/http2` holds the server and `crates/phphttp2` holds
`Swoole\Coroutine\Http2\Client`. The HTTP/2 PHPTs in the PHPT gate cover both.

`cargo test -p swoole-rs-http2` runs the unit tests and upstream's
`core-tests/src/protocol/http2.cpp` TESTs, ported with the same inputs and
expected values since the hybrid has no `swoole_http2.h` to build them against:

| Upstream TEST | Rust test |
| --- | --- |
| `Http2SettingsTest.default_settings` | `http2_default_settings` |
| `Http2SettingsTest.unknown_setting_preserves_defaults` | `unknown_setting_preserves_defaults` |
| `Http2SettingsTest.max_headers_ignores_zero` | `max_headers_ignores_zero` |
| `http2.pack_setting_frame` | `http2_pack_setting_frame` |
| `http2.status_code_boundaries` | `status_code_boundaries` |
| `http2.frame_length_requires_complete_header` | `frame_length_requires_complete_header` |
| `http2.frame_header_uses_network_byte_order` | `frame_header_uses_network_byte_order` |
| `http2.get_type` | `http2_get_type` |
| `http2.get_type_color` | `http2_get_type_color` |
| `http2.ssl` | not ported: needs the nghttp2 client |

## HPACK

`crates/http2/src/hpack.rs` replaces the nghttp2 HPACK subset upstream bundles
(`thirdparty/nghttp2/nghttp2_hd*.c`), coding as it does: the same indexing
choices, table size updates, limits and `NGHTTP2_ERR_HEADER_COMP` failures.
`hpack.rs` (`cargo test -p swoole-rs-http2 --test hpack`) decodes every RFC 7541
Appendix C example, whole and in fragments, with the table sizes listed there;
encodes C.4's requests to the same bytes; checks the encoder's indexing and table
size updates, static name-group boundaries and the decoder's errors; and decodes encoded and corrupted blocks
on one connection alongside crates/oracle's nghttp2 inflater, which must agree on
every field and failure. The `http2_hpack` fuzz target runs the same comparison
step by step.

`http_server.get_package_length` is a Rust case in `tests/modules/http/server`
(`http-server-rust`), packing its settings frame with crates/http2's codec.

## Raw frames

The `http2-frames` gate runs this directory's `test_*.py` on the Cargo build.
`test_client.py` runs `Swoole\Coroutine\Http2\Client` against a server that
writes raw frames: the client's PING ACK must carry the PING's own payload
(RFC 9113 6.7), and one client serves two coroutines: while one waits in `recv()`,
the other calls `stats()`, `isStreamExist()`, `send()` and `ping()`, then receives
the second response. `test_server.py` sends a request body over the server's
`package_max_length`: the reset must be a 4-byte RST_STREAM on the request's
stream, with the connection's framing intact after it (RFC 9113 6.4). A peer that
sets a zero initial window and never sends WINDOW_UPDATE gets a GOAWAY and loses the
connection once the response's send deadline (the server's `send_timeout`) passes.
Over TLS, a WINDOW_UPDATE past 2^31-1 followed by another frame in the same record
still gets its GOAWAY FLOW_CONTROL_ERROR (h2spec 6.9.1/2): the later frame must not
abort the close queued behind it.
Since 6.3.1, `Server::command()` waits for a reply even after `socket_read_timeout`
expires. Explicit cancellation and shutdown interrupt that wait.
`test_header_reentry.py` serves `tests/modules/http/header_reentry.php` over h2c
to `Swoole\Coroutine\Http2\Client`: a header or trailer value's `__toString`
replaces the array being sent, and the response must carry the headers as they
were when sending began. In its last request, a header value and a cookie value
replace the client's own request `headers` and `cookies` the same way, and the
fixture's `/echo` must receive them as they were when sending began.

## Conformance

`h2spec.py` runs h2spec (pinned release and SHA256, strict cases included) against
`h2spec.php`, an `open_http2_protocol` server, over h2c and TLS on each engine. A
case that passes on upstream and not on another engine fails the run; upstream's own
failures are listed in the report, not hidden. The merge tier runs it on upstream
and the Cargo build (`.github/workflows/h2spec.yml`), as does a PR that touches
HTTP/2 code.

```sh
python3 tests/modules/http2/h2spec.py --engine upstream=target/upstream/src/modules/swoole.so \
  --engine cargo=target/ext/swoole.so
```

`frame_length` returns `Option<usize>`: a complete nine-byte header yields the
24-bit payload size plus nine, otherwise None. The ports callback restores the
native zero/count convention; original unit and fuzz expectations are unchanged.

`test_server.py::test_max_headers_conversion` sends four HPACK headers after signed, unsigned and
overflow boundary values of `http2_max_headers`. It checks final 6.3's unsigned
conversion of negatives, upper clamp, and zero preserving the previous limit.
