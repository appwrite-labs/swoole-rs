# HTTP tests

The HTTP server fixtures call corebase's `microtime` directly; the clock reads,
health checks and elapsed-time assertions are unchanged.

The HTTP module is `crates/http`; its exports' contracts are their doc comments.

Rust unit tests:

```sh
cargo test --locked -p swoole-rs-http
cargo clippy --locked -p swoole-rs-http --all-targets -- -D warnings
```

## Differential tests against the pinned bodies

`proxy.rs` (the `proxy` test of `swoole-rs-http`) runs the former `proxy_gate.cc`
and `dispatch_gate.cc` cases against the pinned `HttpProxy` (`http_proxy` in crates/oracle).
`locale.rs` and `rewrite.rs` (the `locale` and `rewrite` tests of `swoole-rs-http`,
in the `http-unit` phase) are the former native gates `locale_gate.cc` and
`rewrite_gate.cc`: the same inputs against the same pinned (v6.2.5) bodies, which
`crates/oracle` compiles unchanged (`http_locale`, `http_rewrite`). One Rust test per
block of checks, each C export the gate called replaced by the safe function that was
its body. The exports, their headers (`swoole_rs_http.h`, `swoole_rs_http_context.h`)
and the gates' scripts are gone.

| `locale_gate.cc` checks, per available locale | Rust test (`locale.rs`) | Export → function |
| --- | --- | --- |
| Every byte pair as URL and location against pinned `swoole_str_istarts_with` | `location` | `swr_v1_http_static_location` → `location_match` |
| Each method name under 256 `tolower` masks against pinned `get_method` | `methods` | `swr_v1_http_method_string`, `swr_v1_http_method` → `method_string`, `method` |
| `filename` under 256 `toupper` masks against pinned `swoole_strcaseeq` | `filename` | `swr_v1_http_multipart_filename` → `multipart_filename` |
| Every byte at every position of `boundary=` against pinned `parse_multipart_boundary` | `boundaries` | `swr_v1_http_boundary` → `boundary` |
| Every byte at every position of `content-disposition` against pinned `swoole_strcaseeq` | `disposition` | `swr_v1_http_multipart_disposition` → `multipart_disposition` |

The locales are `C`, `C.UTF-8`, `en_US.ISO8859-1`, `tr_TR.ISO8859-9` and `tr_TR.UTF-8`.
One the host lacks is reported on stderr as unsupported, not passed, and a host with
none fails. The process locale is global, so the tests take turns.

| `rewrite_gate.cc` checks | Rust test (`rewrite.rs`) | Export → function |
| --- | --- | --- |
| 20 URLs under each of the rule sets | `rule_table` | `swr_v1_server_static_rewrite_add`, `swr_v1_server_static_rewrite`, `swr_v2_http_context_new`, `swr_v2_http_context_text` → `RewriteRules::add`, `HttpStaticContext::rewrite`, `new`, `text` |
| 2048 random URLs under random prefix rules (`std::mt19937(34129)`) | `random_prefix_rules` | as above |
| 15000 random regex rules (`std::mt19937(7349)`), every mismatch listed | `regex_sweep` | as above |
| A server without rules returns before reading its handler | `no_rules_short_circuit` | the pinned side only, as in the gate |

Each case compares whether a rule applied, the URL, the original URL and the number of
publications. The draws are `std::mt19937`'s own (`swr_oracle_mt19937`). The Rust dialect
is libstdc++'s `std::regex`, so `rewrite.rs` is compiled on Linux only, where the oracle
links libstdc++; it runs on a thread with the gate's 8 MiB main stack. The gate went
through the server's two rewrite exports, which only passed their arguments to
`RewriteRules::add` and `HttpStaticContext::rewrite` and went with it; the tests call those. The gate ran
its C++ under ASan/UBSan; the tests don't.

The status, method, URL and boundary helpers are Rust, so `helpers.rs` (the `helpers`
test of `swoole-rs-http`) compares them with the pin's bodies (unchanged since v6.2.4)
instead. `get_method`, `get_method_string`, `get_status_message`, `url_encode`,
`parse_multipart_boundary` and the `list_of_status_code` array had facades under their
C++ symbols that no C or C++ linked; the tests call crates/http's `method`,
`method_string`, `status_message`, `url_encode`, `boundary` and `STATUS_CODES`, which
were their bodies. `boundary_outputs_untouched_on_a_miss` checked the facade's two
out-pointers, and three tests checked `get_status_message`'s C string backing (the
per-thread buffer unknown codes shared, and the writable array): they went with the
facades.
`url_decode`'s facade (`char *` and a length) had only the tests and the `http_url_decode`
fuzz target as callers; they call crates/http's `url_decode` over a slice. The facade
added the terminator upstream writes after the decoded bytes: `encode_decode_*` and
`url_decode_decodes_in_place` write it themselves to keep upstream's `ASSERT_STREQ`, the
fuzz target writes it before comparing whole buffers with upstream's, and
`helpers.rs`' `decode` no longer asserts it.

