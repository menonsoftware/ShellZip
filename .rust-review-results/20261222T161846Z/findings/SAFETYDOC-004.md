---
id: SAFETYDOC-004
bug_class: safety-doc
title: unsafe fn accept_password has no Safety documentation
location: crates/shellzip-sfx/src/prompt.rs:505
function: accept_password
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "unsafe fn accept_password has no # Safety section for hwnd/USERDATA invariants."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing Safety documentation on the password dialog slot write."
---

## Description
`accept_password` is an `unsafe fn` that casts `GWLP_USERDATA` to `*mut PasswordSlot` and writes the password buffer. It has no `# Safety` section describing the required `hwnd` and slot pointer invariants.

## Code
```rust
unsafe fn accept_password(hwnd: windows_sys::Win32::Foundation::HWND) {
    ...
    let slot = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut PasswordSlot;
```

## Data flow
- **Source:** password dialog `USERDATA`.
- **Sink:** `accept_password`.
- **Validation:** null check; `allow` comment only.

## Reachability trace
`password_dialog_proc` -> `accept_password`

## Impact
Callers are not told that `USERDATA` must be the live `PasswordSlot` installed at init.

## Mitigations checked
- `#[allow(unsafe_code)]` comment says the function reads the password edit; that is not a `# Safety` contract.

## Recommendation
Add `# Safety` for `hwnd` and the `PasswordSlot` pointer, plus `// SAFETY:` on each raw access.
