---
id: SAFETYDOC-005
bug_class: safety-doc
title: unsafe fn password_dialog_proc has no Safety documentation
location: crates/shellzip-sfx/src/prompt.rs:462
function: password_dialog_proc
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "unsafe extern password_dialog_proc has no # Safety section for the dialog-proc ABI and lParam slot pointer."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing FFI callback safety documentation."
---

## Description
`password_dialog_proc` is an `unsafe extern "system" fn` used as a Win32 dialog procedure. It stores `lparam` as `USERDATA` and calls `accept_password`. There is no `# Safety` section for the dialog-proc contract (`hwnd` live, `WM_INITDIALOG` `lparam` is the `PasswordSlot` pointer).

## Code
```rust
unsafe extern "system" fn password_dialog_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> isize {
```

## Data flow
- **Source:** `DialogBoxIndirectParamW` callback.
- **Sink:** `password_dialog_proc`.
- **Validation:** none documented.

## Reachability trace
`show_password_dialog` -> `password_dialog_proc`

## Impact
FFI callback safety requirements are undocumented.

## Mitigations checked
- `allow` comment only says "dialog procedure is FFI".

## Recommendation
Add `# Safety` covering the dialog procedure ABI and the `lParam` slot pointer.
