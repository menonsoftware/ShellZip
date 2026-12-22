---
id: TOCTOU-002
bug_class: toctou
title: RAR take_member writes decoded bytes with fs::write to a predictable path, following symlinks
location: crates/shellzip-core/src/extractor/rar.rs:418
function: take_member
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "RAR take_member fs::write follows symlinks at predictable staged/temp paths used by extract, print, and hashed list."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local /tmp or dest planting turns RAR list/print/extract into an arbitrary write of decoded bytes."
---

## Description
RAR members of 32 MiB or less are decoded in memory and written with `std::fs::write`. That call follows a symlink at `dest`. Callers pass either the extract partial path `.{name}.{pid}.szip-partial` beside the destination file, or a temp-dir path `szip-rar-{pid}-{cursor}.bin` / `szip-rar-hash-{pid}-{n}.bin`. All of those names are predictable. A local attacker can pre-create the name as a symlink; the victim's list-with-hash, print, or extract then writes RAR payload bytes through the link.

## Code
```rust
    std::fs::write(dest, bytes)
        .map_err(|err| Error::io(format!("write {}", dest.display()), err))?;
    Ok(next)
```

```rust
        let staged =
            std::env::temp_dir().join(format!("szip-rar-{}-{cursor}.bin", std::process::id()));
        let extracted = take_member(header, &staged, size, password.is_some());
```

## Data flow
- **Source:** RAR member bytes from UnRAR `header.read()`; destination directory or `/tmp` writable by another local user
- **Sink:** `std::fs::write(dest, bytes)` (`crates/shellzip-core/src/extractor/rar.rs:418`)
- **Validation:** Extract destinations go through `destination` / `safe_join` for the final member path. The staged and temp names are not created with `create_new`, and `fs::write` follows symlinks. Temp names use only PID and a small index.

## Reachability trace
`szip x archive.rar` -> `extract_rar` -> `stage_path` -> `take_member` -> `fs::write`
`szip p archive.rar` / GUI print -> `copy_rar_index` -> temp `szip-rar-{pid}-{cursor}.bin` -> `take_member` -> `fs::write`
`szip l -hash archive.rar` -> `list_hashed` -> temp `szip-rar-hash-{pid}-{n}.bin` -> `take_member` -> `fs::write`

## Impact
Arbitrary write of attacker-controlled RAR content to a victim-writable path, including when the victim only lists or prints the archive. `/tmp` is a classic planting location under LOCAL_UNPRIVILEGED.

## Mitigations checked
- Final extract path is sanitized; the write happens to the staged/temp name first.
- Failed extracts try `remove_file` on the staged path; that does not prevent the write-through.
- No exclusive create, no `O_NOFOLLOW`, no random temp directory.

## Recommendation
Write staged and temp RAR output with `OpenOptions::create_new(true)` into an unpredictable name, preferably a private temp directory. Refuse to follow a symlink. Unlink with `symlink_metadata` so cleanup cannot be redirected.
