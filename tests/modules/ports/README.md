# ListenPort tests

Contract: [native/ports/contract.md](../../../native/ports/contract.md).

`crates/ports` holds the port policy and receive callbacks (`read.rs`),
unit-tested with `cargo test -p swoole-rs-ports`. `Swoole\Server\Port` is
`crates/phpserver`; `set()`'s options are `port_settings.rs`, unit-tested there.

`core-tests/src/server/port.cpp`'s TESTs are `crates/ports/src/methods.rs` tests, same
inputs and expected values (`cargo test -p swoole-rs-ports --all-features server_port`):

| Upstream TEST | Rust test |
| --- | --- |
| `server_port.import` | `methods::tests::server_port_import` (Linux: macOS answers `SO_ACCEPTCONN` with `ENOPROTOOPT`) |
| `server_port.create_socket_failure_can_retry` | `methods::tests::server_port_create_socket_failure_can_retry` |
| `server_port.create` | `methods::tests::server_port_create` |
| `server_port.buffer_watermarks_defaults_and_boundaries` (v6.3.1) | `methods::tests::server_port_buffer_watermarks_defaults_and_boundaries` |
| `server_port.buffer_watermarks_reject_unreachable_or_overlapping_thresholds` (v6.3.1) | `methods::tests::server_port_buffer_watermarks_reject_unreachable_or_overlapping_thresholds` |
| `server_port.dgram` | `methods::tests::server_port_dgram` |

The `Server` is the tests' head over a `ServerConfig` with `enable_reuse_port`, and
`add_port` is the `create_socket` it calls. `swoole_get_last_error()` is set by the log
macros, which the tests turn on with `log::capture`, as `swoole_init` does. `cert_file` is written into its slot, as upstream assigns the string,
without the setter's file check.

`core-tests/src/server/server.cpp`'s `server.ssl_matches_wildcard_name` starts no server, so
it is `swoole_rs_server::port_tls::tests::server_ssl_matches_wildcard_name`, over the Rust
`ListenPort::ssl_matches_wildcard_name`: upstream's 44 live `EXPECT`s with the same subject,
certificate name and expected result, in its order (its commented-out ones stay out).
server.cpp's other TLS TESTs start a server: tests/modules/http/README.md maps them.

