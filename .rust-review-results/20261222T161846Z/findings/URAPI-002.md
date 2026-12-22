---
id: URAPI-002
bug_class: unsafe-reaching-api
title: Safe setup::run holds &mut SetupState while the dialog proc aliases it
location: crates/shellzip-sfx/src/setup.rs:339
function: run
confidence: High
worker: worker-1
fp_verdict: LIKELY_TP
fp_rationale: "Safe setup::run holds &mut SetupState across DialogBoxIndirectParamW while state_mut materializes another &mut to the same object."
severity: MEDIUM
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Aliasing UB on every SFX setup-window interaction; allocation stays live because the dialog is modal."
---

## Description
`run` is a safe `pub(crate)` entry. It builds `SetupState` on the stack and calls `show(&mut state)`. `show` converts that reference to a raw pointer for `DialogBoxIndirectParamW` but the `&mut SetupState` remains live for the whole modal dialog. `setup_proc` then calls `state_mut`, which materializes another `&mut SetupState` to the same object. Two overlapping exclusive borrows are undefined behaviour. The safe API does not enforce the aliasing precondition the unsafe dialog code relies on.

## Code
```rust
        let shown = show(&mut state);
```

```rust
    fn show(state: &mut SetupState) -> Result<isize, Error> {
        ...
                Some(setup_proc),
                std::ptr::from_mut(state) as isize,
```

```rust
            Some(unsafe { &mut *ptr })
```

## Data flow
- **Source:** stack `SetupState` in `run` (`setup.rs:323-339`).
- **Sink:** `state_mut` `&mut *ptr` while `show`'s `&mut state` is still borrowed (`setup.rs:440-458`, `478-483`).
- **Validation:** none. The dialog is modal, so the stack frame stays alive, but liveness is not the same as unique `&mut`.

## Reachability trace
`shellzip-sfx` `main` -> `setup::run` -> `show` -> `setup_proc` -> `state_mut`

## Impact
Stacked-Borrows / Tree-Borrows violation on every setup-window interaction (browse, extract, paint, timer). In optimized builds this can miscompile field reads/writes of destination, password, and worker state.

## Mitigations checked
- Modal `DialogBoxIndirectParamW` keeps `state` alive until the proc returns.
- `finish_worker` runs after `show` returns.
- Lifetime of the allocation is OK; uniqueness of `&mut` is not.

## Recommendation
Change `show` to take `*mut SetupState` created once, and do not keep a Rust `&mut` to `state` across the dialog. Access fields through raw pointers or `UnsafeCell`.
