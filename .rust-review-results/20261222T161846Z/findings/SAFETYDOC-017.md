---
id: SAFETYDOC-017
bug_class: safety-doc
title: packaged_identity GetCurrentPackageFullName calls have no SAFETY comments
location: crates/shellzip-gui/src/package.rs:28
function: packaged_identity
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "packaged_identity GetCurrentPackageFullName unsafe blocks have allow comments but no SAFETY comments; two-call buffer pattern matches the API."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comments on currently structured Win32 package-identity calls."
---

## Description
The GUI package-identity probe wraps two `GetCurrentPackageFullName` calls in `unsafe` with only `allow(unsafe_code)` comments, not `// SAFETY:` comments. The second call passes `PWSTR(buffer.as_mut_ptr())` whose length must match the in/out `length` from the probe.

## Code
```rust
        unsafe {
            GetCurrentPackageFullName(&mut length, None)
        }
    ...
        unsafe {
            GetCurrentPackageFullName(&mut length, Some(PWSTR(buffer.as_mut_ptr())))
        }
```

## Data flow
- **Source:** Win32 package identity of the current process (not archive bytes).
- **Sink:** `packaged_identity`.
- **Validation:** `APPMODEL_ERROR_NO_PACKAGE`, `length == 0`, and non-zero status handled. Buffer is `vec![0u16; length as usize]`. No `// SAFETY:` comments.

## Reachability trace
GUI startup -> `is_packaged` -> `packaged_identity`

## Impact
The Win32 buffer-length invariant is undocumented. The two-call pattern matches the API if `length` is stable.

## Mitigations checked
- Status checked after the fill call.
- NUL scan uses `position` with fallback to `buffer.len()`.
- No `// SAFETY:` comments.

## Recommendation
Add `// SAFETY:` comments that `length` and `buffer` satisfy `GetCurrentPackageFullName`.
