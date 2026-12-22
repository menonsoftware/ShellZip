---
id: RESEXHAUST-010
bug_class: resource-exhaustion
title: 7z update recompresses kept members without an extract Budget
location: crates/shellzip-core/src/archiver/sevenz/rewrite.rs:94
function: keep_mapped
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "7z rewrite keep_mapped extract_current_to has no BudgetWriter; ZIP retain raw-copies, 7z extract/test are capped."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Adding a file to a bomb 7z already on disk fully decodes every kept member with no 64 GiB / ratio stop."
---

## Description
Updating an existing 7z (`szip a` / delete / rename) calls `rewrite::keep_mapped`, which `extract_current_to`s every kept member into a pipe and recompresses it. Unlike extract/test, this path never wraps the decoder in `BudgetWriter`. A malicious 7z already on disk is fully decoded during a later add.

## Code
```rust
            let producer = scope.spawn(move || {
                reading
                    .extract_current_to(&mut writer)
                    .map(|_| ())
                    .map_err(|err| map_zesven(err, had_password))
            });
            let consumed = {
                let mut progress_reader = ProgressReader::new(&mut reader, progress);
                archiver.add_payload(path, &mut progress_reader, meta, size)
            };
```

## Data flow
- **Source:** Existing 7z opened for update (`Zip` updates raw-copy; 7z cannot)
- **Sink:** `extract_current_to` at `crates/shellzip-core/src/archiver/sevenz/rewrite.rs:94`
- **Validation:** Cancellation is checked. Uncompressed size and ratio are not.

## Reachability trace
`szip a existing.7z newfile` → `add_inner` → `SevenZArchiver::retain_existing` → `rewrite::keep` → `keep_mapped`

## Impact
Adding a file to a bomb 7z decodes every kept member with no 64 GiB / ratio stop. CPU and the rewrite pipe can run until the decoder finishes.

## Mitigations checked
- ZIP `retain_existing` uses `raw_copy_file` and does not inflate payloads.
- 7z extract/test use `BudgetWriter`; rewrite does not.
- `member.size` is passed to `add_payload` as metadata, not as a decode cap.

## Recommendation
Extract kept members through `BudgetWriter` with the default read limits, and abort the rewrite when the cap is exceeded.
