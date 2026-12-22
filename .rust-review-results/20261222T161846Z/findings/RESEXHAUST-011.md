---
id: RESEXHAUST-011
bug_class: resource-exhaustion
title: Tar GNU longname and PAX headers are read fully into memory while listing
location: crates/shellzip-core/src/extractor/tar.rs:50
function: list_tar
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "tar Archive::entries materializes GNU/PAX extension members with read_all/read_to_end; ShellZip never caps extension-header size."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote tar can declare a multi-gigabyte longname and exhaust memory during list or extract before payload Budget runs."
---

## Description
`list_tar` (and every other tar iterator in this crate) calls `tar::Archive::entries()`. The `tar` crate materializes GNU longname, GNU longlink, and PAX extension members with `EntryFields::read_all()`, which `read_to_end`s the member. `with_capacity` is capped at 128 KiB, but the vector then grows to the declared member size. ShellZip never caps extension-header size. A compressed tar can declare a multi-gigabyte longname and expand it during listing, before any extract `Budget` runs.

## Code
```rust
    for entry in archive
        .entries()
        .map_err(|err| Error::io(format!("read {}", path.display()), err))?
```

Third-party sink reached from that call (`tar-0.4.46`):
```rust
                gnu_longname = Some(EntryFields::from(entry).read_all()?);
// ...
    pub fn read_all(&mut self) -> io::Result<Vec<u8>> {
        let cap = cmp::min(self.size, 128 * 1024);
        let mut v = Vec::with_capacity(cap as usize);
        self.read_to_end(&mut v).map(|_| v)
    }
```

## Data flow
- **Source:** Tar header type GNU longname/longlink or PAX, with attacker-controlled size
- **Sink:** `archive.entries()` in `list_tar` (`tar.rs:50`); same iterator in `test_tar`, `extract_tar`, `copy_tar_index`
- **Validation:** None in ShellZip. Extract `budget.reserve` runs only after the entry (and its extension headers) have already been parsed.

## Reachability trace
`szip l archive.tar.gz` → `list_tar` → `Archive::entries` → `read_all`

## Impact
Memory exhaustion while listing or extracting a crafted tar. Combined with gzip/zstd wrappers, a small file can allocate a huge name buffer.

## Mitigations checked
- Extract budgets apply to regular payloads after the entry is yielded.
- `safe_rel` limits path *shape*, not the bytes allocated to store the name.
- The tar crate comment says it tries not to preallocate wildly; `read_to_end` still grows without a hard cap.

## Recommendation
Reject tar extension headers above a small name/PAX cap before reading them, or wrap the tar reader so decoded bytes count against `Budget` during header parsing as well as payload copy.
