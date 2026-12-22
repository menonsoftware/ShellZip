---
id: SAFETYDOC-012
bug_class: safety-doc
title: InvokeCommand pici.as_ref has no SAFETY comment
location: crates/shellzip-shell/src/windows_ext.rs:195
function: InvokeCommand
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "InvokeCommand pici.as_ref has no SAFETY comment; null is mapped to E_POINTER."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on COM CMINVOKECOMMANDINFO dereference."
---

## Description
`InvokeCommand` converts a raw `pici` pointer with `as_ref()` inside `unsafe` and has no `// SAFETY:` comment.

## Code
```rust
        let info = unsafe { pici.as_ref() }.ok_or(E_POINTER)?;
```

## Data flow
- **Source:** COM `CMINVOKECOMMANDINFO*`.
- **Sink:** `InvokeCommand`.
- **Validation:** null becomes `E_POINTER`; alignment/liveness undocumented.

## Reachability trace
Explorer -> `InvokeCommand`

## Impact
Missing safety documentation on a COM pointer dereference.

## Mitigations checked
- Null check via `as_ref`.
- No `// SAFETY:` comment.

## Recommendation
Document that COM supplies a live, aligned `CMINVOKECOMMANDINFO`.
