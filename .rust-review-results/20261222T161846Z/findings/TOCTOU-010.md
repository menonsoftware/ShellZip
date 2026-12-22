---
id: TOCTOU-010
bug_class: toctou
title: commit_output checks final_path.exists then remove_file and rename
location: crates/shellzip-core/src/archiver/mod.rs:152
function: commit_output
confidence: Medium
worker: worker-20
fp_verdict: LIKELY_TP
fp_rationale: "commit_output exists/remove/rename races if the destination directory is attacker-writable; Windows needs remove because rename cannot replace."
severity: MEDIUM
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local race on archive commit; impact is replace/redirect of the archive being written."
---

## Description
After an archive or SFX package is written to a sibling temp, `commit_output` checks `final_path.exists()`, removes the destination if the check succeeds, then renames the temp onto it. `exists` follows symlinks. A local attacker who can write the destination directory can swap the destination between the check and the remove/rename. `prepare_output` has a separate `path.exists() && !force` check before writing the temp, another check-then-use window before replace.

## Code
```rust
pub(crate) fn commit_output(tmp: &Path, final_path: &Path) -> Result<u64, Error> {
    if final_path.exists() {
        std::fs::remove_file(final_path)
            .map_err(|err| Error::io(format!("replace {}", final_path.display()), err))?;
    }
    std::fs::rename(tmp, final_path)
        .map_err(|err| Error::io(format!("rename {}", final_path.display()), err))?;
```

## Data flow
- **Source:** Archive output path; destination directory
- **Sink:** `final_path.exists()` / `remove_file` / `rename` (`crates/shellzip-core/src/archiver/mod.rs:152-156`)
- **Validation:** `prepare_output` may have checked existence earlier. Commit does not use `symlink_metadata` and does not hold a handle on the destination.

## Reachability trace
`ZipArchiver::finish` / tar / gzip / 7z finish / `sfx::build` / `sfx::strip` -> `commit_output`

## Impact
Replace or redirect of the archive being written. If `final_path` is swapped to a symlink after the exists check, `remove_file` may unlink the symlink or, depending on timing, the rename may install the new archive on an unexpected inode.

## Mitigations checked
- Temp-then-rename is the right shape for atomic replace.
- The exists/remove pair is unnecessary for `rename` on Unix (rename replaces) and opens a race. On Windows, rename cannot replace an existing file, which is why remove exists; the check should still be no-follow and immediately adjacent, or use a replace API.

## Recommendation
Use a platform replace (`rename` on Unix; `MoveFileEx` replace on Windows) without a separate follow-style `exists`. If removal is required, inspect with `symlink_metadata` and do not follow a symlink.
