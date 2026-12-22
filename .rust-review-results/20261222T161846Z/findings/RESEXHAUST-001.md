---
id: RESEXHAUST-001
bug_class: resource-exhaustion
title: Tar listing walks compressed streams with no uncompressed-byte or ratio cap
location: crates/shellzip-core/src/extractor/tar.rs:49
function: list_tar
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "list_tar walks every member and skipped payload with no Budget; extract/test caps are not wired into listing."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote compressed tar bomb burns CPU and grows the entries vector during szip l / GUI open."
---

## Description
`list_tar` opens gzip/zstd/xz/bzip2 wrappers and iterates every tar member. Dropping or hashing a member still reads its payload so the iterator can reach the next header. Extract and test apply `Budget` (`max_bytes` / `max_ratio`); listing does not. A small compressed tar can expand without bound while `szip l`, the GUI open path, delete/rename listing, and SFX `list` run.

## Code
```rust
pub fn list_tar(path: &Path, compression: Compression, hash: bool) -> Result<Vec<Entry>, Error> {
    let mut archive = Archive::new(open_input(path, compression)?);
    let mut entries = Vec::new();
    for entry in archive
        .entries()
        .map_err(|err| Error::io(format!("read {}", path.display()), err))?
    {
        let mut entry = entry.map_err(|err| Error::io(format!("read {}", path.display()), err))?;
        let mut listed = tar_entry(&mut entry)?;
        if hash && listed.kind == EntryKind::File {
            // ...
                std::io::copy(&mut entry, &mut fan)
```

## Data flow
- **Source:** User-supplied `.tar`, `.tar.gz`, `.tar.zst`, `.tar.xz`, `.tar.bz2` (`Opened::read_entries` → `list_tar`)
- **Sink:** `archive.entries()` / payload skip inside the `tar` crate (`crates/shellzip-core/src/extractor/tar.rs:49`)
- **Validation:** None on the list path. `Budget::for_archive` is used only by `test_tar` / `extract_tar`.

## Reachability trace
`szip l` / GUI `list_archive` / `ops::list_with` → `Opened::read_entries` → `list_tar`

## Impact
Remote or local attacker supplies a decompression bomb. Listing burns CPU for as long as the stream expands and can fill memory with an unbounded `entries` vector. The documented 64 GiB / 1_000_000:1 extract caps never run.

## Mitigations checked
- Extract/test budgets exist and are not wired into `list_tar`.
- ZIP listing hashes through `hash_capped`; tar listing does not.
- `open_input` uses a 256 KiB `BufReader` only; that does not limit decoded size.

## Recommendation
Drive tar listing through the same `Budget` used by test/extract, abort when the cap is hit, and cap member count / name length before pushing onto `entries`.
