---
id: TOCTOU-005
bug_class: toctou
title: ensure_dir checks symlink_metadata then later extract writes through a swapped directory
location: crates/shellzip-core/src/fs/safe_path.rs:113
function: ensure_dir
confidence: Medium
worker: worker-20
fp_verdict: LIKELY_TP
fp_rationale: "ensure_dir symlink_metadata then later write_atomic/create_symlink is check-then-use; a swapped directory component can be followed on the later OS lookup."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Classic extract-into-shared-directory race: winning the swap writes outside the destination tree."
---

## Description
`ensure_dir` walks each component of the destination, calling `symlink_metadata` and refusing an existing symlink. After a component is observed as a real directory, extract continues and later opens files under that path (`write_atomic`, `create_symlink`, RAR staging). A local attacker who can write the destination can replace that directory with a symlink between the check and the write. Subsequent `File::create` / `fs::write` / `rename` follow the new symlink and leave the destination tree.

`create_dir` after `NotFound` is safer (a planted symlink makes `create_dir` fail), but the `Ok(meta) if meta.is_dir()` branch records no lasting handle or inode, so the check is not bound to the later use.

## Code
```rust
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(Error::UnsafePath(format!(
                    "refusing to follow symlink {}",
                    current.display()
                )));
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(Error::Usage(format!(
                    "{} exists and is not a directory",
                    current.display()
                )));
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(extend_long_path(current.clone())).map_err(|err| {
```

## Data flow
- **Source:** Extract destination directory writable by another local user; archive member paths after `safe_join`
- **Sink:** Later filesystem writes that resolve the same path (`write_atomic`, `create_symlink`, RAR `stage_path`) after `ensure_dir` returned
- **Validation:** Symlink refusal is check-then-use. There is no `openat` / directory fd held across the extract of children, and no re-check immediately before create.

## Reachability trace
`extract_*` -> `destination` / `symlink_destination` -> `ensure_dir(parent)` -> `symlink_metadata` -> return -> `write_atomic` / `create_symlink`

## Impact
If the race is won, extract writes files outside the destination tree, including overwriting victim files reachable through the swapped symlink. This is the classic extract-into-shared-directory TOCTOU.

## Mitigations checked
- Existing symlinks present at check time are refused.
- Archive-created symlinks as parent directories are refused on the next member if the symlink is still in place when `ensure_dir` runs.
- No directory file descriptor, `openat`, or `O_NOFOLLOW` walk binds the check to the write.
- `lexical_absolute` does not resolve symlinks, so the later OS lookup is what follows a swap.

## Recommendation
Open each destination directory with no-follow semantics and create children relative to that fd (`openat` / `cap-std` / `rustix`). At minimum, re-`symlink_metadata` every parent immediately before create, and open files with `O_NOFOLLOW`. Do not treat a successful `ensure_dir` as proof the path is still a real directory.
