---
id: TOCTOU-001
bug_class: toctou
title: Extract write_atomic creates a predictable partial file with File::create, following a planted symlink
location: crates/shellzip-core/src/extractor/policy.rs:486
function: write_atomic
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "write_atomic File::create of predictable .{name}.{pid}.szip-partial follows a planted symlink; dest/tmp writable by another local user is in LOCAL_UNPRIVILEGED scope."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local attacker who can write the extract directory can redirect extract bytes through a symlink to a victim-writable file."
---

## Description
ZIP, tar, gzip, zstd, and 7z extracts write each member through `write_atomic`. The sibling temp path is `.{file_name}.{pid}.szip-partial`, using only the process id. `File::create` opens with create-and-truncate and follows a symlink. A local attacker who can write the destination directory can plant that name as a symlink to a victim-writable file. When the victim extracts, payload bytes are written through the symlink. After the write, `final_path.exists()` (which follows symlinks) then `remove_file` and `rename` race with a swap of the destination path.

The security rule asks for `create_new` or temp-then-rename. This path uses temp-then-rename, but the temp create is not exclusive and not `O_NOFOLLOW`. Parallel ZIP packing already uses `create_new(true)` for piece files; extract does not.

## Code
```rust
pub fn write_atomic(
    final_path: &Path,
    keep_broken: bool,
    write_body: impl FnOnce(&mut File) -> Result<(), Error>,
) -> Result<(), Error> {
    let tmp = partial_path(final_path);
    let mut file = File::create(extend_long_path(tmp.clone()))
        .map_err(|err| Error::io(format!("create {}", tmp.display()), err))?;
    // ...
    if final_path.exists() {
        std::fs::remove_file(final_path)
            .map_err(|err| Error::io(format!("replace {}", final_path.display()), err))?;
    }
    std::fs::rename(&tmp, final_path)
```

```rust
fn partial_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "entry".to_string());
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!(".{name}.{}.szip-partial", std::process::id()))
}
```

## Data flow
- **Source:** Attacker-writable extract directory; archive member content written by `write_body`
- **Sink:** `File::create` of the predictable partial path (`crates/shellzip-core/src/extractor/policy.rs:486`)
- **Validation:** `destination` / `ensure_dir` constrain the member path. They do not open the partial file with `create_new` or refuse to follow a symlink at the partial name. PID is visible in the process list.

## Reachability trace
`szip x` / GUI extract / SFX extract -> `extract_zip` / `extract_tar` / `extract_sevenz` / `extract_single` -> `destination` -> `write_atomic` -> `File::create(partial_path)`

## Impact
Under LOCAL_UNPRIVILEGED (and BOTH, when the extract directory is shared or world-writable), a planted symlink turns extract into an arbitrary write of archive bytes to any file the victim can write. The later `exists` / `remove_file` / `rename` sequence can also replace or follow a destination swapped between the check and the use.

## Mitigations checked
- `ensure_dir` refuses an existing symlink parent at check time; it does not protect the partial filename inside a real directory.
- `partial_path` stays in the destination parent, so this is a symlink-follow / temp-file race, not a `..` join.
- `create_new` is used for ZIP piece files in `archiver/parallel.rs`, not here.
- No `O_NOFOLLOW` / `OpenOptions::create_new` on this create.

## Recommendation
Create the partial file with `OpenOptions::new().write(true).create_new(true)` (and `O_NOFOLLOW` on Unix). Use an unpredictable suffix. If the destination exists, replace it with `rename` without a separate `exists` check, or unlink only after confirming with `symlink_metadata` that the path is the expected file. Do not follow a symlink at either the temp or final path.
