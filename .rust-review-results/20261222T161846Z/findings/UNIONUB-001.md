---
id: UNIONUB-001
bug_class: union-ub
title: STGMEDIUM hGlobal union field read without checking tymed
location: crates/shellzip-shell/src/windows_ext.rs:589
function: read_drop_files
confidence: Medium
worker: worker-3
fp_verdict: LIKELY_TP
fp_rationale: "read_drop_files reads medium.u.hGlobal without checking tymed; a non-conforming IDataObject can return another STGMEDIUM arm."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local COM client can make the Explorer DLL GlobalLock inactive union bits and parse them as DROPFILES."
---

## Description
After `IDataObject::GetData`, `read_drop_files` reads `medium.u.hGlobal` without inspecting `medium.tymed`. In the `windows` crate, `STGMEDIUM.u` is a C union (`hBitmap`, `hGlobal`, `pstm`, `pstg`, `lpszFileName`, …). Reading the `hGlobal` arm is valid only when `tymed == TYMED_HGLOBAL`.

`FORMATETC.tymed` is set to `TYMED_HGLOBAL`, so a conforming data object should return that medium. `GetData` success does not prove the returned `tymed`. A non-conforming or malicious `IDataObject` can return `S_OK` with `TYMED_ISTREAM`, `TYMED_ISTORAGE`, `TYMED_NULL`, or another arm. The subsequent `GlobalLock(hglobal)` then treats whatever bits sit in the inactive union field as an `HGLOBAL`.

## Code
```rust
    let fmt = FORMATETC {
        cfFormat: CF_HDROP,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let medium = unsafe { data.GetData(&fmt)? };
    let hglobal = unsafe { medium.u.hGlobal };
    let ptr = unsafe { GlobalLock(hglobal) };
```

## Data flow
- **Source:** `IDataObject::GetData` result (`crates/shellzip-shell/src/windows_ext.rs:588`), including `STGMEDIUM.tymed` and the active union arm, supplied by the COM caller.
- **Sink:** `unsafe { medium.u.hGlobal }` (`windows_ext.rs:589`).
- **Validation:** request asks only for `TYMED_HGLOBAL`. The returned `medium.tymed` is never compared. There is no check that `hGlobal` is non-null before `GlobalLock` (null happens to fail `GlobalLock`, which is not a tymed check).

## Reachability trace
`DllGetClassObject` -> `IClassFactory::CreateInstance` -> `IShellExtInit::Initialize` -> `read_drop_files` -> `medium.u.hGlobal`

## Impact
Union-field read of an inactive `STGMEDIUM` variant is Rust UB. Practically, the code may `GlobalLock` an `IStream`/`IStorage` pointer or uninitialized handle bits, then parse that memory as `DROPFILES` (see BOF-001). In the Explorer in-proc server this is a crash or memory-safety failure triggered by a crafted data object.

## Mitigations checked
- `FORMATETC` requests `TYMED_HGLOBAL` only; COM does not require the callee to honor that on the returned medium without a caller-side `tymed` check.
- `GetData` error is propagated; success is treated as “this is an HGLOBAL”.
- No `tymed` match, no `ReleaseStgMedium` visible at this site (release may be left to `STGMEDIUM` drop in the `windows` crate).
- No `// SAFETY:` comment on the union read.

## Recommendation
After `GetData`, require `medium.tymed == TYMED_HGLOBAL.0 as u32` and a non-null `hGlobal` before `GlobalLock`. On mismatch, release the medium and return an error. Keep the union read in `unsafe` only after that check.
