---
id: SAFETYDOC-011
bug_class: safety-doc
title: write_ansi copy_nonoverlapping has no SAFETY comment
location: crates/shellzip-shell/src/windows_ext.rs:567
function: write_ansi
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "write_ansi copy_nonoverlapping has no SAFETY comment; length arithmetic leaves room for NUL."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on COM ANSI out-buffer write."
---

## Description
`write_ansi` copies bytes into a COM `*mut u8` and writes a NUL at `dest.add(copy)` with no `// SAFETY:` comment.

## Code
```rust
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, copy);
        *dest.add(copy) = 0;
    }
```

## Data flow
- **Source:** `IContextMenu::GetCommandString` `pszname` / `cchmax`.
- **Sink:** `write_ansi`.
- **Validation:** null/`cch == 0` rejected; `copy = min(len, cch - 1)`.

## Reachability trace
`GetCommandString` -> `write_ansi`

## Impact
Undocumented COM output-buffer invariant.

## Mitigations checked
- Length arithmetic leaves room for the NUL.
- No `// SAFETY:` comment.

## Recommendation
Document that `dest` is writable for `cch` bytes.
