---
id: PTRCAST-001
bug_class: pointer-cast
title: HDROP pFiles offset is cast to *const u16 without alignment or range checks
location: crates/shellzip-shell/src/windows_ext.rs:597
function: read_drop_files
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "pFiles DWORD is added and cast to *const u16 with no alignment or GlobalSize check; odd or OOB offsets are attacker-controlled in the HDROP medium."
severity: HIGH
attack_vector: Local
exploitability: Reliable
severity_rationale: "Local COM HDROP parser can produce unaligned or OOB UTF-16 pointers in the shell-extension host."
---

## Description
`pFiles` is a `DWORD` byte offset from the start of the `DROPFILES` block. The parser does `(ptr as *const u8).add(offset) as *const u16` and then dereferences the result as UTF-16. If `offset` is odd, the `*const u16` is unaligned; Rust requires `u16` pointers used with dereference / `from_raw_parts` to be aligned. If `offset` is past the allocation, the add itself produces a pointer outside the object. Neither condition is checked.

The preceding `ptr as *const DROPFILES` likewise assumes the `HGLOBAL` is at least `size_of::<DROPFILES>()` bytes and suitably aligned; `GlobalSize` is never consulted.

## Code
```rust
    let drop = ptr as *const DROPFILES;
    let offset = unsafe { (*drop).pFiles } as usize;
    let mut paths = Vec::new();
    let mut cursor = unsafe { (ptr as *const u8).add(offset) as *const u16 };
```

## Data flow
- **Source:** `DROPFILES.pFiles` inside the `CF_HDROP` medium (`windows_ext.rs:588-595`).
- **Sink:** integer offset added to a raw pointer and cast to `*const u16` at line 597.
- **Validation:** `GlobalLock` non-null only.

## Reachability trace
`IShellExtInit::Initialize` -> `read_drop_files` -> unaligned/OOB `*const u16` cursor

## Impact
Unaligned UTF-16 loads are undefined behaviour. Combined with the unbounded walk, a crafted `pFiles` yields an immediate OOB pointer in the shell-extension host.

## Mitigations checked
- `GlobalLock` typically returns aligned memory for the header, but `pFiles` is data from the medium and can be odd or huge.
- No `offset % 2 == 0` check.
- No `// SAFETY:` comment.

## Recommendation
Reject odd `pFiles`, require `pFiles + 2 <= GlobalSize(hglobal)`, and only then cast to `*const u16`. Prefer `DragQueryFileW`.
