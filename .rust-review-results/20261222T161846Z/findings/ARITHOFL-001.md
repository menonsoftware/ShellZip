---
id: ARITHOFL-001
bug_class: arithmetic-overflow
title: ZIP test sums attacker-controlled member sizes with u64 Iterator::sum
location: crates/shellzip-core/src/extractor/zip.rs:81
function: test_zip
confidence: High
worker: worker-7
fp_verdict: LIKELY_TP
fp_rationale: "test_zip sums ZIP member sizes with Iterator::sum; debug/overflow-checks panics, release wraps the progress total. Remote untrusted ZIP reaches this path."
severity: MEDIUM
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote overflow on attacker-controlled ZIP sizes; shipped release wraps rather than panics, so impact is a bad progress total plus debug DoS."
---

## Description
`test_zip` computes a progress total by summing `file.size()` for every member. ZIP64 uncompressed sizes are `u64`. `Iterator::sum` for integers uses `Add`, which panics on overflow in debug builds and wraps in release. Two members with size `u64::MAX / 2 + 1` are enough. The project rule is to use `checked_add` on archive sizes.

## Code
```rust
    let total: u64 = (0..archive.len())
        .map(|index| {
            archive
                .by_index_raw(index)
                .map(|file| file.size())
                .unwrap_or(0)
        })
        .sum();
    progress.begin(&format!("test {}", path.display()), total);
```

## Data flow
- **Source:** ZIP central-directory uncompressed sizes
- **Sink:** `.sum()` at `crates/shellzip-core/src/extractor/zip.rs:88`
- **Validation:** None. Later `budget.reserve(declared, ...)` does not protect this earlier sum.

## Reachability trace
`szip t archive.zip` → `ops::test` → `Opened::test` → `test_zip`

## Impact
Debug/`overflow-checks` builds panic (DoS) when testing a crafted ZIP. Release builds wrap the progress total. Workspace `[profile.release]` does not enable `overflow-checks`.

## Mitigations checked
- `summary::add_bytes` uses `checked_add` for the Info dialog.
- Extract/test budgets use `saturating_*` internally, but this progress sum does not.
- `unwrap_or(0)` only handles `by_index_raw` errors, not overflow.

## Recommendation
Fold sizes with `checked_add` and return `Error::Archive` on overflow, or saturate for progress only after a checked total.
