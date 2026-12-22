---
id: SAFETYDOC-006
bug_class: safety-doc
title: unsafe fn setup_proc has no Safety documentation
location: crates/shellzip-sfx/src/setup.rs:487
function: setup_proc
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "unsafe extern setup_proc has no # Safety section for the dialog procedure and SetupState lParam."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing FFI callback safety documentation on the SFX setup dialog."
---

## Description
`setup_proc` is the setup window's `unsafe extern "system"` dialog procedure. It stores `lparam` as `SetupState`, dispatches draw/command/timer messages, and calls many other undocumented `unsafe fn`s. There is no `# Safety` section.

## Code
```rust
    pub(super) unsafe extern "system" fn setup_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> isize {
```

## Data flow
- **Source:** `DialogBoxIndirectParamW` / `CreateDialogIndirectParamW`.
- **Sink:** `setup_proc`.
- **Validation:** `WM_INITDIALOG` ignores `lparam == 0`; no safety docs.

## Reachability trace
`show` -> `setup_proc`

## Impact
The dialog-proc and `SetupState` pointer contract is undocumented.

## Mitigations checked
- Module allows `unsafe_op_in_unsafe_fn`; inner operations are not individually documented either.

## Recommendation
Add `# Safety` for the Win32 dialog procedure and the `SetupState` `lParam`.
