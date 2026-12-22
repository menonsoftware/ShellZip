---
id: SAFETYDOC-019
bug_class: safety-doc
title: setup show DialogBoxIndirectParamW has no SAFETY comment
location: crates/shellzip-sfx/src/setup.rs:452
function: show
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "setup show DialogBoxIndirectParamW has no SAFETY comment for template pointer and SetupState lParam."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on the setup dialog FFI call."
---

## Description
`show` passes a DWORD template pointer and `from_mut(state)` into `DialogBoxIndirectParamW` with no `// SAFETY:` comment.

## Code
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
- **Source:** `setup_template` words and stack `SetupState`.
- **Sink:** `show`.
- **Validation:** instance null check; no safety docs.

## Reachability trace
`setup::run` -> `show`

## Impact
Undocumented dialog FFI invariants, including the `SetupState` pointer lifetime.

## Mitigations checked
- Windows unit test creates the setup dialog.
- No `// SAFETY:` comment.

## Recommendation
Document template alignment and that `state` remains live and unaliased for the modal call.
