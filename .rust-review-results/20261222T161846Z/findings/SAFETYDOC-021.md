---
id: SAFETYDOC-021
bug_class: safety-doc
title: remaining shellzip-shell unsafe FFI blocks lack SAFETY comments
location: crates/shellzip-shell/src/windows_ext.rs:101
function: CreateInstance
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "Remaining shellzip-shell unsafe FFI blocks lack SAFETY comments; repository grep found no SAFETY: or # Safety matches."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Crate-wide missing unsafe-block documentation on the Explorer DLL."
---

## Description
Every `unsafe` block in `shellzip-shell` lacks a `// SAFETY:` comment. Besides the sites filed individually, this includes `IClassFactory::CreateInstance` `query` calls (`windows_ext.rs:101`, `explorer_command.rs:63`), `CreatePopupMenu`/`DestroyMenu`, `GetModuleFileNameW`, `ActivateApplication`, GDI icon extraction, `InsertMenuItemW`, `DllMain` `MODULE` write, `paths_from_items` `GetCount`/`GetItemAt`, and `SHStrDupW`. None of those blocks documents the COM/Win32 pointer and handle invariants.

## Code
```rust
        let hr = unsafe { ext.query(riid, ppvobject) };
```

```rust
    let count = unsafe { array.GetCount().unwrap_or(0) };
```

```rust
    unsafe { SHStrDupW(PCWSTR(wide.as_ptr())) }
```

## Data flow
- **Source:** COM/Win32 callbacks and shell interfaces.
- **Sink:** undocumented `unsafe` blocks throughout `windows_ext.rs` and `explorer_command.rs`.
- **Validation:** scattered null checks; zero `// SAFETY:` comments in the crate.

## Reachability trace
Explorer loads `shellzip_shell.dll` -> COM vtables -> undocumented `unsafe` FFI blocks

## Impact
Crate-wide absence of unsafe-block safety documentation on the in-proc Explorer extension.

## Mitigations checked
- `#![cfg_attr(windows, allow(unsafe_code))]` on the crate root.
- Grep for `SAFETY:` and `# Safety` across the repository returned no matches.

## Recommendation
Add a `// SAFETY:` comment to every remaining `unsafe` block in `shellzip-shell`, naming the COM/Win32 invariant that makes the call sound.
