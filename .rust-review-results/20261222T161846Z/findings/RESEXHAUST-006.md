---
id: RESEXHAUST-006
bug_class: resource-exhaustion
title: Hashed 7z listing extracts every payload without ShellZip Budget
location: crates/shellzip-core/src/extractor/sevenz/mod.rs:66
function: list_sevenz
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "Hashed list_sevenz extract_current_to into a hasher with no BudgetWriter; extract/test wrap the decoder."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote 7z bomb listed with hashing fully decodes payloads outside ShellZip extract caps."
---

## Description
`list_sevenz(..., hash=true)` calls `iter.extract_current_to` into a BLAKE2sp writer with no `BudgetWriter`. Extract and test wrap the same decoder in `BudgetWriter`. `zesven` streaming `extract_current_to` only copies decoder output; open-time `ResourceLimits` are documented as parsing-time (`max_entries`, `max_header_bytes`). Extraction-time unpacked/ratio limits are not applied on this path.

## Code
```rust
        if hash_this {
            let mut hasher = Blake2spWriter::new();
            let mut ignored = 0u64;
            let mut writer = ProgressWrite {
                inner: &mut hasher,
                progress: &crate::progress::NopProgress,
                written: &mut ignored,
            };
            iter.extract_current_to(&mut writer)
                .map_err(|err| map_zesven(err, had_password))?;
```

## Data flow
- **Source:** Untrusted 7z or 7z SFX listed with `ListOpts.blake2sp`
- **Sink:** `extract_current_to` at `crates/shellzip-core/src/extractor/sevenz/mod.rs:66`
- **Validation:** `open_streaming` sets a 64 MiB decoder buffer and default `max_entries`. It does not install ShellZip's `Budget`. Test/extract do.

## Reachability trace
`szip lt -htb archive.7z` → `list_sevenz(..., hash=true)` → `extract_current_to`

## Impact
A 7z bomb listed with hashing fully decodes payloads. CPU/time are bounded only by decoder output and declared stream sizes inside `zesven`, not by `--max-size` / `--max-ratio`.

## Mitigations checked
- `test_sevenz`, `extract_sevenz`, and `copy_sevenz_index` use `BudgetWriter`.
- `StreamingConfig::max_memory_buffer` limits decoder scratch, not total decoded bytes.
- zesven docs: extraction-time limits must be passed separately; ShellZip does that only via `BudgetWriter` on other paths.

## Recommendation
Wrap hashed listing in `BudgetWriter` with the default read limits, same as `copy_sevenz_index`.
