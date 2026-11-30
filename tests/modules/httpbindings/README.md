# PHP HTTP binding tests

Contract: [native/httpbindings/contract.md](../../../native/httpbindings/contract.md).

The PHP HTTP classes are Rust: `crates/phphttp` (cookies, request parser,
response headers and trailers, server and coroutine server, WebSocket) over the
policy in `crates/httpbindings` and the zlib bodies in `crates/deflate`. Their
unit tests cover the pure policy; for example `settings.rs` compares the `start`
settings order with upstream's across every subset of its keys, and `server.rs`
walks the coroutine accept loop's branches. The pinned `swoole_http_server`,
`swoole_http_server_coro`, `swoole_http_cookie`, `swoole_http_response`,
`swoole_http2_server` and `swoole_websocket_server` PHPTs in the PHPT gate cover
the PHP behaviour.

`test_coro_length_func.py` (`httpbindings-coro-length-func`, Cargo build only) runs
`coro_length_func.php`: a `Coroutine\Http\Server` whose settings carry
`package_length_func` answers three connections in turn and shuts down. Each
connection owns its length function, so closing one leaves the listener's intact.

Compression negotiation, the PHP context's stored method, codec eligibility and
level selection share `httpbindings::Compression`. Its byte-sized zero variant
keeps the context's zero initialization valid. Tests retain the native numeric
substring-preference oracle and cover all capability masks, skip-before-error
ordering, negative codec defaults and inverted bound ordering. Codec levels remain
numeric values; unavailable codecs are typed errors, not negative method codes.

`httpbindings-lifetimes` ([test_lifetimes.py](../integration/test_lifetimes.py), Cargo
build) runs `lifetimes/coroutine_servers.php`: `Coroutine\Server` and
`Coroutine\Http\Server` serve sequential and concurrent connections with a
`package_length_func` set, close them in different orders and shut down with some
still open; each connection keeps measuring with its own reference.
