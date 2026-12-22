---
id: TOCTOU-004
bug_class: toctou
title: Archive writers create a predictable sibling temp with File::create, following a planted symlink
location: crates/shellzip-core/src/archiver/mod.rs:146
function: prepare_temp
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "prepare_temp File::create of .{archive}.{pid}.{id}.szip-tmp follows a planted symlink; ZIP piece files already use create_new."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local attacker who can write the archive output directory can overwrite a victim-writable file with packed bytes."
---

## Description
Creating or updating an archive writes to `.{archive_name}.{pid}.{id}.szip-tmp` beside the destination, then `commit_output` renames it into place. `prepare_temp` opens that temp with `File::create`, which follows a symlink. The name uses PID and a process-local counter starting at 1, so a local attacker who can write the destination directory can plant the temp name as a symlink to another victim-writable file. Packing then overwrites that file with archive bytes.

`commit_output` then does `final_path.exists()` / `remove_file` / `rename`, which races if the destination is swapped.

## Code
```rust
    let tmp = temp_beside(path);
    let file = std::fs::File::create(&tmp)
        .map_err(|err| Error::io(format!("create {}", tmp.display()), err))?;
    Ok((tmp, std::io::BufWriter::with_capacity(1024 * 1024, file)))
```

```rust
    path.with_file_name(format!(".{name}.{}.{id}.szip-tmp", std::process::id()))
```

## Data flow
- **Source:** Destination directory of `szip a` / GUI add / SFX wrap / delete / rename rewrite
- **Sink:** `File::create(&tmp)` (`crates/shellzip-core/src/archiver/mod.rs:146`)
- **Validation:** `ensure_dir` on the parent refuses an existing symlink parent at check time. The temp file itself is not created exclusively.

## Reachability trace
`add` / `delete` / `rename` / `sfx::build` / `sfx::strip` -> `prepare_output` or `prepare_temp` -> `File::create(temp_beside)`

## Impact
Arbitrary overwrite of a victim-writable file with archive contents when the attacker can write the directory that will hold the new archive.

## Mitigations checked
- `ensure_dir` on the parent.
- Counter plus PID reduces accidental collisions between ShellZip processes; it does not stop a planted symlink.
- ZIP piece spilling uses `create_new(true)`; this writer path does not.

## Recommendation
Open the temp with `create_new(true)` and a random suffix. On Unix, add `O_NOFOLLOW`. Commit with `rename` over the destination without following a symlink at the final path.
