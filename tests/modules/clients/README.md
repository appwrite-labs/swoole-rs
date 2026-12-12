# Clients and resolver migration

The client and resolver (`crates/clients`). Rust owns `network::Client` state and operations,
using the reactor's socket record directly, with its TLS context and proxies.
The DNS lookup (`dns.rs`, `cares.rs`), the persistent client pool and the PHP
classes (`crates/phpclients`) are Rust too; no C++ remains (native/clients/contract.md).

## Actual-body differentials

`crates/clients/tests/upstream.rs` runs the Rust code against the pinned C++ in
`swoole-rs-oracle`: the Set-Cookie split, the `Address` methods (`verify_ip`,
`verify_port`, both `assign`s, `is_loopback_addr`), the hosts-file lookup, the DNS
name codec, the DNS address text and the socket DNS lookup
(`dns_lookup_impl_with_socket` over a UDP socket double).
`network/dns.cpp` and `address.cpp` are Rust cases in `hooks-system-rust` (see
[the hooks README](../hooks/README.md)).

## Fresh socket ownership during bailout

Run `python3 tools/dev.py docker -- tests/modules/clients/fresh_socket.py` to check
that an early return with a pending bailout closes a fresh socket exactly once.
The Linux fixture uses PHP FFI to call the Rust owner inside a live Zend executor.

## Native socket-control unit coverage

`socket_ops.rs` runs the production client's socket-control table in the Rust
unit-test binary: descriptor flags, successful and failed address assignment,
both kernel timeouts, raw/synchronous/nonblocking TCP connects, `SO_ERROR`, and
an event with no reactor. A real OpenSSL session on a loopback connection also
checks that a pending handshake requests input and reuses its original session
and frozen hostname after the mutable context changes. It releases the native
session through production client close before its owner frees the client. The
recording cases receive their table at construction and retain their original
inputs and expected traces. The socket
record operations, safe TLS operations, reactor enqueue/drain callbacks and the
one-shot connect-timer closure compile in both builds. Recording clients receive
explicit callbacks for the unchanged send and watermark traces, and explicitly
supply timer creation/cancellation effects, retaining their cancellation-before-free
and timeout traces. Original async client cases exercise the real callbacks and
timeout delivery; the native-table test verifies real timer creation and idempotent
cancellation with a manually driven thread timer. Synchronous sends, sync/async
sendfile and socket/TLS release also use the supplied table; recording cases retain their original send and cleanup traces. The native
TLS test closes a pending session through the production client and checks that a
second close does nothing.
Socket TLS calls retain an OpenSSL reference in `HeldSsl` and borrow `Ssl`/`Bio`
handles from it. Closing the socket's SSL slot drops its reference while a pending
operation retains its session. `tls::dtls::tests::the_session_is_its_sockets_ssls`
also reads the retained BIO's queue after close; the `HeldSsl` compile-fail example
checks that a copied handle cannot escape the lease.
The client host registers the DNS pool dispatcher alongside framed receives.
Unit fixtures register their recording dispatcher and retain the original DNS
success/error traces. The hooks crate constructs its own pool event and retains
its resolver request until completion; clients no longer mirrors the event layout.
SOCKS5 admission, negotiation and handshake call `owned_proxy` directly; recording
IO fixtures feed real replies and assert the emitted negotiation/connect packets. The framing loop takes the client’s input allocation for one read and lends it to
the length or EOF reader. The Miri case
`the_framed_receive_buffer_stays_usable_across_input_edits` checks a partial
packet, a nested read, and client destruction during the callback.
Receive, append, synchronous receive and datagram receive use the same operation
table in production and tests. `ReadBuffer` retains initialized bytes versus spare
capacity across the callback boundary. Real TCP and async UDP tests check binary
payloads, initialized tails, EOF and sender addresses for both buffer types.
No `cfg(not(test))` stand-ins remain in this crate.

Proxy handshakes receive the scratch-buffer loan through the same table. The
native entry uses the real thread buffer; recording tests keep their 64-byte
fixture and original traces. The synchronous receive loops stay inside the loan,
and async HTTP requests are still copied before a send can invoke callbacks.
The SOCKS5 handshake is handed the bytes the read wrote.

## network/client.cpp in Rust

