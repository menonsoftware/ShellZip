# Coverage gate — worker-2 (cluster memory-safety-1)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| UNINITREAD | uninitialized-read | filed: UNINITREAD-001 |
| SETLEN | vec-set-len-uninit | cleared (no `set_len(`, `spare_capacity_mut`, or `Vec::from_raw_parts` in first-party Rust; `with_capacity` sites push/extend without exposing uninit slots) |
| INVFREE | invalid-free | filed: INVFREE-001 |
| UAF | use-after-free | filed: UAF-001 |
