---
id: LOSSYSTR-004
bug_class: lossy-str-conversion
title: Packing stores symlink targets after to_string_lossy
location: crates/shellzip-core/src/fs/walk.rs:157
function: push_one
confidence: Medium
worker: worker-12
fp_verdict: LIKELY_TP
fp_rationale: "push_one stores read_link via to_string_lossy; packing a tree with non-UTF-8 symlink targets rewrites them. Local pack path; another user could plant such links."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local pack integrity issue; typical user-owned trees rarely contain non-UTF-8 symlink targets."
---

## Description
When planning archive members, `push_one` reads a local symlink and stores `read_link(...).to_string_lossy()`. On Unix the target may be non-UTF-8. The archive then records a rewritten target. Later extract recreates a different link than the original filesystem object. Member names that collide after lossy conversion are rejected by `collapse_duplicates`, but symlink targets have no such check.

## Code
```rust
    let link_target = if kind == EntryKind::Symlink {
        Some(
            std::fs::read_link(path)
                .map_err(|err| Error::io(format!("read link {}", path.display()), err))?
                .to_string_lossy()
                .into_owned(),
        )
```

## Data flow
- **Source:** Local symlink target from `read_link` (attacker-controlled under LOCAL_UNPRIVILEGED if another user can plant links in a tree being packed)
- **Sink:** `.to_string_lossy()` (`crates/shellzip-core/src/fs/walk.rs:157`)
- **Validation:** `read_link` errors are propagated. UTF-8 validity is not checked. ZIP/7z writers then store the lossy text (`archiver/zip.rs:349`, `archiver/sevenz/mod.rs:127`).

## Reachability trace
`szip a` / GUI add -> `ops::add` -> `walk::plan` -> `push_one` -> `read_link` / `to_string_lossy` -> `add_symlink`

## Impact
Packed archives can contain symlink targets that do not match the source links. Extracting that archive recreates the rewritten target. Distinct non-UTF-8 targets can collapse to the same stored string.

## Mitigations checked
- `collapse_duplicates` rejects two members that share a lossy archive path.
- No equivalent check exists for symlink target text.
- Project idiom rule: do not use `to_string_lossy` on a path later used to open or create a file.

## Recommendation
If the link target is not valid UTF-8, fail the pack (`to_str()`), or store the raw bytes in a format that can round-trip them. Do not silently rewrite the target.
