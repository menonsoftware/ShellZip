---
id: LOSSYSTR-003
bug_class: lossy-str-conversion
title: Tar listing rewrites symlink targets with to_string_lossy
location: crates/shellzip-core/src/extractor/tar.rs:372
function: tar_entry
confidence: High
worker: worker-12
fp_verdict: TRUE_POSITIVE
fp_rationale: "tar_entry stores link_target after to_string_lossy; listing reports rewritten non-UTF-8 symlink targets."
severity: LOW
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Listing-only misrepresentation of attacker tar symlink targets; extract re-reads link_name with the same lossy conversion."
---

## Description
`tar_entry` stores `link_target` after `to_string_lossy()` on the tar `link_name` path. Listing therefore reports a rewritten target for any non-UTF-8 symlink. `.ok().flatten()` also drops `link_name` errors, but the lossy conversion is the identifier rewrite: distinct raw targets can appear identical in the listing.

## Code
```rust
    let link_target = entry
        .link_name()
        .ok()
        .flatten()
        .map(|p| p.to_string_lossy().into_owned());
```

## Data flow
- **Source:** Untrusted tar symlink target bytes
- **Sink:** `p.to_string_lossy()` (`crates/shellzip-core/src/extractor/tar.rs:372`)
- **Validation:** None that the path is valid UTF-8. Extract uses the same lossy conversion.

## Reachability trace
`szip l archive.tar` / GUI listing -> `list_tar` -> `tar_entry` -> `to_string_lossy`

## Impact
Inspection of an attacker-controlled tar shows a symlink target that is not the stored bytes. Users and tools that trust the listing can mis-identify where a link points.

## Mitigations checked
- Extract re-reads `link_name` rather than using the listed string, but extract applies the same lossy conversion.
- RAR listing/extract refuse non-Unicode names/targets.

## Recommendation
Use `to_str()` and omit or error the member when the target is not UTF-8. Surface the failure instead of substituting U+FFFD.
