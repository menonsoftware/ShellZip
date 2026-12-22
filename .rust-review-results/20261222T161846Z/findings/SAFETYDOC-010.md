---
id: SAFETYDOC-010
bug_class: safety-doc
title: write_wide copy_nonoverlapping has no SAFETY comment
location: crates/shellzip-shell/src/windows_ext.rs:552
function: write_wide
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "write_wide copy_nonoverlapping has no SAFETY comment; dest/cch come from COM GetIconLocation."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment; copy length is min(wide.len(), cch) with a forced NUL."
---

## Description
`write_wide` copies UTF-16 into a caller `*mut u16` and writes a terminator with `dest.add`. The `unsafe` block has no `// SAFETY:` comment stating that `dest` is valid for `cch` aligned `u16`s.

## Code
```rust
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dest, copy);
        if copy > 0 {
            *dest.add(copy - 1) = 0;
        }
    }
```

## Data flow
- **Source:** `IExtractIconW::GetIconLocation` COM out-buffer `psziconfile` / `cchmax`.
- **Sink:** `write_wide`.
- **Validation:** null `dest` or `cch == 0` rejected; capacity is trusted from COM.

## Reachability trace
`GetIconLocation` -> `write_wide`

## Impact
The COM buffer-length invariant is undocumented.

## Mitigations checked
- `copy = wide.len().min(cch as usize)` and forced NUL.
- No `// SAFETY:` comment.

## Recommendation
Document that `dest` must be writable for `cch` UTF-16 units.
