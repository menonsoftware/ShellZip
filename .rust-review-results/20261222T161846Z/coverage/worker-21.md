# Coverage gate — worker-21 (cluster info-disclosure)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| PTREXPOSE | pointer-exposure | cleared (no `{:p}` / pointer Debug / pointer-address formatting; FFI `as isize`/`as usize` casts are Win32 ABI only and never logged or serialized) |
