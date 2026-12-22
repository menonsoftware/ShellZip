---
id: SAFETYDOC-020
bug_class: safety-doc
title: remaining setup.rs unsafe fns lack Safety documentation
location: crates/shellzip-sfx/src/setup.rs:546
function: prepare_window
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "Remaining setup.rs unsafe fn helpers lack # Safety sections; crate-wide grep found zero SAFETY/# Safety docs."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Module-wide missing Safety contracts on SFX Win32 helpers."
---

## Description
`setup.rs` marks a large set of helpers as `unsafe fn` and allows `unsafe_op_in_unsafe_fn` for the whole `win` module. None of these functions has a `# Safety` section: `prepare_window`, `style_progress`, `on_command`, `on_browse`, `on_extract`, `start_extract`, `finish_if_ready`, `retry_password`, `request_close`, `paint_progress`, `enable_window`, `set_busy`, `browse_folder`, `browse_initialized`, `read_dest`, `window_path`, `blit_banner`, `fill_band`, `install_icons`, `load_icon`, `destroy_icon`, `add_choice`, `set_text`, `set_window_text`. Each assumes a live dialog `HWND` and, where used, a valid `SetupState` pointer.

This finding records the shared documentation gap at the first of those helpers. Distinct pointer-cast bugs in `state_mut` and `paint_banner` are filed separately.

## Code
```rust
#[allow(unsafe_code, unsafe_op_in_unsafe_fn)]
mod win {
    ...
    unsafe fn prepare_window(hwnd: HWND, state: &mut SetupState) {
        set_text(hwnd, ID_INTRO, INTRO);
        install_icons(hwnd, state);
```

## Data flow
- **Source:** setup dialog procedure message handlers.
- **Sink:** undocumented `unsafe fn` helpers in `setup.rs` `mod win`.
- **Validation:** occasional null `HWND` checks; no `# Safety` docs.

## Reachability trace
`setup_proc` -> `on_command` / `prepare_window` / `browse_folder` / other `unsafe fn` helpers

## Impact
The module-wide unsafe helper surface has no written safety contracts, which makes later edits likely to break `HWND` / GDI / COM pointer invariants.

## Mitigations checked
- Some helpers null-check `HWND` (`style_progress`, `set_window_text`, `destroy_icon`).
- `window_path` bounds `GetWindowTextW` with a sized `Vec`.
- Zero `# Safety` sections in the crate.

## Recommendation
Add `# Safety` to every `unsafe fn` in `mod win`, or make the helpers safe by taking references and wrapping each Win32 call in a documented `unsafe` block.
