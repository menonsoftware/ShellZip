---
id: RESEXHAUST-009
bug_class: resource-exhaustion
title: 7z symlink extract buffers the full target in a Vec
location: crates/shellzip-core/src/extractor/sevenz/mod.rs:345
function: write_member
confidence: Medium
worker: worker-7
fp_verdict: LIKELY_TP
fp_rationale: "7z symlink extract grows a Vec through BudgetWriter up to the remaining extract budget, far larger than any legitimate target."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote 7z member labeled symlink can exhaust memory up to --max-size while regular files stream to disk."
---

## Description
7z extract writes symlink payloads into a `Vec<u8>` through `BudgetWriter`. The byte/ratio cap still allows the vector to grow up to the remaining extract budget (default 64 GiB). Symlink targets should be tiny; buffering the decoded stream in memory is unnecessary and attacker-controlled.

## Code
```rust
    if member.is_symlink {
        let mut target = Vec::new();
        {
            let mut capped = BudgetWriter {
                inner: &mut target,
                budget: ctx.budget,
            };
            iter.extract_current_to(&mut capped)
                .map_err(|err| map_zesven(err, ctx.had_password))?;
        }
        let target = String::from_utf8(target).map_err(|_| {
            Error::Archive(format!("symlink `{}` target is not UTF-8", member.name))
        })?;
```

## Data flow
- **Source:** 7z member with `is_symlink` and attacker-controlled decoded size
- **Sink:** `Vec` growth via `extract_current_to` at `crates/shellzip-core/src/extractor/sevenz/mod.rs:351`
- **Validation:** `BudgetWriter` stops at the extract cap, which is far larger than any legitimate symlink target.

## Reachability trace
`extract` → `extract_sevenz` → `write_member` → symlink branch

## Impact
Memory exhaustion up to the remaining `--max-size` while extracting a 7z that labels a huge member as a symlink.

## Mitigations checked
- `budget.reserve(member.size)` runs before decode.
- Regular files stream to disk through `BudgetWriter`.
- ZIP listing caps symlink reads at 8192 bytes; 7z extract does not.

## Recommendation
Decode symlink targets into a small fixed cap (for example 8 KiB) and reject anything larger.
