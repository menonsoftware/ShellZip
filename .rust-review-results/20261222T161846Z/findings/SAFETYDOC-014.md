---
id: SAFETYDOC-014
bug_class: safety-doc
title: GetIconLocation raw out-pointer writes have no SAFETY comment
location: crates/shellzip-shell/src/windows_ext.rs:281
function: GetIconLocation
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "GetIconLocation writes through piindex/pwflags with null checks but no SAFETY comment."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on COM out-parameter writes."
---

## Description
`GetIconLocation` writes through `piindex` and `pwflags` in an `unsafe` block with no `// SAFETY:` comment.

## Code
```rust
        unsafe {
            if !piindex.is_null() {
                *piindex = 0;
            }
            if !pwflags.is_null() {
                *pwflags = 0;
            }
        }
```

## Data flow
- **Source:** COM out-pointers from Explorer.
- **Sink:** `GetIconLocation`.
- **Validation:** null checks; liveness undocumented.

## Reachability trace
Icon handler -> `GetIconLocation`

## Impact
Missing safety documentation for COM out-parameter writes.

## Mitigations checked
- Null pointers skipped.
- No `// SAFETY:` comment.

## Recommendation
Document that non-null `piindex`/`pwflags` are writable COM out-params.
