---
id: TOCTOU-012
bug_class: toctou
title: SFX scratch archive uses a predictable temp_dir path and remove_file before create
location: crates/shellzip-core/src/ops.rs:115
function: scratch_archive
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "SFX scratch path under temp_dir is predictable; remove_file then later File::create can follow a replanted symlink."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local /tmp planting redirects SFX scratch archive writes."
---

## Description
`add_sfx` builds a scratch archive at `temp_dir/.{dest_name}.{pid}.{id}.szip-sfx.{ext}`. It first `remove_file`s that path, then `add_inner` creates the archive through `prepare_temp` / `File::create`. The scratch name is predictable. A local attacker can plant a symlink at that path. `remove_file` removes the symlink itself, but the attacker can replant between remove and create; `File::create` then follows the new symlink. The CLI stdin SFX path uses a similar `szip-sfx-stdin-{pid}-{nanos}` name.

## Code
```rust
    let scratch = scratch_archive(dest, payload);
    let _ = std::fs::remove_file(&scratch);
```

```rust
    std::env::temp_dir().join(format!(
        ".{name}.{}.{id}.szip-sfx.{}",
        std::process::id(),
        payload.extension()
    ))
```

## Data flow
- **Source:** Temp directory; SFX destination file name
- **Sink:** Predictable scratch path joined under `temp_dir` (`crates/shellzip-core/src/ops.rs:115-119`); later create in `prepare_temp`
- **Validation:** Counter plus PID. No exclusive create at this layer. `remove_file` then create is a TOCTOU window.

## Reachability trace
`szip a --sfx` / GUI SFX -> `add_sfx` -> `scratch_archive` -> `remove_file` -> `add_inner` -> `File::create`

## Impact
Write of packed archive bytes through a planted temp symlink, or replacement of the scratch archive between pack and `sfx::build`.

## Mitigations checked
- Comment notes parallel SFX calls must not share one temp ZIP; uniqueness is PID plus a counter, not an unguessable token.
- Final SFX dest still goes through `prepare_temp` beside `dest`.

## Recommendation
Create the scratch file with `tempfile` / `create_new` and never reuse a predictable temp name. Do not `remove_file` a predictable path and then create it.
