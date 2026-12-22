---
id: URAPI-003
bug_class: unsafe-reaching-api
title: Safe password dialog holds &mut PasswordSlot while the proc writes through a raw pointer
location: crates/shellzip-sfx/src/prompt.rs:196
function: password_gui
confidence: High
worker: worker-1
fp_verdict: LIKELY_TP
fp_rationale: "Safe password_gui holds &mut PasswordSlot while accept_password writes through a raw USERDATA pointer."
severity: MEDIUM
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Aliasing UB on the archive password buffer during the modal dialog."
---

## Description
`password_gui` creates a stack `PasswordSlot` and calls `show_password_dialog(&words, &mut slot)`. That function passes `from_mut(slot)` into the dialog while the `&mut PasswordSlot` argument is still live. On OK, `accept_password` writes `(*slot).units` and `(*slot).len` through a raw pointer derived from `GWLP_USERDATA`. The safe password API therefore reaches unsafe mutation that violates the exclusive borrow it still holds.

## Code
```rust
    let mut slot = PasswordSlot {
        units: [0; PASSWORD_UNITS],
        len: 0,
    };
    let code = show_password_dialog(&words, &mut slot)?;
```

```rust
            std::ptr::from_mut(slot) as isize,
```

```rust
                (*slot).units.as_mut_ptr(),
        ...
            (*slot).len = len;
```

## Data flow
- **Source:** stack `PasswordSlot` in `password_gui` (`prompt.rs:192-196`).
- **Sink:** raw stores in `accept_password` (`prompt.rs:510-521`) during `DialogBoxIndirectParamW`.
- **Validation:** `PASSWORD_UNITS` caps the Win32 copy; aliasing of `&mut slot` is not addressed.

## Reachability trace
SFX encrypted extract -> `prompt::password` -> `password_gui` -> `show_password_dialog` -> `accept_password`

## Impact
Aliasing UB on the buffer that holds the archive password. Miscompilation could drop, tear, or skip the password copy.

## Mitigations checked
- Modal dialog keeps `slot` alive until `show_password_dialog` returns.
- `seal_slot` runs after the dialog, when the proc is no longer running.
- Buffer length passed to `GetDlgItemTextW` matches `units`.

## Recommendation
Pass `*mut PasswordSlot` into the dialog and do not retain `&mut slot` across the Win32 call. Use raw writes in the proc, then reborrow after the dialog returns.