### Ported GoogleTests

Every TEST of `core-tests/src/server/http_server.cpp` is Rust, below, and the file is
no longer built (#1881).

`http_parser.cpp` and `multipart_parser.cpp` tested only the bundled third-party
parsers, so they left the lane (#1756) and with them `include/swoole_llhttp.h`.
Their ports, with the same inputs, callbacks and expected values and one Rust test per
TEST under the TEST's own name, drive crates/http's Rust parsers, which replaced
`thirdparty/llhttp` and `thirdparty/multipart_parser.c` (#2658; `cargo test -p
swoole-rs-http --test http_parser --test multipart_parser`).
`llhttp_differential.rs` runs generated, cut and paused inputs through both the
Rust llhttp and crates/oracle's unmodified C llhttp 9.3 and requires every result,
error position, reason, field and callback to match (`CASES` and `SEED` widen it).

| Upstream file | Rust test file | TESTs |
| --- | --- | --- |
| `http_parser.cpp` | `http_parser.rs` | `get_request`, `version`, `incomplete`, `method`, `websocket`, `http2`, `header_field_and_value`, `query_string`, `chunk`, `response`, `request_error_case` (54 protocols and reasons), `response_error_case` (22), `request_success_case` (72), `response_success_case` (45) |
| `multipart_parser.cpp` | `multipart_parser.rs` | `error_message`, `callback_error`, `header_field`, `fragmented_header`, `incomplete_header_value`, `malformed_header`, `data` (random part data from upstream's `base64_encode`, as `append_random_bytes(n, true)`) |

Multipart execution returns `Result<usize, ParseError>`: pauses retain their exact
consumed offsets, syntax failures carry `MultipartError`, and failed callbacks
record the v6.3 diagnostic `callback error`.

`swoole_llhttp_parser_execute` is reproduced in `http_parser.rs` (`Http::execute`).
The Rust llhttp entry points return `Result<(), i32>`: their error payload keeps
arbitrary callback codes, including pause/upgrade. Original parser and oracle
assertions convert back to the original integer at the test boundary. Finish
still succeeds for an already-failed parser and retains completion callback codes.

Four `http_server` TESTs drove a request through the `http_server::listen` SDK
(`src/wrapper/http.cc`), which nothing else used; the SDK left the build (#1672) and
the TESTs left `http_server.cpp`. Their Rust ports, in `http_server.rs` (included by
`crates/ports/src/read.rs`'s tests: `cargo test -p swoole-rs-ports http_server`), send
the same request through the server's HTTP reader under the same port settings, with
the request's effects running the multipart parser and real temp files. The
recorded requests come from `crates/oracle/upstream/core-tests/fuzz/cases`.

| Upstream TEST | Rust test | Same input | Assertions |
| --- | --- | --- | --- |
| `parser1` | `parser1` | `req1.bin`, default `package_max_length` | `form_data.size() == 3`; `200 OK` as no error response and the request dispatched whole |
| `parser2` | `parser2` | `req2.bin`, `package_max_length` 64 KiB, `upload_max_filesize` 1 MiB | `form_data.size() == 3`; `200 OK` as above; also that the upload streamed to disk is `test.jpg` |
| `upload` | `upload` | curl's chunked `-F file=@test.jpg` to `/upload?test=curl`, 2 MiB | `files.size() == 1`, `request_path` `/upload`, `query_string` `test=curl`; the server sends nothing itself |
| `max_request_size` | `max_request_size` | curl's `-F file=@test.jpg`, 128 KiB | `413 Request Entity Too Large`, the request never dispatched |
| `ignore_http1_request_trailers` (v6.2.5's `http_request_trailer.cpp`) | `ignore_http1_request_trailers` | its chunked POST with a `Content-Type`/`Cookie`/`X-Trailer` trailer section | `200 OK` as above, the request (trailers too) dispatched whole; `Content-Type` `text/plain`, `Cookie` `initial=yes`, no `X-Trailer` |

The PHP request parser's handling of the same trailers (`crates/phphttp`'s llhttp
callbacks skip fields under `F_TRAILING`) is checked by the pinned PHPTs
`swoole_http_server/request_trailer.phpt` and `create_request_trailer.phpt`.

The 11 TESTs that start no server call the helpers, the request-line reader and the
WebSocket codec directly. Their ports have the same inputs and expected values, the
helpers' in `helpers.rs` and the others beside the Rust each one calls:
`cargo test -p swoole-rs-http --test helpers` and `cargo test -p swoole-rs-http -p swoole-rs-ports --lib`.

| Upstream TEST | Rust test |
| --- | --- |
| `EncodeDecodeBasic`, `EncodeDecodeWithSpecialChars` | `helpers.rs`: `encode_decode_basic`, `encode_decode_with_special_chars` |
| `get_method`, `get_method_str`, `get_status_message`, `parse_multipart_boundary` | `helpers.rs`: `get_method_cases`, `get_method_str`, `get_status_message_cases`, `parse_multipart_boundary_cases` |
| `static_handler.cpp`: `queued_ranges_keep_the_opened_file_after_rename` | `crates/http/src/static_context/filesystem.rs`: same name |
| `static_handler.cpp`: all six `rewrite_*` cases | `crates/http/src/static_context/rewrite_tests.rs`: same names |
| `static_handler.cpp`: `set_filename_rejects_path_too_long`, `set_filename_accepts_path_with_room_for_null` | `crates/http/src/static_context/filesystem.rs`: same names |
| `static_handler.cpp`: `preconditions_and_if_range_share_validators` | `crates/server/src/static_handler/tests.rs`: same name |
| `static_handler.cpp`: `http_dates_are_utc_and_strict` | `crates/http/src/conditional.rs`: same name, with timezone comparisons in the server conditional gate |
| `static_handler.cpp`: `range_errors_discard_complete_and_partial_plans`, `range_boundaries_and_cost_limits` | `crates/http/src/static_context/range.rs`: same names |
| `has_expect_header`, `get_protocol`, `all_method`, `header_value_whitespace` | `crates/http/src/request.rs`: same names |
| `websocket_encode`, `websocket_compressed_control_frame` | `crates/ports/src/frame_api.rs`: same names (`print_frame` to a temp file instead of `/tmp/swoole.log`) |
| `http_server.cpp`: `duplicate_content_type`, `invalid_multipart_boundary` | `crates/http/src/request.rs`: same names |
| `http_server.cpp`: `upload_flush_failure` | `crates/http/src/multipart.rs`: same name (requires Linux /dev/full; closing consumes the writer) |
| `http_server.cpp`: `collect_upload_paths_without_metadata` | `multipart_parser.rs`: same name |
| `http_upload_provenance.cpp`: `reject_client_upload_marker`, `header_name_split_across_reads_is_assembled`, `overwritten_read_buffer_cannot_forge_upload_marker` | `crates/http/src/request.rs`: same names, over the multipart parser (#1938) |

The TESTs that start a server run in `server/` (the merge tier's `http-server-rust`
phase): a Rust case binary over the crates and system.py's static libswoole.a (the pin's thirdparty and native/'s Zend-free sources), built and run by
`tests/modules/hooks/system.py --package tests/modules/http/server`. `server/src/http1/case.rs`
builds the Servers upstream's `test_base_server`, `test_http_server` and `test_ssl_http`
built, over the same records as `http1.rs` (below); where upstream's lambdas captured
the case's function, the slot's fn reads it from a static the case set. The callbacks, cpp-httplib's WebSocket client
(the same upgrade request, frames from the hybrid's `websocket::encode`/`mask`/`decode`),
the curl runs and every assertion are in `server/src/main.rs`, one function per TEST
under its own name: `websocket_small`, `websocket_medium`, `websocket_big`,
`websocket_mask`, `node_websocket_client_1`, `node_websocket_client_2`, `sni`,
`client_ca`, `ssl`, `abort_connection`, `get_package_length`. The merge tier runs both Node.js clients with the pinned tree’s
`core-tests/js/package.json` dependencies. Each curl runs to completion before its log is read, where upstream slept a
second after starting it.

The HTTP and included framing fixtures use `OwnedString` for local buffers and
borrow the runtime's `StringBuffer` for thread buffers. The WebSocket header buffer
keeps its 32-byte capacity and original flags, payload and assertions.

The HTTP fixtures' timers use `add_owned` closures. One-shot callbacks take their
capture once; repeating and lifecycle callbacks receive the issued `Held` ID for
self-cancellation. Timer destruction releases captures. The fixtures no longer
copy `TimerNode`'s layout, cast callback data or resolve C++ timer symbols; their
callback actions, timeouts and assertions stay the same.

`abort_connection`'s Server builder also sets `SwooleG.max_sockets` (2) before
`set_max_connection(1)` and hands back the old value, which the case restores once the
server stops; the 16 `SyncClient`s are blocking `TcpStream` connects. In
`get_package_length` `case.rs` builds the port, runs `init_protocol` and makes the
fake connection socket and its `Connection` (session 2025); the case calls the hybrid's
`http_server::get_package_length(_size)` and `websocket::encode` itself, with upstream's
frames and expected values; its HTTP/2 frame is the bytes `http2::init_settings` and
`http2::pack_setting_frame` write, as a constant (crates/http2's tests cover that function).

The HTTP/1 TESTs that start a server are `server/src/http1.rs`, in the same binary and
phase: `SharedServer::new` and its drop (crates/server/src/server_object.rs)
make and delete the `Server`, and the cases set its callback slots with
`view::Server::set_callback` (each callback a Rust fn of its slot's signature), and its
configuration, tables, port configuration and static-handler sets through the Rust records
whose pointers head the `Server` and its `ListenPort`s, with those records' own types and
accessors. Upstream's fixtures, inputs and
expected values are kept; where they ran llhttp the handlers read the request line and
headers themselves. The client is a port of core-tests' cpp-httplib 0.7
(`server/src/client.rs`): a failed request is `None` where httplib returns `nullptr`.
An expectation in a server callback can't unwind through the server, so it is recorded
and the case fails on it once the server stops; in a process-mode worker it goes
unseen, as gtest's did.

| Fixture | TESTs |
| --- | --- |
| `test_base_server` (base mode, client in a thread) | `get`, `reset_connection`, `heartbeat_check_interval`, `idle_time`, `post`, `static_get`, `static_files`, `not_modify` |
| `test_proxy_server` (forked) | `proxy_file`, `proxy_response` |
| `test_http_server` (forked, or base mode for `chunked`) | `heartbeat`, `overflow`, `process`, `process1`, `redundant_callback`, `pause`, `bad_request`, `chunked`, `max_queued_bytes`, `dispatch_func_return_error_worker_id`, `http_range`, `http_range2` |
| none | `fail` |

`core-tests/src/server/buffer.cpp`'s one TEST, `server.send_buffer` (crates/server's send
buffer: a 16 MiB response to one packet, then a close), is `server/src/http1/server.rs`
in the same binary and phase, over the same records. Upstream's client thread waits on a
mutex its `onWorkerStart` unlocks; here `onWorkerStart` starts it, and its `SyncClient` is
a blocking `TcpStream`.

`core-tests/src/server/server.cpp`'s TESTs go in the same binary and phase, suite `server`,
one function per TEST under its own name (#2533). Its `schedule*` TESTs are
`server/src/http1/schedule.rs`: each creates a process-mode Server and calls crates/server's
`schedule_worker` under one dispatch mode, with the workers' status, `coroutine_num` or
`concurrency` and the fake connections' `uid` and `worker_id` set as upstream sets them.
Upstream's stack `network::Socket fake_sock{}` is `make_socket(fd)`, its `info` assigned by
the `Address::assign` body (crates/clients' `address::assign`).

| Upstream TEST | Dispatch mode |
| --- | --- |
| `schedule` | `DISPATCH_IDLE_WORKER`, all busy then four idle |
| `schedule_1` | `DISPATCH_ROUND` |
| `schedule_4` | `DISPATCH_IPMOD`: IPv4 and IPv6 connections and a UDP packet in `sw_tg_buffer()` |
| `schedule_5` | `DISPATCH_UIDMOD` |
| `schedule_8` | `DISPATCH_CO_CONN_LB`. While creating the server, reserve a table slot for synthetic descriptor 9999 even on hosts with a lower socket limit. |
| `schedule_9` | `DISPATCH_CO_REQ_LB` (`Worker::coroutine_num`) |
| `schedule_10` | `DISPATCH_CONCURRENT_LB` (`Worker::concurrency`) |

The TESTs that reload, kill and restart a started Server's workers are
`server/src/http1/lifecycle.rs` and `lifecycle/manager_reload.rs`. Upstream's lambdas are `extern "C"` callbacks in the Rust
slots, and what they captured is a static. `test::counter_*` is a shared anonymous mapping,
made before the server forks, as core-tests' main makes it from `sw_mem_pool()`. One more
slot in it counts failed expectations, so one in a forked worker fails the case too,
where gtest's parent never saw it. Upstream's
reload, kill and restart methods are corebase::process's `workers::entry` functions, and `add_worker`
is crates/server's.

| Upstream TEST | What it drives |
| --- | --- |
| `reload_all_workers`, `reload_all_workers2` | Task-only then full reload via the master, with coroutine tasks enabled and disabled. Checks the callback counts and the old and replacement PIDs of all four workers. |
| `reload_reaped_worker_task_only`, `reload_reaped_worker_sync` | A deferred SIGCHLD requests reload in the iteration that reaps the original worker. |
| `reload_task_during_worker_start`, `reload_from_manager_callbacks` | A task worker stops during startup; manager-start and after-reload callbacks request successive reloads. |
| `reload_workers_sequential`, `reload_async_detached_workers` | Three workers advance on reap or detach. Checks ordering across unrelated wakeups and that every detached PID is reaped. |
| `manager_signal_in_forked_child` | A child with inherited manager handlers terminates on SIGTERM. |
| `kill_user_workers`, `force_kill_all_workers`, `kill_user_workers1` | stopping a server whose user, task or event workers never return, with `max_wait_time` 1 |
| `create_task_worker_fail` | `create()` refusing coroutine task workers over a message queue (`SW_ERROR_WRONG_OPERATION`) |
| `reload_single_process`, `reload_no_task_worker` | `reload(true)` in a single-process base server (`SW_ERROR_OPERATION_NOT_SUPPORT`), and `reload(false)` with no task workers |
| `restart_worker_process` | `restart_worker_process` over a task worker registered under this pid |
| `reload_thread` | `MODE_THREAD` with task workers and a user worker that waits for `running` to clear: a client thread reloads every worker once `onManagerStart` unlocks it, a second `reload(true)` is refused (`SW_ERROR_OPERATION_NOT_SUPPORT`), and each core worker starts twice; its trace logging is left out |
| `reload_thread_2`, `reload_thread_3` | `MODE_THREAD`: the manager thread's 500 ms timer reloads every worker, and `onAfterReload` shuts down 500 ms later; `2` adds task workers and a user worker whose thread the manager respawns (its `lock` has no reader and is left out), `3` checks `reload(false)` is refused without task workers. Their `flags` are counters |
| `reload_all_from_worker_error`, `reload_tasks_from_worker_error` | a reload requested from `onWorkerError`, with upstream's five-second watchdog |
| `kill_worker_1` .. `kill_worker_6`, `worker_exit`, `shutdown_event` | `test_kill_worker` in base, process and thread mode, with and without `reload_async`, `onWorkerExit`, and an `SW_SERVER_EVENT_SHUTDOWN` packet between workers |
| `kill_self` | `test_kill_self`: a worker killing the worker that holds the connection |
| `clean_worker_1`, `clean_worker_2` | `test_clean_worker` in base and thread mode: a worker's `onConnect` defers `clean_worker_connections`, shuts the client's socket down and stops itself, so no `onReceive`, `onClose` or client receive, and three worker starts. The `AsyncClient` is crates/clients' client, made before the server forks and connected from `onStart`'s timer, as upstream's |
| `base`, `process`, `process_single_thread` | `test_base` and `test_process`: one request through each mode, the methods that must refuse (`shutdown` before start, `add_port` and `add_worker` after `create`, an unknown session, an unknown command), and the start, shutdown and manager callbacks |

The lock upstream's client thread waits on (a process-shared `Mutex`) is a slot in the shared
counter mapping, since `onStart` and `onWorkerStart` may run in a forked process, and a pipe
in `test_process`, whose forked worker 0 unlocks it.
Three upstream assertions have no code left to test, so the cases leave them out:

- `base`'s `Server::HOOK_WORKER_START` hook (`is_started()`), and `process`'s
  `counter[2] >= 2`, which `manager_alarm`'s `Server::HOOK_MANAGER_TIMER` hook counted:
  `Server::add_hook` and `manager_alarm` left the build (#1535).
- `process`'s `call_command_handler_in_master(9999, ...)`: its body is now part of
  `Server::command`, which looks the command up first, so nothing can call it with an
  unknown id.

`task_worker` follows final v6.3's inputs: one dispatched task and one completion.
The older port's extra decrement and zero-clamping assertion are absent from the
final pinned test. Counter snapshots and concurrent conservation are covered in
the server unit regressions under `tests/modules/ports/`.

`test_kill_worker` gives its server 50 ms to replace a worker before it
shuts down. It logs every fork, process exit and its own marks, with the thread's
schedstat, to a shared log (`server/src/http1/timeline.rs`) and prints the log when its
worker-start count fails. Under CPU contention, a process in the replacement chain can sit
runnable past that window. That happens in upstream's build as well as this one (#4046).

Where upstream sleeps a fixed time for another thread or process, a case instead waits for
the condition through `wait_for` (`server/src/http1.rs`). It checks the condition every interval
until a deadline, and prints the wait to the case's log when it outlasts upstream's sleep. On the
deadline it names the condition and returns false. It doesn't panic, since a client thread that
did would leave its server running until the case timeout. Upstream's assertion after it
then fails, unchanged:

| Case (upstream TEST) | Upstream | Here |
| --- | --- | --- |
| `no_idle_worker` | sends 1024 packets, sleeps 3 s | also a packet a millisecond until the master logs "No idle worker is available", up to 10 s: the reactor can take the burst in too few reads (arm64 Docker always does) |
| `no_idle_task_worker` | sends one packet, sleeps 3 s | also a packet a second until the master logs "No idle task worker is available", up to 10 s: the event worker can queue every task before a task worker is busy |
| `abort_worker` | c2 connects as soon as c1 reads EOF | c2 waits for the third worker start, up to 10 s: the manager retires the dead worker's sessions only before starting its replacement |
| `thread` | asserts `read_message` 1 ms after SIGIO, then shuts down | waits for `read_message` and for both pipe messages, up to 3 s each: the master's reactor and a starting worker can be scheduled later under load |

`reload_all_from_worker_error`'s and `reload_tasks_from_worker_error`'s waits, worker 0's wait for
`onManagerStart` and `onBeforeReload`'s three-second wait for the handlers, are upstream's own
loops and stay as upstream has them. So do the five-second reload watchdog and
`task_worker_3`'s manager timer, which are reactor timers, not waits.

`task_worker2` waits for the restarted task worker and the pipe-message receiver to
acknowledge completion. `task_worker4` sends one synchronous task and checks its
payload in both processes. Each case fails if its five-second manager timer fires.

`core-tests/src/server/server.cpp`'s task-worker TESTs are `server/src/http1/task.rs`, suite
`server`, in the same binary and phase, one function per TEST under its own name with the
same Servers, inputs and expected values: `task_worker`, `task_worker2`, `task_worker_3`,
`task_base`, `task_process`, `task_ipc_stream`, `task_worker3`, `task_worker4`,
`task_sync_multi_task`, `task_sync`, `task_ipc_queue_1` .. `task_ipc_queue_5`,
`no_idle_task_worker`, and the `#ifdef SW_THREAD` `thread` and `task_thread`. `Server::task` and both `task_sync`s are corebase::process's `Tasks`
over the server's task pool and the worker's notify pipe, lock and result slot (`tasks`,
as crates/phpserver's `task_state` lends them to `Swoole\Server`'s task methods); the other methods are the crates' functions under their
upstream symbols, and the inline ones (`send_pipe_message(id, data, len)`,
`get_task_result`, `get_worker_pid`) keep their bodies. `test::counter_*` is a shared
mapping the forked processes inherit, as core-tests' memory-pool counters are, and an
expectation in a callback records its failure there, so here one in a forked worker fails
the case too. `no_idle_task_worker`'s client waits on a shared flag its `onWorkerStart`
sets, where upstream's waited on a process-shared mutex it unlocked. Where upstream sleeps 3 s after its 1024 tasks, its client sends another packet each second until the warning is logged, for up to 10 s: the event worker can queue all 1024 before a task worker marks itself busy (arm64 timing, #2834). And `thread`'s and
`task_thread`'s on one `onStart` sets. `task_ipc_queue_5`, `thread` and `task_thread` run in
thread mode (see the MODE_THREAD TESTs below). `thread` reads the event pool's
`read_message` after the task pool, where crates/server lays it out, and leaves out its
trace logging.

`core-tests/src/server/server.cpp`'s TLS TESTs that start a server are
`server/src/http1/server_ssl.rs`, in the same binary and phase, one function per TEST
under its own name: `ssl`, `ssl_error`, `ssl_write`, `dtls`, `dtls2`, `ssl_client_cert_1`
(base mode), `ssl_client_cert_2` (process) and `ssl_client_cert_3` (thread), with upstream's
modes, certificates, packets and expected values. `server.ssl_matches_wildcard_name`
starts no server and is a crates/ports unit test (tests/modules/ports/README.md).

- `SyncClient` is crates/clients' `network::Client` through its `swr_v1_clients_*` exports,
  with `SyncClient`'s `connected`/`created` bookkeeping; `get_client()->set_ssl_cert_file`
  writes the client's `SSLContext` slot as the setter does.
- The `Mutex(true)` the client thread waits on and `onWorkerStart` unlocks is a socket
  pair, and `test::counter_*`'s counter is `sw_shm_malloc` memory, as upstream's is: in
  process mode the worker is another process. `EXPECT`s are recorded in that memory too,
  so unlike the cases above a process-mode worker's failure fails the case.
- An `ASSERT` in the client thread fails the case and signals the master down, where
  upstream's returned from the thread and left the server running.
- `ssl` checks the certificate against `127.0.0.1` and `localhost`. The plaintext
  client expects EOF or a TCP reset, optionally preceded by one fatal TLS alert.
- `ssl_write`'s 4 MiB of random bytes (`append_random_bytes`) are read from `/dev/urandom`.
- `ssl_client_cert`'s `test::dump_cert_info` prints the certificate's subject and issuer
  entries and the subject's one-line form; its validity and public-key lines, which the
  `organizationName: swoole` search can't match, are left out.
- `dtls2` reaps its forked client, which must exit 0.

`core-tests/src/server/server.cpp`'s connection and configuration TESTs (#2536) are
`server/src/http1/server_config.rs`, in the same binary, phase and records, under the
`server` suite with upstream's names. `server.protocols` needs only its port, so it is
crates/ports' `methods::tests::server_protocols` (tests/modules/ports/README.md).

| Upstream TEST | Rust case | Notes |
| --- | --- | --- |
| `max_connection`, `min_connection` | same names | `SwooleG.max_sockets` is read and set through the `SwooleG` symbol, whose first member it is |
| `worker_num`, `reactor_num_large` | same names | Explicit worker and reactor limits use `cpu_num_for_limits()`. |
| `reactor_num_base`, `reactor_num_large2`, `reactor_num_zero` | same names | `SW_CPU_NUM` is `swr_v1_core_cpu_num()`, which `swoole_init` sets |
| `startup_error` | same name | its `new` Server leaks, as upstream's |
| `protocols` | crates/ports `methods::tests::server_protocols` | |
| `sendwait`, `forward_message`, `pause_and_resume`, `max_queued_bytes` | same names (`server_conn.rs`) | the client thread starts before `serv.start()`, as upstream's |
| `system` | same name | its listening socket takes a port the kernel picks, where upstream's took `get_random_port()` |
| `no_idle_worker`, `overflow_1` .. `overflow_4`, `max_request_1`, `max_request_2`, `watermark` | same names | the client thread starts in `onStart`, as upstream's; `no_idle_worker`'s client keeps sending a packet each millisecond after upstream's 1024, until the warning is logged (for up to 10 s), where upstream sleeps 3 s, since the reactor can take the burst in too few reads (arm64 timing, #2834) |
| `discard_data` | same name | The worker waits up to 1 s after closing for the reactor to retire the session. The client waits up to 5 s for the warning in this master's log before stopping the server (#6171). |
| `udp_packet` | same name | the server socket `sendto` answers on is `req->info.server_fd`, which `get_server_socket` looks up; the forked client's assertions fail the case |
| `pipe_message`, `reopen_log` | same names | |
| `reopen_log2` | same name | `signal_handler_reopen_logger` has no entry of its own in the crates; `master_signal_handler(SIGWINCH)` runs its body |
| `command_1`, `command_2` | same names | `add_command` and `command` are crates/server's `swr_v1_server_add_command` and `swr_v1_server_command` |
| `abnormal_pipeline_data` | same name | `send_fn` writes its datagram to worker 0's `pipe_master` (from `view::Server::worker(0)`), retrying while the pipe is full, as `send_sync` does |
| `base_event_worker_pool_cleanup` | same name | the pool's `map_` (pid to worker) is its `registry` in corebase::process |
| `abort_worker`, `reactor_thread_pipe_writable`, `send_timeout` | same names | `get_session(i)` reads the shared session list; `move_packet()` is `RecvData::take_packet`, as the receive callback owns its chunked packet; `conn->socket->recv_timer` is the socket record's, a timer held by id that `swoole_timer_del` becomes `del_id` of; `abort_worker`'s c2 waits (up to 10 s) for the third `onWorkerStart`, the replacement's, because the manager retires the dead worker's sessions only after reaping it, so upstream's c2 can reach `onReceive` first (arm64 timing, #2834) |
| `heartbeat_check_1` .. `heartbeat_check_4`, `close_1` .. `close_8`, `eof_check` | same names | the `AsyncClient` is a blocking client in a thread of the process whose reactor upstream's ran in, with the same callbacks in order (`connected`, `on_connect` or `on_error`, `on_receive` per read, `on_close`); its `flags` are shared counters, since the server's callbacks may run in a worker |

The `max_request_1` and `max_request_2` clients wait for each packet's receive
callback through a process-shared counter before sending another. TCP may combine
writes when the reader is delayed; the request limit counts callbacks, so a 1 ms
sleep alone does not establish 128 requests. The eight connections, packet bytes,
128-write limit, original sleeps and `WorkerStart >= 8` assertion stay unchanged.
A missing receive fails after a bounded wait instead of waiting indefinitely.

The MODE_THREAD TESTs (`max_request_2`, `heartbeat_check_3`, `close_3`, `close_7`,
`task_ipc_queue_5`, `thread`, `task_thread`, `reload_thread*`, `kill_worker_3`,
`kill_worker_6`, `clean_worker_2`, `ssl_client_cert_3`) need upstream's `enable_thread` build (`SW_THREAD`),
which core-tests always use. This binary is one too: it turns on corebase::process's `thread`
feature, so each thread has its own `SwooleWG` (worker id, type and pid), as
`SW_THREAD_LOCAL` gives upstream. Its `main` sets `swoole_rs_server::THREAD_SUPPORTED`, as
the extension's MINIT does under ZTS. Without the feature, the master and worker threads
shared one record and overwrote each other's worker type (#2636).

`server_conn.rs` keeps core-tests' shared counters (`test::counter_*`) and the
process-shared `Mutex(true)` its clients wait on in anonymous shared memory mapped
before the server forks; the mutex is a flag a worker sets and the client takes. An
expectation in a server callback is recorded there too, so the case fails on it once
the server stops, from whichever process it failed in (gtest's went unseen in a forked
worker). `SyncClient` is a blocking `TcpStream`: `send` writes it all, `recv` is one read.

The SDK's own response writer (`Context::end`, whose `TEST_STR` body curl printed in
`upload`) went with it; responses on the production path are `Swoole\Http\Response`'s,
covered by the PHPTs.

## PHP checks

`test_smuggling.py` (`http-smuggling`) sends HTTP/1 framing ambiguities to a whole
`Swoole\Http\Server` (`smuggling.php`) on each engine, one byte stream per fresh
connection: conflicting and malformed `Content-Length`, `Transfer-Encoding` variants,
CL.TE/TE.CL/TE.TE desyncs, bare `\n` and `\r`, chunk-size, extension and trailer
edge cases, oversized and malformed headers and request lines, and requests
pipelined behind an error. Every response's status line, `Connection` header and
body (the handler echoes the method, URI, headers and body it received) and whether
the server closed the connection must equal the first engine's:

```sh
python3 -m pytest tests/modules/http/test_smuggling.py \
  --engine upstream=target/upstream/src/modules/swoole.so --engine cargo=target/ext/swoole.so
```

A connection is read until the server closes it or sends nothing for a second; the
cases run 32 at a time, so the phase takes about five seconds.

`test_abuse.py` (`http-abuse`, Cargo build only, Linux) sends resource abuse to a whole
server at default limits (`abuse.php`, HTTP/1, h2c and WebSocket on one port), one fresh
server per case: slowloris, header count, gzip and permessage-deflate bombs, tiny WebSocket
fragments, HPACK dynamic-table references, HTTP/2 stream floods (open and rapid reset) and
a peer that never sends WINDOW_UPDATE. A case passes when the server's peak RSS grows by
under 32 MiB, the connection is answered or closed within the case's bound, and the server
still serves. The bounds come from today's limits (`package_max_length`, the 64 KiB header
limit, `send_timeout`, `http_header_timeout`), not from another engine (#5707). A case whose protection hasn't
landed is `xfail(strict=True)` naming the issue it waits on, so the fix must remove it.

The same lane also runs four TCP non-reader cases (`nonreader.php`, #5960): HTTP/1
and h2c, each in BASE and PROCESS mode. A streamed 64 MiB response reuses a 64 KiB
chunk; the client grants 128 MiB of HTTP/2 stream and connection credit but reads
no TCP bytes until the server retires the session. Small kernel buffers and an
observed output queue above 64 KiB prove transport backpressure. The fixture sets
a 4 MiB connection budget, a 256 KiB socket queue threshold, a 0.5-second send
timeout and a 1-second idle timeout. Within 3 seconds the writer must fail, the
session must retire, its queue must empty and exactly one close callback must run.
Peak RSS growth across the whole server process group must stay below the existing
32 MiB bound, measured after warming the response path and settling idle RSS.
A fresh request must succeed with the original worker, process group, connection
count and coroutine count. These cases have no sanitizer exclusion; the suite's
Linux-only `/proc` requirement still applies.

`test_header_reentry.py` (`http-header-reentry`, Cargo build only) sends responses
from `header_reentry.php`. In each one, a header or trailer value's `__toString`
replaces or writes into `$response->header` (or `->trailer`, or a nested
header array) while the response is being built. Each response must carry the
headers as they were when sending began, and the server must answer the next
request (#3263). The fixture also speaks h2c for the HTTP/2 module's
`test_header_reentry.py`.
The request metadata case replaces `server` between partial parses, keeps a copy,
and checks that completing the headers adds the fields in order without changing
the copy, including when the replacement was the immutable empty array.
The method cases mutate one request’s method string and verify that saved copies,
existing requests and subsequent requests keep their original method names.

The merge tier's `api-surface` phase (`tools/capability_inventory.py
--require-same-api`) compares every Swoole class's reflected metadata,
including parameter and property defaults, against upstream.

### Original PHPTs

Upstream PHPTs for this module run in the merge tier's PHPT gate (the `phpt-*` jobs), which runs every pinned PHPT on upstream and the Cargo build. To attribute a gate regression to this module, see *Attributing a regression* in [corpus/upstream/README.md](../../../corpus/upstream/README.md).

## Known failures

- `If_Modified_Since.phpt` fails on macOS for native and hybrid (200 instead of
  304), consistent with a libc calendar offset difference.
- Full originals also fail or are unsupported for reasons outside Rust: the
  runner's unsupported custom `EXPECTF_85` section, missing
  `ip` executable (`server_addr`), `bug_2444` (needs MySQL), `tmp-content-type`
  (needs Composer Guzzle), coroutine `close_socket` (needs external HTTPS), and
  timeouts in `sendfile_client_reset`/issue 2360 (the original can stall waiting
  for more than 2 MiB from a randomly smaller file).
- Mixed Rust/native ASan linking fails on macOS.

The v6.3.0 `http_proxy.parse_response` case maps to `proxy::tests::parse_response` in
`crates/http/src/proxy.rs`. It checks the three parser outcomes and the exact length
of the header when tunnel data arrives in the same read.

The v6.3.0 `core-tests/src/protocol/http.cpp` suite `http_url` maps to
same-named Rust tests in `helpers.rs` for the seven byte and boundary cases,
and in `url_length.rs` for `impossible_lengths_fail_before_reading_input`.
The native-only `allocation_failure_returns_null` has no Rust allocation site:
the caller supplies the output slice. The separate caller-owned storage and
short-buffer tests exercise that interface. The randomized codec comparison
runs both directions against the compiled v6.3.0 upstream bodies.
