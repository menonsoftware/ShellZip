---
id: SAFETYDOC-002
bug_class: safety-doc
title: unsafe fn state_mut has no Safety documentation
location: crates/shellzip-sfx/src/setup.rs:478
function: state_mut
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "unsafe fn state_mut has no # Safety section; protocol hardening gap for missing safety docs."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing Safety documentation on SFX USERDATA reborrow; aliasing defect filed as PTRCAST-002/URAPI-002."
---

## Description
`state_mut` is an `unsafe fn` that returns `&'static mut SetupState` from `GWLP_USERDATA`. It has no `# Safety` section. Callers must guarantee the stored pointer is a live, uniquely borrowed `SetupState`. That contract is not written down, and `show` currently keeps another `&mut SetupState` alive.

## Code
```rust
    #[allow(unsafe_code)] // the dialog stores this pointer for its lifetime
    unsafe fn state_mut(hwnd: HWND) -> Option<&'static mut SetupState> {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut SetupState;
```

## Data flow
- **Source:** dialog `USERDATA` pointer installed in `setup_proc`.
- **Sink:** `state_mut` dereference.
- **Validation:** null check; no safety docs.

## Reachability trace
`setup_proc` -> `state_mut`

## Impact
Missing `# Safety` docs on an `unsafe fn` whose return type overstates the lifetime.

## Mitigations checked
- Same-line `allow` comment mentions dialog lifetime but is not a `# Safety` section.
- No `// SAFETY:` on the inner `unsafe` blocks.

## Recommendation
Document the required `hwnd`/`USERDATA` invariants in `# Safety`, drop `'static`, and add `// SAFETY:` on each dereference.
