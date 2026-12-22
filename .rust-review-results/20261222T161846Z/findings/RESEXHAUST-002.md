---
id: RESEXHAUST-002
bug_class: resource-exhaustion
title: Hashed tar listing copies each payload with unbounded io::copy
location: crates/shellzip-core/src/extractor/tar.rs:63
function: list_tar
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "Hashed tar listing io::copy of every file payload has no Budget; ZIP hashed listing uses hash_capped."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote tar bomb listed with hashing fully decodes every member without 64 GiB / ratio caps."
---

## Description
When `hash` is true (`szip lt -htb`), `list_tar` streams every file member through `std::io::copy` into CRC32 and BLAKE2sp writers. There is no `Budget`, no declared-size check, and no ratio check. ZIP hashed listing uses `hash_capped` with the default 64 GiB / ratio caps.

## Code
```rust
        if hash && listed.kind == EntryKind::File {
            let mut crc = CrcWriter::new();
            let mut blake = Blake2spWriter::new();
            {
                let mut fan = Fanout {
                    left: &mut crc,
                    right: &mut blake,
                };
                std::io::copy(&mut entry, &mut fan)
                    .map_err(|err| Error::io(listed.path.clone(), err))?;
            }
```

## Data flow
- **Source:** Compressed or plain tar supplied to `list_with(..., ListOpts { blake2sp: true })`
- **Sink:** `std::io::copy` at `crates/shellzip-core/src/extractor/tar.rs:63`
- **Validation:** None. Contrast `zip::hash_capped`, which calls `budget.reserve` and `copy_limited`.

## Reachability trace
`szip lt -htb` → `list_technical` → `list_with` → `Opened::read_entries(true)` → `list_tar(..., hash=true)`

## Impact
A tar bomb listed with hashing fully decodes every member. CPU and time are unbounded relative to packed size.

## Mitigations checked
- `test_tar` uses `copy_limited` and `Budget`. Hashed listing does not.
- Hash writers discard bytes, so disk is not filled, but decode work is still unbounded.

## Recommendation
Replace `io::copy` with `copy_limited` and a shared `Budget` for the archive, matching `hash_capped`.
