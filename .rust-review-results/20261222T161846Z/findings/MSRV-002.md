---
id: MSRV-002
bug_class: msrv-mismatch
title: Declared rust-version 1.88 is older than sysinfo, aes, and uuid requirements
location: Cargo.toml:25
function: (file-level)
confidence: High
worker: worker-18
merged_into: MSRV-001
---

## Description
The workspace advertises `rust-version = "1.88"`. Resolved crates in the lockfile require newer compilers:

- `sysinfo` 0.40.1 (`shellzip-gui` disk listing) declares `rust-version = "1.95"`.
- `aes` 0.9.4 (via `zip` 8.6.0 AES, used by `shellzip-core`) declares `rust-version = "1.89"`.
- `uuid` 1.29.1 (via `velopack` / GUI Linux stack) declares `rust-version = "1.89.0"`.

`zip` 8.6.0 itself requires 1.88, which matches the declared floor, but the GUI and AES paths do not. `rust-toolchain.toml` uses floating `stable`, so day-to-day builds succeed on 1.99 while the documented MSRV cannot compile the current GUI/core graph.

## Code
```25:25:Cargo.toml
rust-version = "1.88"
```

```22:22:crates/shellzip-gui/Cargo.toml
sysinfo = { version = "0.40.1", default-features = false, features = ["disk"] }
```

```23:28:crates/shellzip-core/Cargo.toml
zip = { version = "8", default-features = false, features = [
    "deflate-flate2-zlib-rs",
    "zstd",
    "time",
    "aes-crypto",
] }
```

## Data flow
N/A — file-level finding (no attacker-controlled data flow)

## Reachability trace
N/A — file-level finding (no attacker-controlled data flow)

## Impact
Anyone following README/BUILDING.md and installing Rust 1.88 cannot build the documented feature set: `shellzip-gui` pulls `sysinfo` 0.40.1 (MSRV 1.95), and default `shellzip-core` ZIP AES pulls `aes` 0.9.4 (MSRV 1.89). The published MSRV is wrong, so security rebuilds and distro packaging can fail or silently require a newer compiler than advertised.

## Mitigations checked
- Registry manifests: `sysinfo-0.40.1` rust-version 1.95; `aes-0.9.4` rust-version 1.89; `uuid-1.29.1` rust-version 1.89.0; `zip-8.6.0` rust-version 1.88.
- `cargo tree -p shellzip-gui -i sysinfo@0.40.1` shows a direct GUI dependency.
- `cargo tree -p shellzip-core --features rar,sevenz-codecs,sevenz-parallel -i aes@0.9.4` shows `aes 0.9.4 -> zip 8.6.0 -> shellzip-core`.
- `zesven` still uses `sysinfo` 0.32.1 (rust-version 1.74); that older copy does not lower the GUI requirement.
- Language use (`as_chunks`, let-chains, `std::io::pipe`) is compatible with 1.88; the mismatch is dependency MSRV versus the declared workspace value.
- Members currently do not inherit rust-version at all (MSRV-001), so Cargo does not even check 1.88.

## Recommendation
Raise `[workspace.package] rust-version` to at least 1.95 (the `sysinfo` 0.40.1 floor), inherit it in every member, and add a CI job that builds with that toolchain. Alternatively pin `sysinfo` / `aes` / `uuid` to versions whose rust-version is ≤ the intended MSRV.
