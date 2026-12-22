---
id: TOCTOU-009
bug_class: toctou
title: RAR finish_staged uses dest.exists then remove_file and rename
location: crates/shellzip-core/src/extractor/rar.rs:321
function: finish_staged
confidence: Medium
worker: worker-20
fp_verdict: LIKELY_TP
fp_rationale: "finish_staged uses dest.exists then remove_file and rename; exists follows symlinks and the sequence races with a dest swap."
severity: MEDIUM
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local dest-directory race can bypass overwrite policy or install onto a swapped path; Unix remove_file unlinks a symlink rather than following it."
---

## Description
After a RAR member is staged, `finish_staged` checks `dest.exists()`, removes `dest` if present, then `rename`s the staged file onto `dest`. `Path::exists` follows symlinks. Between the check and `remove_file`/`rename`, a local attacker who can write the destination can swap `dest` for a symlink. `remove_file` on Unix unlinks the symlink itself, but a swap after `remove_file` and before `rename` can still redirect the install, and `exists` can be wrong for dangling links. The staged path is the predictable `.{name}.{pid}.szip-partial`.

## Code
```rust
    if dest.exists() {
        std::fs::remove_file(dest)
            .map_err(|err| Error::io(format!("replace {}", dest.display()), err))?;
    }
    std::fs::rename(staged, dest)
        .map_err(|err| Error::io(format!("rename {}", dest.display()), err))?;
```

## Data flow
- **Source:** Extract destination writable by another local user
- **Sink:** `dest.exists()` then `remove_file` / `rename` (`crates/shellzip-core/src/extractor/rar.rs:321-326`)
- **Validation:** `destination` decided overwrite earlier with `symlink_metadata`. This later sequence does not re-validate and uses follow-style `exists`.

## Reachability trace
`extract_rar` -> `take_member` -> `finish_staged` -> `dest.exists` -> `remove_file` -> `rename`

## Impact
Overwrite-policy bypass or install of extracted bytes onto a swapped path. Combined with the predictable staged name, the destination directory is racy for the whole RAR extract of that member.

## Mitigations checked
- Earlier `destination` uses `symlink_metadata` for the exists test.
- `finish_staged` does not reuse that result and does not use `symlink_metadata`.
- Symlink members take a different branch that `remove_file`s the staged path first.

## Recommendation
Drop the `exists` check. `rename` over the destination, or unlink only after `symlink_metadata` shows a regular file. Open/create with no-follow. Use an exclusive staged file.
