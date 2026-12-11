# CRC32

The CRC32 crate computes reflected IEEE CRC32 with a compile-time slicing-by-eight
table and explicit little-endian loads. The Rust server calls `crc32` directly
from `DgramPacket::sender` in `crates/server/src/reactor_entry.rs`. For UDP6 it hashes the sender's
16-byte IPv6 address. For Unix datagrams it hashes the peer name.

## Differential

```sh
cargo test -p swoole-rs-crc32
```

`crates/crc32/tests/upstream.rs` compares `crc32` with the pinned
`src/core/crc32.cc` (vendored unchanged in `crates/oracle/upstream/`, symbol
renamed) on the empty input, every one- and two-byte input, every length up to
64 and proptest input up to 4 KiB, each at seven unaligned offsets. The
original `TEST(hash, crc32)` from `core-tests/src/core/hash.cpp` is ported there
as `hash_crc32`, with the same input and expected value.

## Consumers

`consumer.py --extension EXTENSION --manifest IDENTITY --output REPORT` starts a
real Swoole UDP6 server in process mode (`consumer.php`) and checks that 56
binary messages from eight clients reach the independently computed CRC32
worker, and that eight empty datagrams get no callback.

The `crc32-consumers-*` gates run this check. For a native v6.3.0 reference
identity the expected checksum uses 28 bytes of IPv6 text and padding. Cargo
and native v6.3.1 use the packed address.
