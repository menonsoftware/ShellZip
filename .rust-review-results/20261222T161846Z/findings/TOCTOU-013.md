---
id: TOCTOU-013
bug_class: toctou
title: destination treats a missing path as free, then write_atomic creates it without rechecking overwrite policy
location: crates/shellzip-core/src/extractor/policy.rs:245
function: destination
confidence: Medium
worker: worker-20
fp_verdict: LIKELY_TP
fp_rationale: "destination treats a missing path as Write without overwrite policy; write_atomic later replaces a file that appeared in the window."
severity: MEDIUM
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local concurrent writer can make Overwrite::Never/Ask replace a file that appeared after the missing check."
---

## Description
For a file member, `destination` calls `exists` (`symlink_metadata`) and, if the path is missing, returns `Destination::Write` without applying overwrite policy. The caller then `write_atomic`s. Between the missing check and the create, another local writer can install a file or symlink at that path. Overwrite::Never / Ask is skipped because the path looked free. `write_atomic` then `File::create`s the partial and, if `final_path.exists()`, removes and replaces the destination.

## Code
```rust
    if !exists(&path) {
        return Ok(Destination::Write(path));
    }
    match opts.overwrite {
        Overwrite::Always => Ok(Destination::Write(path)),
        Overwrite::Never => Ok(Destination::Skip),
```

```rust
fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}
```

## Data flow
- **Source:** Extract destination directory; concurrent local writer
- **Sink:** `exists` then later `write_atomic` (`crates/shellzip-core/src/extractor/policy.rs:245-246` and `:486`)
- **Validation:** Overwrite policy runs only when the first `exists` is true. The write path does not repeat that policy.

## Reachability trace
`extract_*` -> `destination` -> `exists` false -> `Destination::Write` -> `write_atomic` -> replace if the path appeared

## Impact
Overwrite::Never or Ask can still replace a file that appeared after the check. A planted symlink at the final path is removed by `write_atomic` on Unix (`remove_file` unlinks the link), which is safer than following, but the policy decision is stale.

## Mitigations checked
- `exists` uses `symlink_metadata`, so a dangling symlink counts as present and overwrite policy applies.
- The gap is the missing-path fast path, not the metadata API choice.
- `write_atomic` replace does not consult `opts.overwrite`.

## Recommendation
Create the final file with exclusive create when overwrite is Never. Re-evaluate overwrite immediately before replace. Hold a directory fd so the check and create see the same directory.
