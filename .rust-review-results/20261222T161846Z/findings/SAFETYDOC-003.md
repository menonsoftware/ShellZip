---
id: SAFETYDOC-003
bug_class: safety-doc
title: unsafe fn paint_banner has no Safety documentation
location: crates/shellzip-sfx/src/setup.rs:920
function: paint_banner
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "unsafe fn paint_banner has no # Safety section documenting the WM_DRAWITEM pointer invariant."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing Safety documentation; pointer-cast issue filed separately as PTRCAST-003."
---

## Description
`paint_banner` is an `unsafe fn` that dereferences `lparam` as `DrawItem` and later calls `state_mut`. There is no `# Safety` section stating that `lparam` must be a live `DRAWITEMSTRUCT` from `WM_DRAWITEM`.

## Code
```rust
    unsafe fn paint_banner(lparam: LPARAM) {
        if lparam == 0 {
            return;
        }
        let draw = unsafe { &*(lparam as *const DrawItem) };
```

## Data flow
- **Source:** `WM_DRAWITEM` in `setup_proc`.
- **Sink:** `paint_banner`.
- **Validation:** zero check only; no safety docs.

## Reachability trace
`setup_proc` -> `paint_banner`

## Impact
The `WM_DRAWITEM` pointer invariant is undocumented.

## Mitigations checked
- No `# Safety` / `// SAFETY:` anywhere in `setup.rs`.

## Recommendation
Add `# Safety` requiring a valid `DRAWITEMSTRUCT` pointer, and a `// SAFETY:` comment on the dereference.
