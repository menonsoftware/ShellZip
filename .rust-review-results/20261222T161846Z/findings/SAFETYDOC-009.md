---
id: SAFETYDOC-009
bug_class: safety-doc
title: module_instance reads static mut MODULE with no SAFETY comment
location: crates/shellzip-shell/src/windows_ext.rs:66
function: module_instance
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "module_instance reads static mut MODULE with no SAFETY comment; race analysis is STATICMUT-001."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on the static mut HINSTANCE read."
---

## Description
`module_instance` is a safe function that reads `static mut MODULE` inside `unsafe { MODULE }` with no `// SAFETY:` comment. The write happens in `DllMain`. The read assumes the load is data-race-free and that `HINSTANCE` is a plain copy.

## Code
```rust
static mut MODULE: HINSTANCE = HINSTANCE(std::ptr::null_mut());
...
pub(crate) fn module_instance() -> HINSTANCE {
    unsafe { MODULE }
}
```

## Data flow
- **Source:** `DllMain(DLL_PROCESS_ATTACH)` stores `module`.
- **Sink:** `module_instance` read.
- **Validation:** none documented.

## Reachability trace
`sibling_shellzip_exe` / `explorer_command` -> `module_instance`

## Impact
Missing documentation of the `static mut` initialization invariant. Concurrent-access analysis belongs to the data-race cluster; this finding is the absent safety comment.

## Mitigations checked
- `DllMain` writes only on `DLL_PROCESS_ATTACH`.
- No `// SAFETY:` comment.

## Recommendation
Replace `static mut` with `OnceLock`/`AtomicPtr`. Until then, document why the read is race-free.
