---
id: PTRCAST-004
bug_class: pointer-cast
title: Password dialog USERDATA is cast to *mut PasswordSlot and mutated through a raw pointer
location: crates/shellzip-sfx/src/prompt.rs:510
function: accept_password
confidence: High
worker: worker-1
fp_verdict: LIKELY_TP
fp_rationale: "accept_password writes through USERDATA cast to *mut PasswordSlot while show_password_dialog still holds &mut PasswordSlot."
severity: MEDIUM
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Aliasing UB on the SFX password buffer; length is capped, wild pointer requires bogus USERDATA."
---

## Description
`accept_password` loads `GWLP_USERDATA`, casts the integer to `*mut PasswordSlot`, and writes through `(*slot).units` / `(*slot).len`. The only check is non-null. `WM_INITDIALOG` stores whatever `lparam` the message carries. `show_password_dialog` also holds `&mut PasswordSlot` for the duration of the modal dialog, so the raw stores alias that exclusive borrow.

## Code
```rust
    let slot = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut PasswordSlot;
    if !slot.is_null() {
        let len = unsafe {
            GetDlgItemTextW(
                hwnd,
                i32::from(PASSWORD_ID),
                (*slot).units.as_mut_ptr(),
                i32::try_from(PASSWORD_UNITS).unwrap_or(i32::MAX),
            )
        };
        unsafe {
            (*slot).len = len;
        }
    }
```

## Data flow
- **Source:** `std::ptr::from_mut(slot)` passed as the dialog `lParam` (`prompt.rs:448`) and stored on `WM_INITDIALOG` (`prompt.rs:477`).
- **Sink:** integer-to-pointer cast and raw field writes at `prompt.rs:510-521`.
- **Validation:** null check. `GetDlgItemTextW` length is capped at `PASSWORD_UNITS` (1024), which matches the array, but the pointer itself is unchecked.

## Reachability trace
`password()` -> `password_gui` -> `show_password_dialog` -> `password_dialog_proc(WM_COMMAND OK)` -> `accept_password`

## Impact
Aliasing UB on the password buffer; a bogus `USERDATA` is a wild write of up to 1024 UTF-16 units in the SFX process. The buffer holds the archive password.

## Mitigations checked
- Null `USERDATA` skips the copy (used by the template test that passes `lParam = 0`).
- `GetDlgItemTextW` buffer size matches `PasswordSlot.units`.
- No `# Safety` on `accept_password`.

## Recommendation
Store a raw pointer without retaining `&mut slot` across `DialogBoxIndirectParamW`. On OK, prove `USERDATA` equals the slot pointer installed at init before writing.
