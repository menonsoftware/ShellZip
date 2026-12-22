---
id: TOCTOU-006
bug_class: toctou
title: stdin tar spool creates a predictable temp file with File::create
location: crates/shellzip-core/src/ops.rs:880
function: spool_stdin
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "spool_stdin File::create of temp_dir/szip-stdin-{pid}-{nanos}.bin follows a planted symlink in world-writable temp."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local /tmp planting turns szip a --stdin into a write through to a victim-writable file."
---

## Description
Packing tar from stdin copies the stream to `temp_dir()/szip-stdin-{pid}-{nanos}.bin` with `File::create`. The name is predictable from PID and a nanosecond clock. `File::create` follows a symlink. A local attacker can plant that path in the world-writable temp directory; `szip a archive.tar --stdin` then writes stdin bytes through the link.

## Code
```rust
    let path = std::env::temp_dir().join(format!(
        "szip-stdin-{}-{}.bin",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    let mut file =
        File::create(&path).map_err(|err| Error::io(format!("create {}", path.display()), err))?;
```

## Data flow
- **Source:** Temp directory; stdin payload
- **Sink:** `File::create(&path)` (`crates/shellzip-core/src/ops.rs:880-881`)
- **Validation:** None on the temp path. PID is observable. Nanoseconds narrow the window but are not a secret against a local attacker who can watch process start.

## Reachability trace
`szip a archive.tar --stdin` -> `add_stdin` -> `spool_stdin` -> `File::create`

## Impact
Write of attacker-influenced stdin bytes through a planted symlink to a victim-writable file. The spool is later read back and packed, so a swapped file can also change archive contents.

## Mitigations checked
- `Drop` for `Spooled` removes the path; cleanup does not prevent the initial follow.
- No `tempfile` crate usage here, even though tests use `tempfile`.
- No `create_new`.

## Recommendation
Use `tempfile::NamedTempFile` or `OpenOptions::create_new(true)` in a private directory. Do not `File::create` a predictable name under `temp_dir()`.
