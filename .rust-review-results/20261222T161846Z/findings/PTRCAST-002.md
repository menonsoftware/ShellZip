---
id: PTRCAST-002
bug_class: pointer-cast
title: GWLP_USERDATA integer is cast to *mut SetupState and reborrowed as &'static mut
location: crates/shellzip-sfx/src/setup.rs:479
function: state_mut
confidence: High
worker: worker-1
fp_verdict: LIKELY_TP
fp_rationale: "state_mut casts GWLP_USERDATA to *mut SetupState and returns &'static mut while show still holds &mut SetupState across the modal dialog."
severity: MEDIUM
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Stacked-borrows aliasing on every SFX setup interaction; practical miscompile is theoretical, wild USERDATA requires a crafted message."
---

## Description
`state_mut` loads `GWLP_USERDATA` as an integer, casts it to `*mut SetupState`, and returns `&'static mut SetupState`. The only check is non-null. The `'static` lifetime is false: the `SetupState` lives on the stack in `run` for the duration of the modal dialog. Any stale or injected `USERDATA` value is treated as a live exclusive reference. Creating `&mut` from that pointer also aliases the `&mut SetupState` that `show` holds across `DialogBoxIndirectParamW`.

`WM_INITDIALOG` stores `lparam` from the dialog manager, which is the intended path. Window messages can also be posted; a non-zero bogus `USERDATA` is dereferenced with no provenance or type check.

## Code
```rust
    unsafe fn state_mut(hwnd: HWND) -> Option<&'static mut SetupState> {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut SetupState;
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { &mut *ptr })
        }
    }
```

```rust
        let code = unsafe {
            DialogBoxIndirectParamW(
                instance,
                words.as_ptr().cast::<DLGTEMPLATE>(),
                std::ptr::null_mut(),
                Some(setup_proc),
                std::ptr::from_mut(state) as isize,
            )
        };
```

## Data flow
- **Source:** `std::ptr::from_mut(state)` stored via `SetWindowLongPtrW` on `WM_INITDIALOG` (`setup.rs:458`, `497`).
- **Sink:** `as *mut SetupState` and `&mut *ptr` at `setup.rs:479-483`.
- **Validation:** null check only. No lifetime tied to the dialog, no `UnsafeCell`, `'static` is not justified.

## Reachability trace
`shellzip-sfx` `main` -> `setup::run` -> `show` -> `DialogBoxIndirectParamW` -> `setup_proc` -> `state_mut`

## Impact
Aliasing `&mut` and a fabricated `'static` exclusive borrow are undefined behaviour under Rust's aliasing model. A wrong pointer is a wild write through `SetupState` fields (password, destination, worker handles) in the self-extractor process.

## Mitigations checked
- Null check prevents the zero `lParam` used by the template unit test.
- Comment on `state_mut` says the dialog stores the pointer for its lifetime, but the returned reference is `'static` and `show` still holds `&mut state`.
- No `// SAFETY:` / `# Safety` documentation.

## Recommendation
Keep the state pointer as `*mut SetupState` (or `NonNull`) and use raw access / `UnsafeCell`. Do not hold `&mut SetupState` across the modal dialog. Do not return `&'static mut`. Tie any temporary borrow to the dialog invocation.
