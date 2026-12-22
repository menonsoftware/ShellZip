---
id: SAFETYDOC-001
bug_class: safety-doc
title: read_drop_files unsafe HDROP walk has no SAFETY comments
location: crates/shellzip-shell/src/windows_ext.rs:588
function: read_drop_files
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "read_drop_files unsafe HDROP walk has no SAFETY comments; protocol treats missing SAFETY docs as TP+LOW even when the underlying parse is separately unsound."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing safety documentation on the HDROP parser; the unbounded walk itself is filed as BOF-001/RAWPTR-001."
---

## Description
`read_drop_files` contains multiple `unsafe` blocks (`GetData`, union `hGlobal`, `GlobalLock`, `DROPFILES` deref, pointer `add`, NUL scan, `from_raw_parts`, `GlobalUnlock`) and none of them has a `// SAFETY:` comment. The function is safe, so callers cannot see the HDROP invariants. Those invariants are also not established in code (no `GlobalSize` / `fWide` / alignment checks).

## Code
```rust
    let medium = unsafe { data.GetData(&fmt)? };
    let hglobal = unsafe { medium.u.hGlobal };
    let ptr = unsafe { GlobalLock(hglobal) };
    ...
        let slice = unsafe { std::slice::from_raw_parts(cursor, len) };
```

## Data flow
- **Source:** COM `IDataObject` from `IShellExtInit::Initialize`.
- **Sink:** undocumented `unsafe` blocks in `read_drop_files`.
- **Validation:** missing both runtime bounds and safety documentation.

## Reachability trace
`Initialize` -> `read_drop_files`

## Impact
Reviewers and later edits cannot see which HDROP invariants the pointer walk requires. The missing comments hide a currently unbounded parse.

## Mitigations checked
- Repository-wide search found zero `// SAFETY:` comments and zero `# Safety` sections.
- Clippy `not_unsafe_ptr_arg_deref` is allowed only on `DllGetClassObject`.

## Recommendation
Add `// SAFETY:` comments that state the HDROP size, alignment, encoding, and lifetime invariants, and make the code actually establish them.
