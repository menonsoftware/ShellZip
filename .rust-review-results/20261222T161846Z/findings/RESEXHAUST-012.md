---
id: RESEXHAUST-012
bug_class: resource-exhaustion
title: ZIP listing materializes every central-directory entry with no count cap
location: crates/shellzip-core/src/extractor/zip.rs:31
function: list_zip
confidence: Medium
worker: worker-7
fp_verdict: LIKELY_TP
fp_rationale: "list_zip with_capacity(archive.len()) and walks every central-directory entry with no ShellZip member-count cap; 7z defaults to 1_000_000."
severity: MEDIUM
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote ZIP with a huge number of tiny members can exhaust listing/GUI memory; zip crate rejects only extreme counts."
---

## Description
`list_zip` does `Vec::with_capacity(archive.len())` and then walks every index. `zip` 8.6 `ZipArchive::new` reads `number_of_files` central-directory records into memory. ZIP64 stores that count as `u64`. ShellZip never rejects archives above a member-count limit. The GUI keeps the full `Vec<Entry>` after open. 7z listing is capped at 1_000_000 entries by `zesven` defaults; ZIP and tar listing are not.

## Code
```rust
    let mut archive = open_zip(path)?;
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        // ...
        entries.push(entry);
    }
```

## Data flow
- **Source:** ZIP / ZIP SFX central directory `number_of_files` and per-entry names
- **Sink:** `Vec::with_capacity(archive.len())` and the listing loop at `crates/shellzip-core/src/extractor/zip.rs:31`
- **Validation:** `zip` rejects a count larger than `isize::MAX / size_of::<ZipFileData>()` and requires the directory bytes to parse. It does not apply a ShellZip policy cap.

## Reachability trace
`szip l archive.zip` / GUI `start_list` → `list_zip`

## Impact
A ZIP with a huge number of tiny members forces large allocations in the zip crate, in `list_zip`, and in the GUI model. Opening the archive can exhaust memory without extracting any payload.

## Mitigations checked
- 7z open uses `StreamingConfig` default `max_entries = 1_000_000`.
- ZIP extract/test still iterate `archive.len()` with no count check.
- Payload extract is separately budgeted; listing metadata is not.

## Recommendation
Refuse ZIP/tar listings whose member count exceeds a documented cap (for example the same 1_000_000 used for 7z) before allocating the entry vector.
