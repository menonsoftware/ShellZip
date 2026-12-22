---
id: RAWPTR-002
bug_class: raw-pointer-arith
title: from_raw_parts builds a UTF-16 slice from an unbounded HDROP cursor
location: crates/shellzip-shell/src/windows_ext.rs:606
function: read_drop_files
confidence: High
worker: worker-1
merged_into: BOF-001
---

## Description
After counting `len` by reading until a NUL with no allocation bound, `read_drop_files` calls `std::slice::from_raw_parts(cursor, len)`. `from_raw_parts` requires `cursor` to be aligned and valid for `len` `u16`s. Neither the HDROP size nor `pFiles` is checked, so `len` can extend past the `HGLOBAL`. Creating the slice is already UB even before `OsString::from_wide` reads it.

## Code
```rust
        while unsafe { *cursor.add(len) } != 0 {
            len += 1;
        }
        if len == 0 {
            break;
        }
        let slice = unsafe { std::slice::from_raw_parts(cursor, len) };
        paths.push(PathBuf::from(OsString::from_wide(slice)));
        cursor = unsafe { cursor.add(len + 1) };
```

## Data flow
- **Source:** `CF_HDROP` bytes from `IDataObject::GetData` (`windows_ext.rs:588`).
- **Sink:** `slice::from_raw_parts` at `windows_ext.rs:606`.
- **Validation:** none on `len` versus remaining bytes in the locked global.

## Reachability trace
`IShellExtInit::Initialize` -> `read_drop_files` -> `from_raw_parts`

## Impact
Undefined behaviour and a likely crash in Explorer (or whichever process loaded the shell extension) when the drop list is truncated or not NUL-terminated inside the allocation.

## Mitigations checked
- Null `GlobalLock` check only.
- No `GlobalSize`.
- `from_raw_parts` safety requirements are not documented or enforced.

## Recommendation
Bound `len` by the remaining UTF-16 units in the `HGLOBAL` before calling `from_raw_parts`, or use `DragQueryFileW`.
