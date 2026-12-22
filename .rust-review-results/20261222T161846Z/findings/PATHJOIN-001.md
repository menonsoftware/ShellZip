---
id: PATHJOIN-001
bug_class: path-traversal-join
title: Extract Here (name) joins a folder stem of `..` from archive names like `...zip`
location: crates/shellzip-gui/src/launch.rs:108
function: extract_here_named_dir
confidence: High
worker: worker-20
fp_verdict: TRUE_POSITIVE
fp_rationale: "folder_stem of ...zip is ..; extract_here_named_dir joins that onto the archive parent. Verified folder_stem and one-click Extract Here (name) with no destination dialog."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Attacker-named archive plus one-click extract writes members into the parent of the archive folder; path traversal of the destination itself."
---

## Description
`--extract-here-named` builds the destination with `Path::join` of the archive's parent and `folder_stem(archive)`. `folder_stem` strips a known archive suffix and returns the remainder with no check that the remainder is a single normal path component. For a file named `...zip`, `...tar.gz`, `...rar`, or `...7z`, that remainder is `..`. `Path::join("..")` does not replace the base, but the resulting destination is `Downloads/..`, which `lexical_absolute` later collapses to the parent of the archive folder. Member names still go through `safe_rel` / `safe_join`, so files land in that escaped directory rather than in a subdirectory named after the archive.

The archive filename is attacker-controlled when a victim downloads a file or when another local user drops an archive into a shared folder. The shell verb is one-click: there is no destination dialog.

## Code
```rust
/// Destination for `--extract-here-named` for one archive.
pub fn extract_here_named_dir(archive: &std::path::Path) -> PathBuf {
    extract_here_dir(archive).join(folder_stem(archive))
}
```

```rust
        if lower.ends_with(suffix) {
            let cut = name.len().saturating_sub(suffix.len());
            let stem = &name[..cut];
            if stem.is_empty() {
                return "archive".to_string();
            }
            return stem.to_string();
        }
```

## Data flow
- **Source:** Archive path supplied to `shellzip --extract-here-named` (`crates/shellzip-gui/src/launch.rs:79`, Explorer / file-manager verbs)
- **Sink:** `extract_here_dir(archive).join(folder_stem(archive))` (`crates/shellzip-gui/src/launch.rs:108`)
- **Validation:** `folder_stem` only replaces an empty stem with `"archive"` (`crates/shellzip-integrate/src/stem.rs:17-21`). It does not reject `.` or `..`. Extract then treats the joined path as `opts.output`. `safe_join` keeps members inside that output, after `lexical_absolute` has already applied `..`.

## Reachability trace
Explorer / Nautilus "Extract Here (name)" -> `shellzip --extract-here-named ...zip` -> `LaunchAction::ExtractHereNamed` -> `extract_here_named_dir` -> `start_shell_extract` -> `extract(..., opts.output = parent/..)`

## Impact
A one-click extract of an attacker-named archive writes members into the parent of the folder that holds the archive (for example the user's home directory when the archive sits in Downloads). Overwrite policy then applies in that unexpected directory.

## Mitigations checked
- Archive member zip-slip checks (`safe_rel`, `safe_join`, `ensure_dir`) constrain names inside `opts.output`. They do not constrain how `opts.output` itself was chosen.
- `folder_stem(".zip")` returns `"archive"`, but `...zip` leaves stem `..`, which is not empty.
- Tests cover ordinary names (`report.zip`, `backup.tar.gz`) and do not cover `.` / `..` stems.

## Recommendation
After computing the stem, accept it only when `safe_rel(&stem)` succeeds and the result is a single `Component::Normal`. Otherwise fall back to `"archive"`. Apply the same rule in every caller that joins `folder_stem` onto a directory.
