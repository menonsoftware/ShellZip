# Coverage gate — worker-3 (cluster memory-safety-2)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| DFREE | double-free | cleared (no ptr::read/ManuallyDrop/drop_in_place/Box::from_raw; DestroyMenu/DestroyIcon/CoTaskMemFree/DeleteObject sites free each handle once) |
| BOF | buffer-overflow-unsafe | filed: BOF-001 |
| UNIONUB | union-ub | filed: UNIONUB-001 |
| PANICUNWIND | panic-unwind-unsafe | cleared (no set_len/ptr::read/ManuallyDrop container mutation; production unsafe paths use unwrap_or rather than panicking unwrap) |
