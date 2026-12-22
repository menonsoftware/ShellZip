---
id: URAPI-001
bug_class: unsafe-reaching-api
title: Safe IShellExtInit::Initialize parses CF_HDROP without establishing buffer bounds
location: crates/shellzip-shell/src/windows_ext.rs:134
function: Initialize
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "Safe IShellExtInit::Initialize calls safe read_drop_files without tymed/GlobalSize/pFiles/fWide checks; unwrap_or_default does not stop UB inside the parser."
severity: HIGH
attack_vector: Local
exploitability: Reliable
severity_rationale: "Safe COM entry can trigger the unbounded HDROP walk on a malformed data object."
---

## Description
`IShellExtInit::Initialize` is a safe COM trait method. It forwards the shell `IDataObject` to `read_drop_files`, a safe function whose `unsafe` blocks require a locked `HGLOBAL` that contains a complete, aligned, NUL-terminated `DROPFILES` list. `Initialize` does not check `tymed`, `GlobalSize`, `pFiles`, or `fWide`. Failure is mapped to an empty file list via `unwrap_or_default()`, which does not prevent undefined behaviour inside the parser.

## Code
```rust
        let Some(data) = pdtobj.as_ref() else {
            return Ok(());
        };
        let files = read_drop_files(data).unwrap_or_default();
```

```rust
fn read_drop_files(data: &IDataObject) -> WinResult<Vec<PathBuf>> {
    ...
    let medium = unsafe { data.GetData(&fmt)? };
    let hglobal = unsafe { medium.u.hGlobal };
    let ptr = unsafe { GlobalLock(hglobal) };
    ...
    let offset = unsafe { (*drop).pFiles } as usize;
    let mut cursor = unsafe { (ptr as *const u8).add(offset) as *const u16 };
```

## Data flow
- **Source:** Explorer or a COM client supplies `pdtobj` to `Initialize` (`windows_ext.rs:125-134`).
- **Sink:** `read_drop_files` unsafe pointer walk (`windows_ext.rs:588-608`).
- **Validation:** `pdtobj.as_ref()` only. `read_drop_files` is safe and does not enforce HDROP invariants.

## Reachability trace
Context menu / `CoCreateInstance(CLSID_SHELLZIP)` -> `IShellExtInit::Initialize` -> `read_drop_files`

## Impact
Safe COM entry point can trigger OOB reads in the host process when the data object returns a malformed `CF_HDROP`.

## Mitigations checked
- Empty `pdtobj` returns `Ok(())`.
- `unwrap_or_default()` hides parse errors after the fact.
- Crate allows `unsafe_code` on Windows; `shellzip-core` `forbid(unsafe_code)` does not apply to this DLL.

## Recommendation
Make `read_drop_files` return an error unless the medium is `TYMED_HGLOBAL` and the locked bytes form a bounded HDROP. Prefer `DragQueryFileW`. Document the COM preconditions on `Initialize`.
