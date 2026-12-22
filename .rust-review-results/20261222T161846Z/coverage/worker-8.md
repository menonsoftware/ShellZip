# Coverage gate — worker-8 (cluster panic-dos-2)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| OOBIDX | out-of-bounds-index | cleared (searched slice/range index, split_at, chunks, windows, copy_from_slice in archive parsers, extract policy, SFX trailer, GUI/SFX/shell; gzip/zstd/tar/SFX sites length-check before index) |
| STRSLICE | str-slice-boundary | filed: STRSLICE-001, STRSLICE-002 |
| REFCELLPANIC | refcell-borrow-panic | cleared (no RefCell, borrow, or borrow_mut in workspace Rust sources) |
