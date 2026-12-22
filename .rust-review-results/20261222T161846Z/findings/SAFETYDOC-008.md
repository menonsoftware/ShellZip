---
id: SAFETYDOC-008
bug_class: safety-doc
title: DllGetClassObject unsafe dereferences have no SAFETY comments
location: crates/shellzip-shell/src/windows_ext.rs:645
function: DllGetClassObject
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "DllGetClassObject unsafe dereferences have no SAFETY comments; clippy allow is not a SAFETY invariant list."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comments on the COM class-object export."
---

## Description
`DllGetClassObject` dereferences `rclsid` and calls `factory.query(riid, ppv)` in `unsafe` blocks with no `// SAFETY:` comments. The only nearby note is a clippy allow saying the shell owns the pointers.

## Code
```rust
    let clsid = unsafe { *rclsid };
    ...
    unsafe { factory.query(riid, ppv) }
```

## Data flow
- **Source:** COM caller pointers.
- **Sink:** `DllGetClassObject` unsafe blocks.
- **Validation:** `rclsid` null check; no safety docs.

## Reachability trace
COM -> `DllGetClassObject`

## Impact
COM pointer validity requirements are not recorded next to the unsafe operations.

## Mitigations checked
- Null `rclsid` handled.
- Clippy allow comment is not a `// SAFETY:` invariant list.

## Recommendation
Add `// SAFETY:` comments that `rclsid`/`riid`/`ppv` are the COM-provided, aligned, live pointers for this call.
