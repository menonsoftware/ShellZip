# Coverage gate — worker-14 (cluster logic-correctness-1)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| ORDEQHASH | ord-eq-hash | cleared (no custom Eq/PartialEq/Ord/PartialOrd/Hash impls; all derives on integer/string/path/enum fields; HashMap/HashSet keys are String/PathBuf/NodeId/IconKey; sort_by comparators are total orders on Ord keys or lowercase strings) |
| TRAITADV | adversarial-trait | cleared (unsafe sites inventoried in shellzip-shell, shellzip-sfx, shellzip-gui/package.rs; all FFI is concrete, no generic unsafe trusting Ord/Eq/Clone/Borrow/Deref/Iterator::size_hint) |
| CLOSUREPANIC | closure-panic | cleared (unsafe blocks call Win32/COM only; dialog procs are extern "system" fns; Fn/FnMut/FnOnce sites are outside unsafe scaffolding) |
| FLOATEDGE | float-edge | cleared (no partial_cmp; max_ratio is u64; GUI/xtask floats are display or layout; usvg Size is finite and positive; float-to-int casts use max/clamp; SVG width<=0.0 NaN pattern unreachable after usvg parse) |
