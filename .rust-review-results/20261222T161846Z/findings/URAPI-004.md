---
id: URAPI-004
bug_class: unsafe-reaching-api
title: Safe DllGetClassObject dereferences caller-supplied raw COM pointers
location: crates/shellzip-shell/src/windows_ext.rs:645
function: DllGetClassObject
confidence: Medium
worker: worker-1
fp_verdict: LIKELY_TP
fp_rationale: "Safe DllGetClassObject dereferences rclsid and forwards riid/ppv; COM callers must pass valid pointers, but the Rust signature does not encode that."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Standard in-proc COM export hazard; Explorer is the normal caller and invalid pointers crash the host."
---

## Description
`DllGetClassObject` is a safe `extern "system"` export (`#[allow(clippy::not_unsafe_ptr_arg_deref)]`). It dereferences `rclsid` after a null check and forwards `riid` and `ppv` to `IClassFactory::query`. The function is callable from Rust as a safe fn with raw pointer arguments. COM callers (the Windows loader / `CoGetClassObject`) are expected to pass valid pointers; the safe signature does not encode that precondition. A dangling or unaligned `rclsid` is UB.

## Code
```rust
#[unsafe(no_mangle)]
#[allow(clippy::not_unsafe_ptr_arg_deref)] // COM export; the shell owns the pointers
extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> HRESULT {
    if rclsid.is_null() {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let clsid = unsafe { *rclsid };
    ...
    unsafe { factory.query(riid, ppv) }
}
```

## Data flow
- **Source:** COM runtime / any process that loads `shellzip_shell.dll` and calls the export (`exports.def`).
- **Sink:** `*rclsid` at line 645; `factory.query(riid, ppv)` at line 653.
- **Validation:** `rclsid` null check only. `riid` and `ppv` are not null-checked here.

## Reachability trace
`CoGetClassObject` / `DllGetClassObject` -> `*rclsid` / `query`

## Impact
Standard in-proc COM export hazard: invalid pointers from a buggy or hostile caller crash the process that loaded the DLL. Explorer is the normal caller.

## Mitigations checked
- Null `rclsid` returns `CLASS_E_CLASSNOTAVAILABLE`.
- Clippy lint is explicitly allowed with a COM comment.
- Export is `PRIVATE` in `exports.def`.

## Recommendation
Keep the COM ABI, but treat the function as an unsafe boundary: null-check `riid`/`ppv`, and document that the pointers must be valid COM out-params. In Rust, an `unsafe extern "system" fn` matches the actual contract.
