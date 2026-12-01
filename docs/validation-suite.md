# Validation

These checks run in addition to the corpus applications and original upstream
PHPTs (see [corpus](../corpus/README.md)). `EXT` is a path to a built
`swoole.so`. `tools/dev.py integrate` runs the registered ones (see
[development](development.md)).

| Check | Command |
| --- | --- |
| Buffer backpressure/lifecycle | `python3 tests/modules/buffer/lifecycle.py --engine upstream=EXT --engine cargo=EXT`, or corpus project `11-buffer-lifecycle` |
| Original upstream PHPTs | `python3 corpus/upstream/run.py --engine NAME=EXT --require-all` |
| HTTP/1 framing ambiguities (smuggling corpus) | `python3 -m pytest tests/modules/http/test_smuggling.py --engine upstream=EXT --engine cargo=EXT` |
| HTTP/1, h2c and WebSocket resource abuse (bounded RSS and time per connection) | `python3 -m pytest tests/modules/http/test_abuse.py --engine cargo=EXT` |
| Fuzz allocation bounds (decode targets) | `cargo test --manifest-path fuzz/Cargo.toml`, and every `cargo fuzz run` of a decode target |
| PHP-API differential fuzzing | `python3 tests/differential/fuzz.py --engine upstream=EXT --engine cargo=EXT --seed S --programs N --cases tests/differential/cases --keep DIR` |
| WebSocket raw transport | `python3 -m pytest tests/modules/websocket/test_close.py --engine upstream=EXT --engine cargo=EXT` |
| WebSocket invalid-frame policy | `python3 -m pytest tests/modules/websocket/test_invalid.py --engine upstream=EXT --engine cargo=EXT` |
| Autobahn RFC suite | `python3 tests/modules/websocket/autobahn.py --engine upstream=EXT --engine cargo=EXT` |
| h2spec (HTTP/2) | `python3 tests/modules/http2/h2spec.py --engine upstream=EXT --engine cargo=EXT` |
| Timer fork / bailout | `python3 -m pytest tests/modules/timer --engine upstream=EXT --engine cargo=EXT` |
| Pinned Hyperf skeleton | `python3 corpus/thirdparty/hyperf.py --prepare`, then corpus project `12-hyperf-skeleton` ([scope](../corpus/thirdparty/README.md)) |

Run the pytest commands from the checkout root. In a worktree nested inside
another checkout (`.claude/worktrees/<name>`), an absolute `--php` or `--engine`
path outside the worktree makes pytest take the enclosing checkout as its
rootdir; `tests/conftest.py` then stops with the command to use, which adds
`-c "$PWD/pytest.ini" --rootdir "$PWD"`. `tools/dev.py` always passes both.

Tests run in isolated process groups on ephemeral ports. Fixed-port PHPTs and
the Hyperf app run serially. Application tests do not fetch dependencies;
`--prepare` does that explicitly.

## Autobahn

The suite is pinned by image digest in `autobahn.py`, which pulls it. The
default profile is a bounded subset; `--cases` replaces it, `--full` runs all
517 cases and `--host` overrides `host.docker.internal`. The first engine is the
control: the run fails when a case does worse on another engine in `behavior`
or `behaviorClose` (`OK`, then `NON-STRICT`, then `INFORMATIONAL`, then anything
else), or when results are missing. Strict passes (both `OK`) are counted. The
merge tier's `autobahn` job runs the default profile on upstream and the Cargo
build; `conformance.yml` runs the full suite on them nightly.

## Conformance baselines

Upstream is not the only control: each suite checks in the cases the Cargo build
passes strictly, one per line, and a run fails when a listed case that ran no
longer passes, whatever upstream does. `tests/modules/websocket/autobahn.baseline`
lists Autobahn cases with both fields `OK` (a bounded run checks the ones it ran);
`tests/modules/http2/h2spec.baseline` lists h2spec cases as `MODE CASE`, strict
cases included, for h2c and TLS. Each run prints passes its baseline lacks: add
them to raise it. Moving a baseline down needs `needs:decision`: the PR tier's
`tooling` job fails a PR that removes a case line unless it carries that label
(re-run the job after adding it). The merge tier runs h2spec, and the PR tier
does when a PR touches HTTP/2 code or the runner.

## Fuzz allocation bounds

The decode targets in `fuzz/` (`ws_inflate`, `http_inflate`, `http_decompress`,
`http2_hpack`, `http2_frame`, `resp_*`, `framing_*`, `http_multipart`, `http_chunked`)
run through `fuzz/src/bound.rs`: a counting global allocator records the most Rust
holds live while a target runs on one input, and the target fails when that passes
`k` bytes per input byte plus `c`, set per target. A cap a target hands its decoder
(an inflate output limit, HPACK's decoded-string limit) is part of its bound. Only
Rust's allocations are counted; C libraries (zlib, Brotli, zstd, nghttp2) and the
oracle's C++ are left to libFuzzer's RSS limit. The bounds run wherever the fuzz
targets do:

- the PR tier's `required` job: "Check fuzz harness" builds them, and "Test fuzz
  harness" replays each decode target's `fuzz/seeds` against its bound
  (`bound::tests::seeds_stay_bounded`);
- ClusterFuzzLite on PRs (`cflite_pr.yml`, two minutes of the targets a change
  reaches) and nightly (`cflite_batch.yml`, an hour across every target, then a prune);
- a local `cargo +nightly fuzz run` (`fuzz/README.md`).
