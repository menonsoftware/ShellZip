---
id: RAWPTR-001
bug_class: raw-pointer-arith
title: CF_HDROP parser walks GlobalLock memory with no GlobalSize bound
location: crates/shellzip-shell/src/windows_ext.rs:597
function: read_drop_files
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "HDROP walk uses pointer add/deref with no GlobalSize, pFiles range, or fWide check; truncated or ANSI lists walk off the HGLOBAL."
severity: HIGH
attack_vector: Local
exploitability: Reliable
severity_rationale: "Local unbounded HDROP walk is OOB read/UB in Explorer or any process that loads shellzip_shell."
---

## Description
`read_drop_files` treats a COM `CF_HDROP` `HGLOBAL` as an unbounded UTF-16 path list. After `GlobalLock`, it reads a `DROPFILES` header, adds attacker-influenced `pFiles` to the base pointer, then scans `*cursor.add(len)` until a NUL and builds `slice::from_raw_parts(cursor, len)` with no check against the allocation size. A short, truncated, or non-terminated drop list walks off the `HGLOBAL` and is undefined behaviour (OOB read, possible crash of the host process).

The same loop assumes UTF-16 (`*const u16`) and never reads `DROPFILES.fWide`. An ANSI (`fWide == 0`) list is terminated by a single NUL byte; scanning as `u16` can miss the terminator and continue past the buffer even for a well-formed ANSI HDROP.

## Code
```rust
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return Err(E_FAIL.into());
    }
    let drop = ptr as *const DROPFILES;
    let offset = unsafe { (*drop).pFiles } as usize;
    let mut paths = Vec::new();
    let mut cursor = unsafe { (ptr as *const u8).add(offset) as *const u16 };
    loop {
        let mut len = 0usize;
        while unsafe { *cursor.add(len) } != 0 {
            len += 1;
        }
        if len == 0 {
            break;
        }
        let slice = unsafe { std::slice::from_raw_parts(cursor, len) };
        paths.push(PathBuf::from(OsString::from_wide(slice)));
        cursor = unsafe { cursor.add(len + 1) };
    }
```

## Data flow
- **Source:** `IDataObject::GetData(CF_HDROP)` in `IShellExtInit::Initialize` (`crates/shellzip-shell/src/windows_ext.rs:128-134`). The data object is supplied by Explorer or by any local COM client that CoCreates the registered CLSID.
- **Sink:** pointer `add` / dereference / `from_raw_parts` at `windows_ext.rs:597-608`.
- **Validation:** null `GlobalLock` only. No `GlobalSize`, no `pFiles` range check, no `fWide` check, no `tymed` check, no maximum path length.

## Reachability trace
Explorer context menu / COM client -> `DllGetClassObject` -> `IShellExtInit::Initialize` -> `read_drop_files` -> unbounded HDROP walk

A local process can also CoCreate `{A7C3E5B1-4D2F-4A91-9E6C-8B1F0D2E3A45}` and pass a crafted `IDataObject`. The DLL is an in-proc COM server loaded into Explorer when the user opens a context menu.

## Impact
Out-of-bounds read in the process that loaded `shellzip_shell.dll` (typically Explorer). That is a host crash / denial of service and potential information disclosure from adjacent heap memory. Under BOTH, remote archive bytes do not flow into this parser; the trigger is a malformed HDROP or a COM client that implements `IDataObject`.

## Mitigations checked
- `GlobalLock` null check does not bound the allocation.
- `WinRAR`'s shell extension uses `DragQueryFileW`, which bounds the drop list; this code reimplements the parse by hand.
- No `// SAFETY:` comment documents a size invariant, and none is established.
- `unwrap_or_default()` on `read_drop_files` only swallows `Err`; it does not stop an OOB walk that panics or faults.

## Recommendation
Prefer `DragQueryFileW` on the `HDROP`. If parsing by hand: call `GlobalSize`, require `size >= size_of::<DROPFILES>()`, require `pFiles` in range and even, honour `fWide`, and scan UTF-16/ANSI only up to `(size - offset) / unit`. Call `ReleaseStgMedium` after use.
