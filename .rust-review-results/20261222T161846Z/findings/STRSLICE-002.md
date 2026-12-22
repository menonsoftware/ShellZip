---
id: STRSLICE-002
bug_class: str-slice-boundary
title: archive_prefix slices the typed address at the archive path byte length
location: crates/shellzip-gui/src/explorer/model.rs:168
function: archive_prefix
confidence: Medium
worker: worker-8
fp_verdict: LIKELY_FP
fp_rationale: "archive_prefix byte-slice panic is real, but the typed address is the local GUI user's own input and crosses no privilege boundary under LOCAL_UNPRIVILEGED."
---

## Description
`archive_prefix` decides whether the GUI address bar names the open archive or a folder inside it. It compares `typed_norm[..archive_norm.len()]` with the archive path using `eq_ignore_ascii_case`. The only guard is `typed_norm.len() < archive_norm.len()`. Byte length is not a UTF-8 character boundary, so a typed path whose encoding has a continuation byte at `archive_norm.len()` panics.

The archive path is `archive.display()`. Under LOCAL_UNPRIVILEGED another user can place an archive whose path byte length is chosen so that a later address-bar submit panics. Even with an ordinary ASCII archive path, submitting a unicode path of sufficient length panics on the UI thread. `open_address` runs on `AddressEvent::Submit` with no panic guard.

A standalone copy of the slice panicked with `end byte index 10 is not a char boundary; it is inside 'é'` for archive path `/tmp/a.zip` (10 bytes) and typed text `aaaaaaaaaé`.

## Code
```rust
pub fn archive_prefix(typed: &str, archive: &Path) -> Option<String> {
    let typed = typed.trim();
    let archive_text = archive.display().to_string();
    let typed_norm = normalize_sep(typed);
    let archive_norm = normalize_sep(&archive_text);
    if typed_norm.len() < archive_norm.len() {
        return None;
    }
    if !typed_norm[..archive_norm.len()].eq_ignore_ascii_case(&archive_norm) {
        return None;
    }
    let tail = &typed_norm[archive_norm.len()..];
    if !tail.is_empty() && !tail.starts_with(['/', '\\']) {
        return None;
    }
    // ...
}
```

## Data flow
- **Source:** Address-bar text (`self.address`) plus the open archive `Path` (`Place::Archive`). Archive filenames/paths are attacker-influenced under LOCAL_UNPRIVILEGED; the typed string is local GUI input whose UTF-8 layout the panic depends on.
- **Sink:** `crates/shellzip-gui/src/explorer/model.rs:168` (`typed_norm[..archive_norm.len()]`); line 171 slices the tail at the same offset if the compare succeeds.
- **Validation:** Length check in bytes only. `normalize_sep` rewrites `/` and `\` and does not change UTF-8 boundary positions of other characters. No `is_char_boundary` or `str::get`.

## Reachability trace
GUI address bar Submit -> `App::on_address` -> `App::open_address` -> `archive_prefix(&typed, &archive)` -> `typed_norm[..archive_norm.len()]`

## Impact
The panic runs on the eframe UI thread and aborts or unwinds the desktop window. That is a local GUI denial of service. It is not reached from `szip` or SFX. Archive/file parsing is not required; an open archive plus a submitted address is enough.

## Mitigations checked
- Early return when `typed_norm` is shorter than `archive_norm`.
- `typed` is trimmed; that does not restore char-boundary alignment.
- `set_prefix` later checks `index.contains_folder`, but only after `archive_prefix` returns.
- No `catch_unwind` around the UI update path.

## Recommendation
Use `typed_norm.get(..archive_norm.len())` and return `None` when the offset is not a char boundary. Then compare and slice the tail with `typed_norm.get(archive_norm.len()..)`. Matching `Path` components is more reliable than byte-length prefix tests on display strings.
