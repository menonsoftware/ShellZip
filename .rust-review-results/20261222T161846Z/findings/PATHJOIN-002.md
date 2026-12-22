---
id: PATHJOIN-002
bug_class: path-traversal-join
title: Extract dialog default destination joins archive file_stem `..` from names like `...zip`
location: crates/shellzip-gui/src/extract_dialog.rs:688
function: suggested_destination
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "Rust Path::file_stem of ...zip is .. (verified). suggested_destination joins that onto the parent; accepting the default extracts one directory up."
severity: HIGH
attack_vector: Remote
exploitability: Difficult
severity_rationale: "Default extract destination escapes to the parent directory; the dialog shows the path so a careful user can edit it."
---

## Description
The GUI extract dialog seeds its destination with `suggested_destination`, which takes `archive.file_stem()` and joins it onto the archive's parent. In Rust, `Path::file_stem()` of `...zip`, `...tar`, `...rar`, `...7z`, `...gz`, and a file named `...` is `..`. `parent.join("..")` yields a destination one directory above the archive. If the user accepts the default and extracts, members are written into that parent directory.

The dialog displays the path, so a careful user can edit it. The default is still derived from an attacker-chosen filename and is a `Path::join` of an untrusted `..` component.

## Code
```rust
/// Folder named after the archive, beside the archive.
pub fn suggested_destination(archive: &Path) -> PathBuf {
    let stem = archive
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "extracted".to_string());
    match archive.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(stem),
        _ => PathBuf::from(stem),
    }
}
```

## Data flow
- **Source:** Archive path opened in the GUI (`ExtractDialog::prepare` at `crates/shellzip-gui/src/extract_dialog.rs:118`)
- **Sink:** `parent.join(stem)` (`crates/shellzip-gui/src/extract_dialog.rs:688`)
- **Validation:** Empty stem becomes `"extracted"`. There is no rejection of `.` or `..`. `file_stem()` of `...zip` is `..` (verified with the pinned toolchain). Extract then uses the dialog path as `opts.output`.

## Reachability trace
Open archive `...zip` -> Extract -> `ExtractDialog::prepare` -> `suggested_destination` -> user confirms default path -> `spawn_extract` -> `ExtractOpts::new(job.output)` -> member writes under the parent directory

## Impact
Default extract of an attacker-named archive writes into the parent of the archive folder. Combined with overwrite-always, existing files in that parent can be replaced.

## Mitigations checked
- Member-name zip-slip checks apply after the destination is chosen.
- The dialog lets the user edit the path; the initial value is still the escaped join.
- The unit test only covers a normal `App.rar` name.

## Recommendation
Treat the stem as a folder leaf: require a single normal component (`safe_rel` plus no `.` / `..`). Otherwise use `"extracted"`. Do not join a raw `file_stem()` onto the parent.
