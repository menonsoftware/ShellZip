---
id: UNINITREAD-001
bug_class: uninitialized-read
title: DIB section pixels are read before CreateDIBSection memory is initialized
location: crates/shellzip-shell/src/windows_ext.rs:455
function: icon_to_pargb_bitmap
confidence: Medium
worker: worker-2
fp_verdict: LIKELY_TP
fp_rationale: "CreateDIBSection bits are read after DrawIconEx with no zeroing or GdiFlush; DrawIconEx does not guarantee every pixel is written."
severity: MEDIUM
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local Explorer menu bitmap path can read uninitialized or unflushed DIB pixels; trigger is context-menu build, not archive parse."
---

## Description
`icon_to_pargb_bitmap` creates a 32-bpp DIB with `CreateDIBSection(..., hSection = NULL)` and then builds a Rust `&mut [u32]` over `ppvBits`. Microsoft documents that `CreateDIBSection` returns a pointer to the bitmap bits; it does not document that those bits are zero-filled. After `DrawIconEx`, the code reads every pixel (`*pixel`) to patch alpha.

Two initialization gaps remain:

1. `DrawIconEx` with `DI_NORMAL` does not guarantee that every destination pixel is written. For a 32-bit alpha icon it alpha-blends with `AC_SRC_OVER`, which **reads** the destination. For mask/image icons, transparent mask pixels can leave the destination unchanged. Unpainted pixels stay whatever `CreateDIBSection` left in the section.
2. MSDN requires `GdiFlush` before the application reads DIB-section bits after GDI drawing. This function deletes the DC and immediately reads `bits` with no flush, so the CPU load can observe stale or not-yet-written memory.

Creating `&mut [u32]` and reading those lanes is an uninitialized read in Rust if any pixel was never written. The same loop then writes the bitmap that Explorer shows on the classic cascade parent.

## Code
```rust
        let bitmap = match CreateDIBSection(
            Some(hdc),
            &info as *const BITMAPINFO,
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        ) {
            Ok(bitmap) if !bitmap.0.is_null() && !bits.is_null() => bitmap,
            _ => {
                let _ = DeleteDC(hdc);
                return None;
            }
        };
        let previous = SelectObject(hdc, HGDIOBJ(bitmap.0));
        let drawn = DrawIconEx(hdc, 0, 0, icon, size, size, 0, None, DI_NORMAL);
        SelectObject(hdc, previous);
        let _ = DeleteDC(hdc);
        if drawn.is_err() {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            return None;
        }
        // DrawIconEx often leaves alpha at 0; mark opaque pixels for menus.
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        for pixel in pixels {
            let rgb = *pixel & 0x00FF_FFFF;
            if rgb != 0 && (*pixel >> 24) == 0 {
                *pixel |= 0xFF00_0000;
            }
        }
```

## Data flow
- **Source:** `shellzip.exe` icon extracted in `create_brand_menu_bitmap` (`windows_ext.rs:404`); DIB storage allocated by GDI in `icon_to_pargb_bitmap` (`windows_ext.rs:432`)
- **Sink:** `from_raw_parts_mut` plus `*pixel` read (`windows_ext.rs:455-457`)
- **Validation:** null `bits` is rejected; `DrawIconEx` failure deletes the bitmap. Neither check proves every pixel was written, and there is no `write_bytes`/`GdiFlush` before the read.

## Reachability trace
Explorer `IContextMenu::QueryContextMenu` -> `insert_submenu` -> `brand_menu_bitmap` -> `create_brand_menu_bitmap` -> `icon_to_pargb_bitmap`

## Impact
Undefined behavior on the Explorer UI thread when the classic context menu is built. Uninitialized GDI bits can also leak prior section contents into the menu bitmap. Trigger is local (right-click / shell extension load), not a remote archive parse.

## Mitigations checked
- `CreateDIBSection` failure and null `bits` are handled.
- `DrawIconEx` error deletes the bitmap and returns before the pixel loop.
- The in-code comment acknowledges incomplete alpha from `DrawIconEx`, but the loop still reads every pixel.
- No `MaybeUninit`, but the DIB bits are foreign memory whose initialization is not established.
- `GdiFlush` is not called before the direct bit access required by `CreateDIBSection`.

## Recommendation
Zero the DIB (`ptr::write_bytes` over `size * size * 4` bytes) before `DrawIconEx`. Call `GdiFlush` after drawing and before reading `bits`. Then iterate initialized pixels only.
