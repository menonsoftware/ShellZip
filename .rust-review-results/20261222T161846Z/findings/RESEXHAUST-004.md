---
id: RESEXHAUST-004
bug_class: resource-exhaustion
title: Tar extract skips unselected members with unbounded io::copy
location: crates/shellzip-core/src/extractor/tar.rs:135
function: extract_tar
confidence: High
worker: worker-7
fp_verdict: TRUE_POSITIVE
fp_rationale: "extract_tar skips unselected, hard-link, unsupported, and overwrite-skip members with unbounded io::copy; selected files use copy_limited."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote tar bomb in an unselected or skipped member expands during extract without --max-size/--max-ratio."
---

## Description
`extract_tar` applies `budget.reserve` only after a member is selected. Empty names and names rejected by `selected` are discarded with `std::io::copy(..., sink)`. The same unbounded copy is used for hard links, unsupported types, and overwrite skips in `extract_regular`. A compressed tar can therefore expand without the extract caps whenever the bomb member is not written.

## Code
```rust
        if name.is_empty() || !selected(&name) {
            std::io::copy(&mut entry, &mut std::io::sink()).map_err(|err| Error::io(name, err))?;
            continue;
        }
        // ...
            EntryType::Link => {
                std::io::copy(&mut entry, &mut std::io::sink())
                    .map_err(|err| Error::io(name.clone(), err))?;
```

```rust
        Destination::Skip => {
            std::io::copy(entry, &mut std::io::sink())
                .map_err(|err| Error::io(name.to_string(), err))?;
```

## Data flow
- **Source:** Tar archive plus extract filters (`includes` / `exact_paths`) or overwrite skip
- **Sink:** `std::io::copy` to `io::sink` at `tar.rs:135`, `:167`, `:190`, `:195`, `:329`
- **Validation:** Selected regular files use `copy_limited`. Skipped members do not.

## Reachability trace
`szip x archive.tar.gz only-this.txt` → `extract` → `extract_tar` → skip copy of every other member

## Impact
An attacker places a decompression bomb in an unselected or skipped member. Extract burns CPU without hitting `--max-size` / `--max-ratio`.

## Mitigations checked
- `copy_tar_index` skips with `copy_limited`, but still constructs a fresh `Budget` per skipped member (see RESEXHAUST-005).
- Selected writes are capped. Skip paths are not.

## Recommendation
Skip with `copy_limited` and the same archive-wide `Budget` used for written members.
