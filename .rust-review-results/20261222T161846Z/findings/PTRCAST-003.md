---
id: PTRCAST-003
bug_class: pointer-cast
title: WM_DRAWITEM lParam is cast to DrawItem and dereferenced with only a zero check
location: crates/shellzip-sfx/src/setup.rs:924
function: paint_banner
confidence: Medium
worker: worker-1
fp_verdict: LIKELY_TP
fp_rationale: "paint_banner dereferences lParam as DrawItem after only a zero check; User32 normally supplies DRAWITEMSTRUCT, but a crafted WM_DRAWITEM is possible locally."
severity: MEDIUM
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local invalid lParam is an OOB read/crash in the SFX process; expected sender is User32."
---

## Description
`paint_banner` converts `LPARAM` to `*const DrawItem` and immediately forms `&*`. The only guard is `lparam == 0`. Win32 promises that `WM_DRAWITEM` carries a `DRAWITEMSTRUCT*`, but the dialog procedure will also run if a `WM_DRAWITEM` is sent with a crafted `lParam`. A non-zero invalid pointer is dereferenced as `DrawItem` (reads `ctl_id`, `hdc`, `rc_item`, `hwnd_item`).

`DrawItem` is a local `#[repr(C)]` replica of `DRAWITEMSTRUCT`. If that layout ever diverges from the SDK struct, the cast is a type confusion on every paint.

## Code
```rust
    unsafe fn paint_banner(lparam: LPARAM) {
        if lparam == 0 {
            return;
        }
        let draw = unsafe { &*(lparam as *const DrawItem) };
        if draw.ctl_id != 100 {
            return;
        }
```

## Data flow
- **Source:** `WM_DRAWITEM` `lparam` in `setup_proc` (`setup.rs:505-506`). Normally supplied by User32 for the owner-draw banner (`ctl_id` 100).
- **Sink:** `lparam as *const DrawItem` dereference at line 924.
- **Validation:** zero check and later `ctl_id != 100`. No alignment check, no proof the pointer is a live `DRAWITEMSTRUCT`.

## Reachability trace
SFX GUI session -> `setup::run` -> `setup_proc(WM_DRAWITEM)` -> `paint_banner`

## Impact
Invalid `lParam` is an OOB read / crash in the self-extractor. Under LOCAL, another process on the same desktop may be able to `SendMessage` the setup window; User32 is the expected sender.

## Mitigations checked
- `lparam == 0` rejects the null case only.
- `DrawItem` field order matches the documented Win32 `DRAWITEMSTRUCT` (five `u32`s, then `HWND`/`HDC`/`RECT`/`usize`) with `repr(C)` padding.
- No `# Safety` docs on `paint_banner`.

## Recommendation
Use `windows_sys::Win32::UI::WindowsAndMessaging::DRAWITEMSTRUCT` instead of a hand-rolled replica. If keeping the cast, document the `WM_DRAWITEM` invariant and reject unaligned pointers. Consider ignoring `WM_DRAWITEM` unless `wParam` matches the banner control id.