`core-tests/src/network/client.cpp` no longer builds. `client.rs` holds its 43
TESTs, one function each with upstream's name, inputs, ports and expected values:
TEST `client.<name>` is the case `client.<name>` (function `<name>`). The case
binary is the hooks one (`tests/modules/hooks/system`, which includes this file),
so `hooks-system-rust` builds and runs it over
the crates and system.py's static libswoole.a (the pin's thirdparty and native/'s Zend-free sources). A
`Client` is crates/clients' state: made by `client::create`, whose `Owner` the
test keeps and whose drop deletes it, and given its callbacks by `client::listen`;
its methods, `enable_ssl_encrypt` and `ssl_verify` among them, are `client::Handle` calls or other
`swr_v1_clients_*` exports, and the `Socket` TLS reads are called under their
upstream symbols (`ssl_get_peer_cert_chain(limit)`'s PEM of each certificate is
corebase::tls' `CertRef::pem`).
`set_tls_host_name` assigns a fresh `SSLContext` with the name set.
`SyncClient` and `AsyncClient` are `Client`'s `created`/`connected` bookkeeping.
`swoole_timer_after` takes the Rust closure through `corebase::timer`'s
`swoole_rs_corebase::timer::add_fn`. The `Server` fixtures are std servers forked after
binding (an echo, the 403 proxy reply, a slow reader): the cases assert only on
the client. For `async_tcp_ssl_handshake_fail`, a local HTTP server sends a plain
400 response to the TLS ClientHello. For `async_tcp_socks5_proxy_handshake_fail`,
a loopback listener leaves the greeting unanswered until the one-second timeout.
These peers replace www.baidu.com:80. The remaining exclusions are `bind`
(EACCES, not EINVAL, off a root container) and `sync_ssl_sendfile`: each `recv` lands at the buffer's start, and www.baidu.com's
~730 KB page fills the 64 KB buffer with reads no larger than a TLS record, so
the bytes the assertion finds "baidu.com" in are overwritten and the rest were
never written.
The merge tier runs all nine proxy cases against Tinyproxy and SOCKS5 on the
upstream ports. The proxies resolve `www.baidu.com` to a local HTTP/TLS server
that returns the request's Host header. In the no-DNS-tunnel case the client
resolves `core-tests-origin.test` to that same server before sending its IPv4
address to SOCKS5. The HTTP requests and response assertions are upstream's.
`connect_timeout` and `async_connect_timeout` connect to a local listener whose
accept queue is full, not to the address upstream assumes drops the SYN
(19.168.0.99, 192.168.1.199): a network that rejects the route answers
`ENETUNREACH` instead of letting the connect time out.

`http_format.rs` (the `http_format` test of `swoole-rs-clients`) is the former
`http_format_witness.cpp`, one Rust test per block of checks, comparing
`http_format::http_format` with the pinned request formatter calls
(`swoole_rs_oracle::clients::http_format`: the pinned `sw_snprintf` and form formats)
at the same texts, numbers and bounded capacities. The `swr_v1_clients_http_format`
export the witness called had no other caller and is gone, replaced by the safe
function that was its body:

| Witness block | Rust test |
| --- | --- |
| 230,400 bounded-capacity cases: result, errno and the 4096-byte output | `bounded_capacities_match_upstream` |
| six null-output cases | `null_output_matches_upstream` |
| a span that is null with a length | `an_invalid_span_is_an_error` |

The witness's last case, a null output of capacity 1, checked the export's own
argument validation, which went with the export: a slice is never null.

The persistent-pool witness runs in `clients-unit` (`pool::tests`): the same
100,000 operations, 700,000 state checks, fork isolation, token teardown and
allocation-failure prefixes now call the Rust exports directly. Its retired
C++ RAII adapter had no production callers. PHP pool/fork runtime witnesses
remain separate below.

## PHP runtime witnesses

`php_<family>.py` runs `php_<family>.php` against native and selected engines
using private peers on ephemeral ports. Families: `lifecycle`, `http`, `dns`,
`pool`, `pool_fork`, `resolver`, `http_connection`, `http_format`, `coro`,
`async`, `coro_io`. `socket_custody.py` (`clients-php-socket-custody`) runs
`socket_custody.php` the same way: imported socket and stream ownership, binary I/O,
the factory fallback and hooked pair release.
`clients-lifetimes` ([test_lifetimes.py](../integration/test_lifetimes.py), Cargo
build) runs `lifetimes/protocol_callables.php`: a socket or client owns its
`package_length_func` and `write_func`, a replaced one goes only once the new one is
in, and each accepted connection holds the listener's for itself, whichever is closed,
replaced or freed first.
`php_reentrant_close.py` (`clients-php-reentrant-close`, every lane, Cargo build)
closes a persistent `Swoole\Client` from its `package_length_func` while `recv()`
holds the connection: `recv()` fails with 5001, and the key's next connect is fresh.
It also runs a `Coroutine\Http\Client` whose `write_func` calls `get()`, `post()`
and `recv()`. Since 6.3.1, `get()` and `post()` return false with `SOCKET_EBUSY`
while a request is in progress. Nested `recv()` returns false with
`SWOOLE_ERROR_CO_HAS_BEEN_BOUND` because the outer response holds the parser.
The callback replaces itself and reads its client mid-response while another
coroutine calls `set()` and `getDefer()` across the `get()` and `download()` yields.
Every chunk and the downloaded file arrive intact.
`php_reentrant_close_websocket.php` calls `recv()` on an upgraded client from a
second coroutine while the first waits on a frame. As in upstream, the script stops
with the bound-socket fatal error.
`php_property_array.py` (`clients-php-property-array`, every lane, Cargo build)
gives `uploadFiles` and `setting` an object whose `__destruct` writes the
property again: `addData` and `set` keep an array it writes, and `addData`
returns false, leaving the value, when it writes anything else.

`php_enable_ssl.py` (`clients-php-enable-ssl`, every lane, Cargo build) calls `enableSSL()`
on a sync and an Async `Client` made without `SWOOLE_SSL`, against a self-signed local peer
(its certificate made with `openssl req`): `ssl_verify_peer` alone fails the handshake,
`ssl_cafile` naming the certificate passes it, and an `ssl_host_name` it doesn't name fails it.

```sh
python3 tests/modules/clients/php_http.py --build-manifest BUILD_MANIFEST \
  --engine native=/path/native.so --engine hybrid=/path/selected.so \
  --php-extension curl --php-extension sockets --output target/clients-php-http.json
```

`php_attestation.py` refuses to run unless the selected extension matches the
build manifest; the extension hash must also stay unchanged across the run.
`--native-only` (all except `http`
and `dns`) runs native controls and reports `passed: false`. `php_dns.py`
rejects c-ares builds, which bypass the converted codec. `php_async.py` bailout
mode expects the callback's `exit(43)` to end the script at `Event::wait()`.
`php_pool_fork.py` needs pcntl.

## Original PHPTs

Upstream PHPTs for this module run in the merge tier's PHPT gate (the `phpt-*` jobs), which runs every pinned PHPT on upstream and the Cargo build. To attribute a gate regression to this module, see *Attributing a regression* in [corpus/upstream/README.md](../../../corpus/upstream/README.md).

## Known gaps and differences

- macOS Rust ASan archives fail to link (`___asan_version_mismatch_check_v8`);
  Rust ASan runs on Linux only.
- `domain_decode_matches_upstream`'s case count differs by platform because plain
  `char` is signed on macOS and unsigned on Linux.
- Some inputs are outside the compared domain and are not compared.
- The Rust pool frees its container buffers at teardown; the original leaks
  residual queues. Neither closes the opaque Client tokens.
- Removing temporary hosts-parser containers and IP-text string appends changes
  allocation-failure behaviour.
- `Address::verify_ip`/`assign`: macOS keeps its decimal leading-zero grammar
  and native `inet_pton` for scoped IPv6; Linux is strict.
- Async gate locale coverage is the C locale only.
- The pinned `SHUT_RDWR` branch sets only `shutdown_read`; this is preserved.
- `network::Client` itself (crates/clients/src/client.rs) is covered by its Rust
  unit tests with explicit socket, reactor, framing and DNS operations,
  the original client cases and the PHPTs.

The HTTP connection fixture also splits response headers across writes, receives a
128 KiB body across multiple reads, and reuses the same connection for a second
response. Existing callback-close and callback-throw cases cover response-buffer
ownership while the parser invokes PHP. A local WebSocket handshake includes its
first frame in the same write, checking that upgrade retains the received tail.

`test_settings.py` checks final 6.3 size exceptions for synchronous/coroutine clients
and sockets, conversion exception identity and ordering, boundary quantities, and
retained framing after a failed conversion. It supplements the unchanged upstream
`tests/swoole_server/parse_option_to_size.phpt` and
`tests/swoole_coroutine/settings_exception.phpt`.
