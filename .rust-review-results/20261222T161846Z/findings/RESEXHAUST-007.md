---
id: RESEXHAUST-007
bug_class: resource-exhaustion
title: Hashed RAR listing extracts members to temp files without a Budget
location: crates/shellzip-core/src/extractor/rar.rs:280
function: list_hashed
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "list_hashed extracts every RAR member via take_member with no budget.reserve; test/extract reserve unpacked_size."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote RAR hashed listing can write unbounded decoded bytes to temp and spend unbounded CPU."
---

## Description
`list_rar(..., hash=true)` calls `list_hashed`, which extracts every file member through `take_member` into a temp file and hashes it. There is no `budget.reserve` / `charge`. Members larger than 32 MiB go through UnRAR `extract_to` with no ShellZip size cap. Test and extract reserve `unpacked_size` against `Budget`.

## Code
```rust
        let size = header.entry().unpacked_size;
        let staged = std::env::temp_dir().join(format!(
            "szip-rar-hash-{}-{}.bin",
            std::process::id(),
            entries.len()
        ));
        archive = match take_member(header, &staged, size, password.is_some()) {
```

```rust
    if size > DECODE_IN_MEMORY {
        return header
            .extract_to(dest)
            .map_err(|err| map_unrar(err, had_password));
    }
    let (bytes, next) = header.read().map_err(|err| map_unrar(err, had_password))?;
```

## Data flow
- **Source:** Untrusted RAR listed with BLAKE2sp
- **Sink:** `take_member` from `list_hashed` at `crates/shellzip-core/src/extractor/rar.rs:280`
- **Validation:** Listing without hash only walks headers. Hashed listing trusts UnRAR and declared size with no `Budget`.

## Reachability trace
`szip lt -htb archive.rar` → `list_rar(..., hash=true)` → `list_hashed` → `take_member`

## Impact
Hashed listing can write unbounded decoded bytes into the temp directory and spend unbounded CPU. A declared size of 32 MiB or less also loads the member into memory via `header.read()`.

## Mitigations checked
- `test_rar` / `extract_rar` call `budget.reserve`.
- `DECODE_IN_MEMORY` (32 MiB) only chooses memory vs `extract_to`; it is not an archive-wide cap.
- `refuse_multipart` does not limit single-volume bombs.

## Recommendation
Reserve and charge each hashed member against `Budget` before `take_member`, and refuse members whose declared size exceeds the remaining cap.
