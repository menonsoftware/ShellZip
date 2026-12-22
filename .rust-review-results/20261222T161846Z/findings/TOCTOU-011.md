---
id: TOCTOU-011
bug_class: toctou
title: restore_mode and restore_mtime follow a destination swapped to a symlink after extract
location: crates/shellzip-core/src/fs/metadata.rs:39
function: restore_mode
confidence: Medium
worker: worker-20
fp_verdict: LIKELY_TP
fp_rationale: "restore_mode set_permissions and restore_mtime follow a destination swapped to a symlink after extract install; mode is masked to 0o777."
severity: MEDIUM
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local race can chmod/utime a victim file; setuid is dropped but world-writable/exec bits can still be applied."
---

## Description
After a member is written, extract restores Unix mode with `std::fs::set_permissions` and mtime with `filetime::set_file_mtime`. Both follow a symlink at `path`. `write_atomic` / RAR `finish_staged` install a regular file, then these restores run on the path string. A local attacker who can write the destination can replace the new file with a symlink before the restore. Mode and mtime then apply to the symlink target. Archive mode bits are masked to `0o777` (setuid dropped), but the attacker still chooses the target file whose permissions change.

## Code
```rust
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode & 0o777))
            .map_err(|err| Error::io(format!("set mode {}", path.display()), err))?;
```

```rust
pub fn restore_mtime(path: &Path, time: SystemTime) -> Result<(), Error> {
    set_file_mtime(path, FileTime::from_system_time(time))
```

## Data flow
- **Source:** Archive unix mode / mtime; destination path after extract write
- **Sink:** `set_permissions` (`crates/shellzip-core/src/fs/metadata.rs:39`); `set_file_mtime` (`crates/shellzip-core/src/fs/metadata.rs:30`)
- **Validation:** Permission restore drops setuid/setgid/world-writable sticky bits via `mode & 0o777`. There is no `symlink_metadata` check that `path` is still the regular file just written, and no `lchmod` / `lutimes`.

## Reachability trace
`extract_zip` / `extract_tar` -> `write_atomic` -> `restore_entry_time` / `restore_mode`
`extract_rar` -> `finish_staged` -> `restore_entry_time`

## Impact
Permission or timestamp change on a victim file outside or beside the intended extract file, if the destination entry is swapped to a symlink in the window after install.

## Mitigations checked
- Mode mask `0o777` avoids restoring setuid from the archive onto the followed target.
- The followed target can still be made world-writable or executable if the archive mode says so.
- Failures are warnings, so a partial restore still happened if the call succeeded on the swapped path.

## Recommendation
Apply mode and times to the opened file handle from the write (`File::set_permissions`, `futimens`), or use no-follow variants (`fchmodat` `AT_SYMLINK_NOFOLLOW` where available). Re-check `symlink_metadata` and skip restore if the path is no longer a regular file.
