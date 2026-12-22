---
id: CARGOLINT-002
bug_class: cargo-lint-config
title: SFX setup module allows unsafe_op_in_unsafe_fn for all Win32 helpers
location: crates/shellzip-sfx/src/setup.rs:277
function: (file-level)
confidence: High
worker: worker-18
fp_verdict: TRUE_POSITIVE
fp_rationale: "SFX setup mod win allows unsafe_op_in_unsafe_fn for all Win32 helpers; edition 2024 lint is suppressed module-wide."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Hardening gap: unsafe operations inside unsafe fn are no longer lint-scoped."
---

## Description
Edition 2024 warns on `unsafe_op_in_unsafe_fn`, which requires an inner `unsafe` block around each unsafe operation even inside `unsafe fn`. The Windows setup UI module turns that lint off for the whole `mod win`. Helpers such as `style_progress`, `browse_folder`, and `set_text` then call Win32 APIs and pass raw pointers with no inner `unsafe` block, so the compiler no longer marks which lines are the actual unsafe operations.

`shellzip-sfx` already sets `unsafe_code = "deny"` and uses per-function `#[allow(unsafe_code)]`. Allowing `unsafe_op_in_unsafe_fn` on the module undoes the other half of that hygiene.

## Code
```276:278:crates/shellzip-sfx/src/setup.rs
#[cfg(windows)]
#[allow(unsafe_code, unsafe_op_in_unsafe_fn)]
mod win {
```

```563:571:crates/shellzip-sfx/src/setup.rs
    #[allow(unsafe_code)]
    unsafe fn style_progress(bar: HWND) {
        if bar.is_null() {
            return;
        }
        let empty = [0u16];
        let _ = SetWindowTheme(bar, empty.as_ptr(), empty.as_ptr());
        SendMessageW(bar, PBM_SETBARCOLOR, 0, RUST_BAR as isize);
    }
```

## Data flow
N/A — file-level finding (no attacker-controlled data flow)

## Reachability trace
N/A — file-level finding (no attacker-controlled data flow)

## Impact
Unsafe Win32 calls in the SFX setup dialog are no longer visually or lint-scoped. A later edit can add a dereference, transmute, or pointer write in an `unsafe fn` without an `unsafe` block, and neither rustc nor CI clippy (`-D warnings`) will flag it. The stub extracts attacker-controlled archives after this UI runs.

## Mitigations checked
- Workspace does not set `unsafe_op_in_unsafe_fn`; edition 2024 still warns by default, and CI uses `-D warnings`.
- The module-level `allow` suppresses that warning for every function in `mod win`.
- Some functions in the same module still wrap operations in `unsafe { }` (for example `state_mut` and `setup_proc`), showing the inner-block style is already used in places.
- `prompt.rs` in the same crate does not allow `unsafe_op_in_unsafe_fn`.

## Recommendation
Remove `unsafe_op_in_unsafe_fn` from the module allow. Keep `#[allow(unsafe_code)]` only where FFI is required, and wrap each Win32 call or pointer dereference in an `unsafe` block with a `// SAFETY:` comment. Optionally set `unsafe_op_in_unsafe_fn = "deny"` in `[workspace.lints.rust]`.
