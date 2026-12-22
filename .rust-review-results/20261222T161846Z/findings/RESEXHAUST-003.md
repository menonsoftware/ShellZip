---
id: RESEXHAUST-003
bug_class: resource-exhaustion
title: Hashed single-file gzip/zstd/xz/bzip2 listing decodes the whole stream without a budget
location: crates/shellzip-core/src/extractor/tar.rs:219
function: list_single
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "list_single hash=true io::copy of gzip/zstd/xz/bzip2 has no Budget; test/extract/copy_single are capped."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote single-file compression bomb listed with hashing expands without ShellZip limits."
---

## Description
`list_single(..., hash=true)` opens the compressed stream and `std::io::copy`s the entire decoded payload into hashers. `test_single` / `extract_single` / `copy_single` use `Budget` and `copy_limited`. Listing with hash does not.

## Code
```rust
        let (size, crc32, blake2sp) = if hash {
            let mut input = open_input(path, compression)?;
            let mut crc = CrcWriter::new();
            let mut blake = Blake2spWriter::new();
            {
                let mut fan = Fanout {
                    left: &mut crc,
                    right: &mut blake,
                };
            std::io::copy(&mut input, &mut fan).map_err(|err| Error::io(name.clone(), err))?;
            }
```

## Data flow
- **Source:** `.gz` / `.zst` / `.xz` / `.bz2` that is not a tar (`Opened::read_entries(true)`)
- **Sink:** `std::io::copy` at `crates/shellzip-core/src/extractor/tar.rs:219`
- **Validation:** None on this branch. The non-hash branch only reads gzip ISIZE / zstd content size from headers.

## Reachability trace
`szip lt -htb file.gz` → `list_with` → `Opened::read_entries(true)` → `list_single(..., hash=true)`

## Impact
A classic gzip/zstd bomb listed with hashing expands without the 64 GiB or ratio cap.

## Mitigations checked
- `copy_single` and `test_single` apply `Budget`. This listing path does not.
- Without `-htb`, listing does not decode the payload.

## Recommendation
Hash through `copy_limited` with `Budget::for_archive` and the default read limits.
