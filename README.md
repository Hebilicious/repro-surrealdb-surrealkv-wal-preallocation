# Reproduction: `surrealdb-kvs-surrealkv` hardcodes `with_wal_preallocation(true)`

Minimal reproduction for `surrealdb-kvs-surrealkv` 4.1.2 (`surrealkv` 1.4.0).

## Problem

In `surrealdb/kvs-surrealkv/src/lib.rs`, `Datastore::new` calls `.with_wal_preallocation(true)` directly. `SurrealKvConfig` has no `wal_preallocation` setting, so operators cannot turn WAL preallocation off through a `surrealkv://` URI parameter (`?wal_preallocation=false`) or through `SURREAL_SURREALKV_WAL_PREALLOCATION=false`.

When `wal_preallocation` is enabled:

1. `surrealkv` 1.4.0 preallocates 32 MiB of zeros ahead of the WAL end in 1 MiB chunks (`PreallocFile::zeros`).
2. On Linux 6.18 with XFS, each subsequent `fdatasync()` flushes a 1 MiB page-cache folio per commit instead of ~5.5 KiB, causing ~655x block-I/O write amplification (185.6 MB/day measured for 284 KB/day logical writes on ARM64 Raspberry Pi 5).
3. After a clean shutdown trims the WAL segment, the next open and commit writes another 32 MiB of zeros.

## Run the reproduction

Requires Rust (edition 2024). No running server is necessary.

```sh
cargo run
```

The program loads `SurrealKvConfig` with `surrealkv_wal_preallocation=false`, opens a temporary `Datastore`, commits one 2-byte key-value entry, and checks the active WAL file length before shutdown.

### Actual result

`cargo run` exits `1`:

```text
Active WAL file size with wal_preallocation=false: 33587200 bytes
FAIL: WAL segment was still preallocated (33587200 bytes >= 1 MiB) despite wal_preallocation=false
```

### Expected result

`surrealdb-kvs-surrealkv` reads `surrealkv_wal_preallocation` (default `true`) and passes it to `Options::with_wal_preallocation(config.wal_preallocation)`. With `wal_preallocation=false`, the active WAL segment stays under 64 KiB for a single small commit.

## Fix

- Upstream issue: https://github.com/surrealdb/surrealdb/issues/7790
- Upstream PR: https://github.com/surrealdb/surrealdb/pull/7791
- Fork issue: https://github.com/Hebilicious/surrealdb/issues/1
- Fork PR: https://github.com/Hebilicious/surrealdb/pull/2
