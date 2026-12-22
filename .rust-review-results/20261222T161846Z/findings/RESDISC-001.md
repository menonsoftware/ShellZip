---
id: RESDISC-001
bug_class: result-discarded
title: ZIP extract treats by_index_raw failure as "not selected" and skips the member
location: crates/shellzip-core/src/extractor/zip.rs:158
function: extract_zip
confidence: High
worker: worker-12
fp_verdict: TRUE_POSITIVE
fp_rationale: "extract_zip maps by_index_raw failure to unwrap_or(false), dropping the member from chosen; list_zip and test_zip propagate the same error."
severity: MEDIUM
attack_vector: Remote
exploitability: Difficult
severity_rationale: "Remote ZIP can make extract succeed while omitting members whose headers fail to open; requires by_index_raw to fail for selected indices."
---

## Description
`extract_zip` builds the list of members to extract by calling `archive.by_index_raw(index)` and mapping failure to `false` via `.unwrap_or(false)`. A ZIP central-directory or local-header error therefore drops that index from `chosen` instead of failing the extract. The later loop only walks `chosen`, so a member that cannot be opened is never reported. Under BOTH, an attacker-controlled archive can hide members or make extract return success while omitting files.

## Code
```rust
    let chosen: Vec<usize> = (0..archive.len())
        .filter(|&index| {
            archive
                .by_index_raw(index)
                .map(|file| selected(file.name()))
                .unwrap_or(false)
        })
        .collect();
```

## Data flow
- **Source:** Untrusted ZIP bytes opened in `open_zip` (`crates/shellzip-core/src/extractor/zip.rs:309`)
- **Sink:** `.unwrap_or(false)` on `by_index_raw` (`crates/shellzip-core/src/extractor/zip.rs:158`)
- **Validation:** `list_zip` and `test_zip` propagate `by_index_raw` errors with `map_err`. Extract is the path that swallows them. The subsequent extract loop would have returned `annotate(err, path)` if the index had been kept.

## Reachability trace
`szip x` / GUI extract / `shellzip-sfx` -> `ops::extract` -> `Opened::extract_to` -> `extract_zip` -> `by_index_raw` / `unwrap_or(false)`

## Impact
Extract can succeed while omitting members whose headers fail to parse. A crafted archive can drop selected files without an error, including files the user expected to receive. Integrity of the extracted tree is not trustworthy.

## Mitigations checked
- `list_zip` (`zip.rs:33-36`) and `test_zip` (`zip.rs:94-96`) propagate the same `by_index_raw` error.
- The extract loop at `zip.rs:170-172` would fail if the index were in `chosen`.
- No retry or warning is recorded when the filter maps the error to `false`.

## Recommendation
Propagate `by_index_raw` failures out of the selection pass (`?` / `map_err`) instead of treating them as unselected. Keep `selected(file.name())` only on the success path.
