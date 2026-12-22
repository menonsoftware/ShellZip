---
id: TOCTOU-007
bug_class: toctou
title: 7z input spool creates a predictable temp file with File::create
location: crates/shellzip-core/src/archiver/sevenz/mod.rs:348
function: spool
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "7z spool File::create of predictable temp_dir/szip-7z-{pid}-{nanos}.bin follows a planted symlink."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local temp planting redirects 7z spool writes to a victim-writable file."
---

## Description
7z packing that must spool a non-seekable source writes `temp_dir()/szip-7z-{pid}-{nanos}.bin` with `File::create`. Same pattern as the stdin spool: predictable name, symlink-following create, world-writable temp directory.

## Code
```rust
    let path = std::env::temp_dir().join(format!(
        "szip-7z-{}-{}.bin",
        std::process::id(),
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0)
    ));
    let mut file =
        File::create(&path).map_err(|err| Error::io(format!("create {}", path.display()), err))?;
```

## Data flow
- **Source:** Temp directory; 7z member or stdin-like source being spooled
- **Sink:** `File::create(&path)` (`crates/shellzip-core/src/archiver/sevenz/mod.rs:347-348`)
- **Validation:** None on the temp path.

## Reachability trace
7z add of a non-seekable source -> `spool` -> `File::create`

## Impact
Planted symlink in temp turns 7z spool into a write through to a victim-writable file. A swapped spool can also change what is packed.

## Mitigations checked
- `Drop` removes the spool path after use.
- No exclusive create or `tempfile`.

## Recommendation
Create the spool with `tempfile` or `create_new` in a private directory.
