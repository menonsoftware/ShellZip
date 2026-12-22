---
id: SAFETYDOC-013
bug_class: safety-doc
title: IPersistFile::Load PCWSTR to_string has no SAFETY comment
location: crates/shellzip-shell/src/windows_ext.rs:245
function: Load
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "IPersistFile::Load PCWSTR to_string has no SAFETY comment requiring a live NUL-terminated wide path."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on COM path conversion."
---

## Description
`IPersistFile::Load` calls `pszfilename.to_string()` in `unsafe` with no `// SAFETY:` comment requiring a NUL-terminated UTF-16 path.

## Code
```rust
        let path = unsafe { pszfilename.to_string() }.map_err(|_| E_FAIL)?;
```

## Data flow
- **Source:** COM `PCWSTR` filename.
- **Sink:** `Load`.
- **Validation:** UTF-16 conversion error mapped to `E_FAIL`; pointer validity undocumented.

## Reachability trace
Shell icon/persist path -> `IPersistFile::Load`

## Impact
Missing documentation of the `PCWSTR` invariant.

## Mitigations checked
- Conversion error handled.
- No `// SAFETY:` comment.

## Recommendation
Document that `pszfilename` is a live NUL-terminated wide string from COM.
