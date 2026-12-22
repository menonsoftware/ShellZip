---
id: SAFETYDOC-018
bug_class: safety-doc
title: show_password_dialog DialogBoxIndirectParamW has no SAFETY comment
location: crates/shellzip-sfx/src/prompt.rs:442
function: show_password_dialog
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "show_password_dialog DialogBoxIndirectParamW has no SAFETY comment covering template alignment and slot lifetime."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on the password dialog FFI call."
---

## Description
`show_password_dialog` casts a `Vec<u32>` template to `*const DLGTEMPLATE` and passes a `PasswordSlot` pointer as `lParam` with no `// SAFETY:` comment covering alignment, template layout, or slot lifetime.

## Code
```rust
    let code = unsafe {
        DialogBoxIndirectParamW(
            instance,
            template.as_ptr().cast::<DLGTEMPLATE>(),
            std::ptr::null_mut(),
            Some(password_dialog_proc),
            std::ptr::from_mut(slot) as isize,
        )
    };
```

## Data flow
- **Source:** in-memory password dialog template and stack slot.
- **Sink:** `show_password_dialog`.
- **Validation:** `dword_words` 4-byte-aligns the template; tests check `DialogBox` accepts it. No `// SAFETY:` comment.

## Reachability trace
`password_gui` -> `show_password_dialog`

## Impact
Undocumented FFI invariants for the indirect dialog template and slot pointer.

## Mitigations checked
- Template is built as DWORD words.
- Unit test creates the dialog on Windows.
- No `// SAFETY:` comment.

## Recommendation
Document DWORD alignment, `DLGTEMPLATE` layout, and that `slot` outlives the modal dialog.
