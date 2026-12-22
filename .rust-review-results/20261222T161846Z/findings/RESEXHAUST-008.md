---
id: RESEXHAUST-008
bug_class: resource-exhaustion
title: ZIP symlink extract reads the whole target into a String
location: crates/shellzip-core/src/extractor/zip.rs:214
function: extract_zip
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "ZIP symlink extract read_to_string buffers the whole target; reserve allows allocations up to the remaining 64 GiB cap."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote ZIP symlink member can force a multi-gigabyte allocation and OOM the extractor."
---

## Description
Regular ZIP files stream through `copy_limited` and a 256 KiB buffer. Symlink members instead `read_to_string` the entire payload into memory. `budget.reserve(declared, packed)` runs first, so a target whose declared size is just under the remaining 64 GiB cap can still force a multi-gigabyte allocation. Listing only reads symlink targets of 8192 bytes or less.

## Code
```rust
        budget.reserve(declared, Some(packed))?;
        // ...
        if file.is_symlink() {
            let mut target = String::new();
            let mut reader = ProgressReader::new(&mut file, progress);
            reader
                .read_to_string(&mut target)
                .map_err(|err| Error::io(name.clone(), err))?;
            budget.charge(target.len() as u64)?;
```

## Data flow
- **Source:** ZIP member marked as a symlink, with attacker-controlled uncompressed size
- **Sink:** `read_to_string` at `crates/shellzip-core/src/extractor/zip.rs:214`
- **Validation:** `reserve` rejects sizes above the remaining byte/ratio cap, but still allows allocations up to that cap. Regular files never buffer the whole member.

## Reachability trace
`szip x archive.zip` / GUI extract / SFX extract → `extract_zip` → symlink branch

## Impact
Memory exhaustion / OOM abort while extracting a crafted ZIP. The process dies even though ordinary members would have streamed.

## Mitigations checked
- Listing: `file.size() <= 8192` before `read_to_string`.
- Extract charges the budget only after the full string is already allocated.
- `safe_rel` / `symlink_destination` run after the allocation.

## Recommendation
Read the target through a small capped buffer (symlink targets are short), reject oversized symlink payloads, and never `read_to_string` an archive member.
