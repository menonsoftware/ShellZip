---
id: RESEXHAUST-005
bug_class: resource-exhaustion
title: copy_tar_index resets a fresh 64 GiB budget for every skipped member
location: crates/shellzip-core/src/extractor/tar.rs:569
function: copy_tar_index
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "copy_tar_index builds a fresh 64 GiB Budget for every skipped member, so total decoded bytes scale with member count."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote tar preview/print of a later member can decode idx * max_bytes of prior bombs."
---

## Description
When printing or previewing tar member `idx`, earlier members are skipped with `copy_limited`, but each skip builds a new `Budget`. The 64 GiB and ratio caps therefore apply per skipped member, not to the archive. An archive with many bomb members can decode far more than one cap while seeking to a later index.

## Code
```rust
        if index != idx {
            let mut skip = Budget::for_archive(
                path,
                crate::options::DEFAULT_MAX_BYTES,
                crate::options::DEFAULT_MAX_RATIO,
            );
            copy_limited(
                &mut entry,
                &mut std::io::sink(),
                &mut skip,
                &format!("skip {index}"),
            )?;
            continue;
        }
```

## Data flow
- **Source:** Tar archive opened for `write_member` / GUI preview (`Opened::extract_entry`)
- **Sink:** Per-iteration `Budget::for_archive` at `crates/shellzip-core/src/extractor/tar.rs:569`
- **Validation:** Each skip is capped at 64 GiB, but the cap is not shared, so total decoded bytes grow with member count.

## Reachability trace
`szip p archive.tar later.txt` / GUI view → `ops::write_member` → `Opened::extract_entry` → `copy_tar_index`

## Impact
CPU exhaustion proportional to `(idx) * max_bytes` on a crafted tar. Preview of a later member still walks every prior bomb.

## Mitigations checked
- The selected member uses its own 64 GiB budget.
- Extract of selected files uses one shared budget, but skip in `extract_tar` is uncapped (RESEXHAUST-004).

## Recommendation
Create one `Budget` before the loop and charge every skipped and selected payload against it.
