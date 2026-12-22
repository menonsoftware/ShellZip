# Coverage gate — worker-1 (cluster unsafe-boundary)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| URAPI | unsafe-reaching-api | filed: URAPI-001, URAPI-002, URAPI-003, URAPI-004, URAPI-005 |
| TRANS | transmute-misuse | cleared (no `mem::transmute` / `transmute_copy` in finding_scope_root) |
| RAWPTR | raw-pointer-arith | filed: RAWPTR-001, RAWPTR-002 |
| PTRCAST | pointer-cast | filed: PTRCAST-001, PTRCAST-002, PTRCAST-003, PTRCAST-004 |
| REPRC | repr-c-layout | cleared (only `#[repr(C)]` is `DrawItem` in setup.rs; fields are C FFI types, no String/Vec/bool/Option/non-C enum) |
| ENUMUB | enum-discriminant | cleared (no `#[repr(u*/i*)]` enums; no transmute/from_u* into enums) |
| SAFETYDOC | safety-doc | filed: SAFETYDOC-001, SAFETYDOC-002, SAFETYDOC-003, SAFETYDOC-004, SAFETYDOC-005, SAFETYDOC-006, SAFETYDOC-007, SAFETYDOC-008, SAFETYDOC-009, SAFETYDOC-010, SAFETYDOC-011, SAFETYDOC-012, SAFETYDOC-013, SAFETYDOC-014, SAFETYDOC-015, SAFETYDOC-016, SAFETYDOC-017, SAFETYDOC-018, SAFETYDOC-019, SAFETYDOC-020, SAFETYDOC-021, SAFETYDOC-022 |
| DEBUGSAFETY | debug-assert-safety | cleared (no `debug_assert!` / `debug_assert_eq!` / `debug_assert_ne!` in finding_scope_root) |