`core-tests/src/server/server.cpp`'s `server.protocols` reads only its port's
`get_protocols()` and `clear_protocol()`, so it is `methods::tests::server_protocols`
over a port of its own, with the same flags and expected names (`cargo test -p
swoole-rs-ports --all-features server_protocols`). The rest of server.cpp is
`tests/modules/http/server` (see the HTTP module's tests README).

## Running checks

`tools/dev.py` registers most of these as `ports-*` phases.

### Lifetimes

`task_worker_lifecycle.rs` covers final v6.3 task-worker initialization before
`WorkerStart`, shutdown requested by that callback, deferred log signals, invalid
finish sources, and counter conservation under concurrent dispatch/completion.
`task_result_close.rs` checks immediate descriptor closure and reactor-pass record
retirement. These are regressions for `src/server/task_worker.cc`, not GoogleTest
ports. `lifetimes/task_unpack.php` compares Zend string conversion, invalid-package
warnings (including a throwing handler), and inline/file round trips with the pin.

`connection_scans.rs` and `admin_scans.rs` cover the server's descriptor scans:
fixed bounds despite callback changes, concurrent bounds updates, closing a later
slot from a callback, and fd-based ownership before any socket borrow in PROCESS
and THREAD modes. Single-session admin queries reject foreign owners and stale
generations. BASE scans visit their private table. These are Rust regressions
for final v6.3.0 `foreach_connection`/`foreach_connection_on_reactor`, not GoogleTest
ports. Run them with `cargo test -p swoole-rs-server --lib scan_tests` (also under
ThreadSanitizer); original shutdown and heartbeat PHPT assertions remain intact.

`ports-lifetimes` ([test_lifetimes.py](../integration/test_lifetimes.py), Cargo build)
runs `lifetimes/`: `ports_array.php` (a `Swoole\Server\Port` lives as long as its
Server, whatever PHP writes to `$server->ports`, in base and process mode) and
`callable_reentry.php` (`on()` and `set()` install the new callable and its property
before the old callable goes, so a destructor that calls `on()` or `set()` again finds
the first call complete; the served replies name the callables that ran).

### Event catalog and `getCallback` against the pin

`catalog.rs` (the `catalog` test of `swoole-rs-ports`, in the `ports-unit` phase) is the
former native gates `gate.cc` and `callback_property.cc`: the same names against the
same pinned (v6.2.5) definitions, which `crates/oracle` compiles unchanged (`ports`: the
callback enum of `ext-src/php_swoole_server.h`, `server_port_event_map` and the
`getCallback` body of `ext-src/swoole_server_port.cc`, and swoole.h's
`swoole_strcaseeq`). Each C export the gates called is replaced by the safe function
that was its body. The exports, their header (`swoole_rs_ports.h`), the gates' scripts
and the `ports-policy` and `ports-callback-property` phases are gone.

| Gate checks | Rust test (`catalog.rs`) | Export → function |
| --- | --- | --- |
| `gate.cc`: every key, its upper case, every byte at every position of every key, `""`, `unknown` and `connect\0`, matched exactly and folded, index and property against the pinned catalog and `swoole_strcaseeq`: 108,647 checks | `event_catalog` | `swr_v1_ports_event` → `event` |
| `callback_property.cc`: the pinned `getCallback` body against the Rust getter over the keys, their upper case with every byte at every position, four fixed names and 4096 random ones (xorshift32, seed `0x81715`), with every property set and every property null, in the `C`, environment and `tr_TR.UTF-8` locales: 62,520 comparisons per available locale (187,560 with all three) of the returned property and the order of the Zend calls | `get_callback` | `swr_v1_ports_callback_property` → `callback_property` |

The gate's last check passed a null span of no bytes; a slice cannot be null, so the
test passes an empty name. The getter's two sides ran in one model of the Zend calls
(string conversion, `zend_string_tolower`, the silent property read, the copy); the
pinned side still does, in `crates/oracle/shim/ports.cc`, and the Rust side is
`crates/phpserver/src/port.rs`'s `get_callback` in the same terms (`rust_get_callback`,
as `callback_property.py`'s `RUST_GET_CALLBACK` was). `callback_property.py` read PHP's
`zend_tolower_map` through FFI and required it to fold exactly `A`-`Z`; the model folds
exactly those, and nothing checks the PHP binary's table any more. The gates ran their
C++ under ASan/UBSan; the tests don't. A locale the host lacks is reported on stderr,
not passed, and a host with none fails.

PHP runtime checks:

```text
python3 tests/modules/ports/configuration.py --engine ... --build-manifest target/ext/build-manifest.json [--case NAME] --output REPORT
python3 tests/modules/ports/php.py --engine ... --output REPORT
```

- `configuration.py` compares setting conversion, reentry, ignored SSL, port
  collection and the six fatal rejections across engines, and checks on the
  candidate alone that the server keeps a Port its `ports` array no longer holds. It checks that a
  throwing conversion propagates the original exception before type validation. Before running it checks that the
  one engine with the ports feature bit is the extension the build manifest
  names (pin and SHA-256).
- `php.py`: reflected property order, visibility and defaults; event registration/lookup, unknown-event warnings, Stringable
  reentry and callback replacement lifetime across engines.
- `test_callback_reentry.py` (`ports-callback-reentry`, Cargo build only) runs `callback_reentry.php` against its
  stored output: `set()`'s option warning reaches an error handler that calls `set()` and `on()` on the same port, and
  `on()` replaces a callback from that callback's own destructor.
- `test_dispatch_after_close.py` (`ports-dispatch-after-close`, Cargo build only) runs `dispatch_after_close.php`
  against its stored output: a process-mode reactor reads two packages in one receive, and a dispatch function holds
  the second until the worker has answered the first and closed the session. The client still reads that answer before
  the end of the stream, and the worker's receive callback runs once.
- Upstream PHPTs for this module run in the merge tier's PHPT gate (the `phpt-*` jobs), which runs every pinned PHPT on upstream and the Cargo build. To attribute a gate regression to this module, see *Attributing a regression* in [corpus/upstream/README.md](../../../corpus/upstream/README.md).

## Known failures

- On macOS the original `heartbeat_3` PHPT (upstream TODO) and the Linux-only
  length big-packet PHPT skip, so the strict Mac originals gate stays false.

`ports-sni-originals` runs the two unchanged pinned HTTP-server SNI PHPTs on
the loaded production extension through PHP's official runner. Candidate loops
require the selected extension to pass every case; integrate/compare loops run
both native and selected engines. Missing SSL support remains a failure of this
required gate, never a passing capability exclusion.

### Server startup and shutdown

- `test_thread_startup.py` (ZTS variant) injects a throwing `__serialize` and a
  delayed `listen()` failure, checking the original exception and absence of
  worker bootstrap side effects. It also checks a throwing `__unserialize`
  preserves the worker's settings and a library helper's exception stays catchable. It requires a real thread-enabled PHP build.
- Server unit tests `single_worker_restores_its_caller_on_success_and_failure`
  and `master_thread_by_mode` cover BASE caller restoration after success and
  setup/wait failures, and manager publication after successful master setup.
  These are Rust regressions for the v6.3.0 lifecycle changes, not GoogleTest ports.
- The unchanged `swoole_http2_server/header_block_send_failure.phpt` also covers
  response teardown after a BASE server returns to its enclosing Process worker:
  late response accounting must not access the released server.

### Receive callback transitions

`core-tests/src/server/connection_state.cpp`'s
`ConnectionState.dtls_read_without_a_session_retires_the_connection` is
`server::conn_io::tests::dtls_read_without_a_session_retires_the_connection`:
the published TCP transport is switched to a DTLS port without a DTLS session,
the installed read handler succeeds, and the session lookup is empty afterward.

The receive-state regressions also cover TLS Connect callbacks that close,
pause, resume or reenter reads, preserving pending WRITE interest while delayed;
DTLS empty/retry reads versus terminal errors; and length callbacks returning
malformed, zero, valid or oversized lengths after closing their connection.
`lifetimes/length_callback_close.php` exercises those length results through PHP
in the existing `ports-lifetimes` gate, expecting one close and no receives.
`lifetimes/length_callback_queued_close.php` checks the same return values with
queued output: every byte drains, no input is dispatched, and close occurs once.
`session_validation.rs::length_callback_state_rejects_closing_and_replaced_transports`
checks that a callback retains paused input but rejects a pending close, a different
socket, a successor session and an inactive slot before consulting pause state.
`lifetimes/tls_connect_receive.php` completes real TLS handshakes and checks
immediate confirm, Connect-triggered close, and pause followed by timer resume.
It generates a temporary self-signed certificate and removes it after shutdown.

### Session queries and explicit listener sockets

`session_validation.rs` runs in `cargo test -p swoole-rs-server --lib`.
It covers TLS readiness, active and peer-closed query results, bind/protect mutations,
stale pause/resume requests, negative IDs at the session-table modulo boundary,
copied client metadata across an actual descriptor
reuse, and rejection of accepted sockets or listeners of the wrong protocol.
The reuse case runs in a child test process so parallel tests cannot take its fd.
It uses the snapshot values from
`core-tests/src/server/connection_state.cpp`'s
`cached_reader_cannot_account_data_to_a_reused_descriptor` (100 queued bytes and
last-dispatch time 123), but is a focused query regression, not a port of that
TEST's receive-accounting assertions. A separate concurrent test alternates two
session generations while three readers verify that each copied snapshot belongs
to the requested generation and that iterator results pair each session with its
own listening descriptor. Heartbeat tests cover protected, TLS-unready,
closing, and already-requested forced closes.

Original PHPT coverage is run unchanged through `corpus/upstream/run.py`:
`swoole_server/{pause_in_eof_callback,pause_with_pending_output,heartbeat,
heartbeat_true,heartbeat_with_base,connection_iterator_offset_exists,
sendto_invalid_server_socket}.phpt`.

### Close claims and worker recovery (6.3)

`close_claims.rs` and `close_recovery.rs` run in the server library tests. They
exercise the production claim, worker event, pending-close and transport-release
paths. The recovery fixture uses a real worker datagram pipe; the claim fixture
records outgoing IPC and explicitly consumes the successful close command.
Active closes from non-owner workers first reach the transport's reactor, which
registers recovery before sending CLOSE to the selected logical callback worker.
Additional regressions consume that real pipe message without claiming it, publish
a replacement PID and verify one active-close callback, retained reset policy and
transport retirement. They also cover failed handoff cleanup and active requests
arriving after an exit scan while replacement publication is still pending.

The following focused ports map to the same-named `ConnectionState` TESTs in
`core-tests/src/server/connection_state.cpp`, preserving their callback counts,
retry outcomes, and protocol flags:

- `failed_close_command_can_retry_without_another_callback`
- `late_close_cleans_worker_resources_without_replaying_the_callback`
- `close_callback_receives_protocol_context_captured_with_the_claim`

`close_recovery.rs` maps to `ConnectionHandoff` scenarios in that file:

| Rust test | Upstream TEST |
| --- | --- |
| `consumed_unclaimed_close_is_resent_after_replacement_publication` | `consumed_unclaimed_close_is_resent_after_replacement_publication` |
| `unclaimed_close_is_resent_even_while_the_old_reload_worker_is_alive` | `unclaimed_close_is_resent_even_while_the_old_reload_worker_is_alive` |
| `unpublished_worker_pid_preserves_close_and_retries_after_publication` | `unpublished_worker_pid_preserves_close_and_retries_after_publication` |
| `old_callback_owner_exit_is_detected_even_when_the_dispatch_target_is_alive` | `old_callback_owner_exit_is_detected_even_when_the_dispatch_target_is_alive` |
| `replacement_claim_preserves_a_live_callback_when_the_original_target_exits` | `replacement_claim_preserves_a_live_callback_when_the_original_target_exits` |
| `ordinary_additions_to_a_nonempty_waiting_map_do_not_restart_scanning` | `ordinary_additions_to_a_nonempty_waiting_map_do_not_restart_scanning` |
| `late_claimed_registration_is_checked_even_when_the_map_is_nonempty` | `late_claimed_registration_is_checked_even_when_the_map_is_nonempty` |

`ConnectionState.abort_escalation_preserves_first_close_reason` runs under
the same name in `server::conn_io`. The process worker sends a deferred CLOSE,
the reactor escalates to an I/O reset, and the queued command retires the session.

These focused recovery ports substitute an already-reaped child PID and a live
parent PID for the upstream worker fixtures, retaining the original session,
pending-count and retry assertions. Additional regressions cover original plus
resent CLOSE delivery, duplicate and late CONNECT certificates, shutdown followed
by RESUME_RECV, a stale waiting entry after a generation change, and closed queued
data preserving the last error. They do not claim to port every ConnectionState
or ConnectionHandoff TEST.

`invalid_active_close_worker_releases_the_transport` checks that an active close
targeting an absent worker or an out-of-range worker ID retires the transport
without queuing a callback or leaving recovery state, while retaining other sessions.

The unchanged PHPTs `swoole_server/close_callback_once.phpt`,
`swoole_thread/server/close_callback_once.phpt`,
`swoole_server/close_after_worker_exit.phpt`, and
`swoole_server/close_after_worker_exit_multiple_reactors.phpt` exercise the real
process/thread workers, forwarded closes and replacement workers through the
official runner.

The close-command retry regression also checks that `getClientInfo()` retains the original close errno after `onClose`, as v6.3.0 `finish_close_callback` does until transport retirement.

### Send cleanup and heartbeat delivery

- `heartbeat_pipe.rs` ports v6.3.0
  `ConnectionHandoff.heartbeat_pipe_yields_after_a_bounded_batch_and_keeps_the_remaining_request`,
  `ConnectionState.background_heartbeat_recent_activity_filter_does_not_acquire_the_slot_lock`
  and `ConnectionState.background_heartbeat_can_stop_between_close_requests` under the same names.
  It also checks that the scanner yields only expired, unprotected sessions with the slot lock released.
- `heartbeat_close.rs` ports v6.3.0 `ConnectionState.delayed_heartbeat_close_rechecks_activity_and_protection`:
  a one-second idle limit, activity refreshed after the candidate, protection toggled before delivery,
  and exactly one notification after unprotect. It also checks owner mismatch, reactor shutdown and retired sessions.
- `queued_send.rs` exercises failed queued sendfile cleanup with an owned file truncated after enqueue and
  data behind it: transport closure discards the data and removes the file. A blocked 1.25-second send timer
  starts and rearms at 1250 ms, then disappears once output drains.
- `send_waiters.rs` runs the production waiter drain with cancellation making no callback or queue change:
  every waiter is attempted once, and a bailout stops draining without retaining a queue borrow.
- The unchanged `swoole_server/bug_6196`, `send_after_peer_close`, heartbeat and sendfile PHPTs run through
  the official upstream runner on the built extension.

### Datagram delivery and dispatch keys

Run `cargo test -p swoole-rs-server --lib reactor_thread::datagram_tests` for the
v6.3.1 cases from `core-tests/src/server/dispatch_dgram_crc.cpp`. Each row names
the test in [datagrams.rs](datagrams.rs) after its upstream case. The fixture
uses real nonblocking sockets and captures the packets passed to the factory.
The native `enable_empty_packet` setting defaults to false. PHP exposes no such
setting, so the original `empty_datagram.phpt` still skips.

| Upstream suite | Case | Coverage |
| --- | --- | --- |
| `DatagramReceiveTest` | `empty_packets_are_dispatched_and_do_not_stop_draining` | UDP, UDP6 and Unix datagram order with delivery enabled |
| `DatagramReceiveTest` | `empty_packets_are_ignored_by_default_without_stopping_draining` | The same sequence under the default setting |
| `DatagramIpReceiveTest` | `dtls_empty_packets_do_not_create_sessions_or_stop_draining` | Both IP families and both settings, with no DTLS accept or dispatch |
| `server` | `udp6_dispatch_key_ignores_text_buffer_history_and_source_port` | The same IPv6 address from three ports |
| `server` | `unix_dgram_dispatch_key_ignores_padding_and_unnamed_peer_history` | Three padding values and an unnamed sender following a named peer |

### Accepted socket ownership

The final v6.3.0 `core-tests/src/server/connection_state.cpp` handoff cases run as
Rust server unit tests in `connection_handoff.rs` (`connection::handoff_tests`).
They retain the original real TCP accepts, Unix datagram queue saturation, callback
counts and counter/descriptor assertions. Descriptor-reclamation assertions run in
isolated test processes so another parallel test cannot reuse the just-closed fd.
The notification carries an fd key; a mutex-protected pending table owns the socket
until its reactor takes it or shutdown discards it. No pointer is serialized.

| Upstream fixture/test | Rust test |
| --- | --- |
| `ConnectionHandoff.accept_handoff_is_unpublished_until_the_owner_adopts_it` | same name |
| `ConnectionHandoff.failed_accept_send_releases_the_unpublished_socket` | same name |
| `ConnectionHandoff.kernel_queued_handoff_survives_the_sender_scope` | same name |
| `ConnectionHandoff.discarded_unsent_handoff_closes_without_a_close_callback` | same name |
| `ConnectionHandoff.unread_kernel_handoff_is_reclaimed_during_shutdown` | same name |
| `ConnectionHandoff.process_factory_accounts_once_and_worker_consumes_once` | same name |
| `ConnectionHandoff.process_factory_discard_keeps_the_session_and_does_not_count_a_dispatch` | same name |
| `ConnectionHandoff.process_factory_rolls_back_accounting_when_pipe_write_fails` | same name |
| `ConnectionHandoff.process_factory_does_not_count_connect_certificate_payloads` | same name |
| `ConnectionState.connect_callback_is_claimed_once_and_late_events_are_discarded` | same name |
| `ConnectionState.close_command_retry_cannot_reenable_connect_delivery` | same name; the session-tagged connect claim records that close has ruled out delivery, independently of the close callback claim |
| `ConnectionState.published_abort_counts_only_as_a_close` | same name |

Additional cases reject adoption after shutdown starts, fail TLS setup before
publication, and balance a failed connect notification with one published close.
The original `tests/swoole_server/ssl/dtls_reactor_owner.phpt` exercises reactor
ownership with multiple reactors; run it through the official runner using an
`inventory.py` manifest for the `swoole_server` family. The original
`tests/swoole_server/accept_reactor_owner.phpt` is RACY (its close count races the
deferred onClose, #6012); its companion,
`tests/modules/integration/companion.py --case accept_reactor_owner`, runs it with
that count synchronized.
