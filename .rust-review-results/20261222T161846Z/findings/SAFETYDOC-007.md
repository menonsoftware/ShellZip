---
id: SAFETYDOC-007
bug_class: safety-doc
title: icon_to_pargb_bitmap from_raw_parts_mut has no SAFETY comment
location: crates/shellzip-shell/src/windows_ext.rs:455
function: icon_to_pargb_bitmap
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "icon_to_pargb_bitmap from_raw_parts_mut has no SAFETY comment; null bits is checked, alignment/length assumed."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on DIB slice construction; uninitialized-read concern filed as UNINITREAD-001."
---

## Description
The entire body of `icon_to_pargb_bitmap` is one `unsafe` block. It builds `slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize)` over `CreateDIBSection` bits with no `// SAFETY:` comment stating that `bits` is non-null, `u32`-aligned, and valid for `size * size` pixels.

## Code
```rust
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        for pixel in pixels {
```

## Data flow
- **Source:** `CreateDIBSection` output pointer `bits`; `size` from `GetSystemMetrics(SM_CXSMICON).max(16)`.
- **Sink:** `from_raw_parts_mut` at line 455.
- **Validation:** `bits` null check exists; alignment and length vs DIB allocation are assumed.

## Reachability trace
`QueryContextMenu` -> `insert_submenu` -> `brand_menu_bitmap` -> `create_brand_menu_bitmap` -> `icon_to_pargb_bitmap`

## Impact
Missing documentation of the DIB slice invariants. The length matches a 32-bpp `size x size` DIB if `CreateDIBSection` succeeded with those dimensions.

## Mitigations checked
- Null `bitmap`/`bits` returns early.
- `size` is at least 16.
- No `// SAFETY:` comment.

## Recommendation
Add a `// SAFETY:` comment for the DIB pointer, alignment, and `size * size` length, and use `checked_mul` on the pixel count.
