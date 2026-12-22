---
id: ARITHOFL-002
bug_class: arithmetic-overflow
title: ZIP extract sums selected member sizes with u64 Iterator::sum
location: crates/shellzip-core/src/extractor/zip.rs:161
function: extract_zip
confidence: High
worker: worker-7
fp_verdict: LIKELY_TP
fp_rationale: "extract_zip sums selected member sizes with unchecked u64 sum before budget.reserve; same overflow as test_zip on crafted ZIP64 sizes."
severity: MEDIUM
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote overflow on extract progress total; release wraps, debug panics before files are written."
---

## Description
`extract_zip` sums `file.size()` of selected members to feed `progress.begin`. The sum is unchecked `u64` addition. ZIP64 sizes are attacker-controlled. Debug overflow panics; release wraps.

## Code
```rust
    let total: u64 = chosen
        .iter()
        .filter_map(|&index| archive.by_index_raw(index).ok().map(|file| file.size()))
        .sum();
    progress.begin(&format!("extract {}", path.display()), total);
```

## Data flow
- **Source:** ZIP member uncompressed sizes for selected indices
- **Sink:** `.sum()` at `crates/shellzip-core/src/extractor/zip.rs:164`
- **Validation:** None before the sum. `budget.reserve` happens later per member.

## Reachability trace
`szip x archive.zip` / GUI extract / `shellzip-sfx` → `extract` → `extract_zip`

## Impact
Opening a crafted ZIP for extract can panic a debug build before any file is written. Release builds show a wrapped progress total.

## Mitigations checked
- Same missing `checked_add` as `test_zip`.
- Per-member `reserve` does not run until after `progress.begin`.

## Recommendation
Replace `.sum()` with a `checked_add` fold and fail the extract with `Error::Archive` on overflow.
