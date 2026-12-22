---
id: STRSLICE-001
bug_class: str-slice-boundary
title: strip_prefix slices archive member names at a byte offset that may split a UTF-8 character
location: crates/shellzip-core/src/extractor/policy.rs:523
function: strip_prefix
confidence: High
worker: worker-8
fp_verdict: TRUE_POSITIVE
fp_rationale: "strip_prefix slices raw_norm[..head.len()] without is_char_boundary; GUI default PathMode::Relative sets strip_prefix from the open folder. Verified docs/ vs docsé.txt is not a char boundary."
severity: HIGH
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote archive member name panics GUI Relative extract after entering a folder; CLI/SFX leave prefix empty."
---

## Description
`strip_prefix` removes a caller-supplied archive folder from the front of each member name. After normalizing separators it builds `head = "{prefix}/"` and tests `raw_norm[..head.len()]` with `eq_ignore_ascii_case`. Rust `str` indexing panics when the end index is not a UTF-8 character boundary. The length check `raw_norm.len() >= head.len()` only proves the byte offset is in range; it does not prove `head.len()` lies on a char boundary of the attacker-controlled member name.

A crafted ZIP/7z/tar/RAR member such as `docsé.txt` panics when `strip_prefix` is `docs` (`head` is `docs/`, length 5, which falls inside `é`). The prefix match is not required: the slice is evaluated before `eq_ignore_ascii_case`, so any extracted name whose UTF-8 encoding has a continuation byte at that offset panics.

The GUI default extract path mode is Relative. Opening a subfolder of an archive sets `ExtractOpts.strip_prefix` to that folder (archive-controlled names). Extract with no selection walks every member, including names that are not under the open folder. `szip` never sets `strip_prefix` (it stays empty, and the function returns before slicing). SFX extract also leaves the prefix empty. The panic is therefore reached from the desktop extractor and from any library caller that sets a non-empty `strip_prefix`.

A standalone copy of this function panicked with `end byte index 5 is not a char boundary; it is inside 'é'`.

## Code
```rust
fn strip_prefix(raw: &str, prefix: &str) -> String {
    let raw_trim = raw.trim_matches(['/', '\\']);
    let prefix = prefix.trim_matches(['/', '\\']);
    if prefix.is_empty() {
        return raw_trim.to_string();
    }
    let raw_norm = raw_trim.replace('\\', "/");
    let prefix_norm = prefix.replace('\\', "/");
    if raw_norm.eq_ignore_ascii_case(&prefix_norm) {
        return String::new();
    }
    let head = format!("{prefix_norm}/");
    if raw_norm.len() >= head.len() && raw_norm[..head.len()].eq_ignore_ascii_case(&head) {
        return raw_norm[head.len()..].to_string();
    }
    raw_trim.to_string()
}
```

## Data flow
- **Source:** Archive member names (`zip.rs` `file.name()`, tar/7z/RAR equivalents) and, for GUI Relative extract, the open archive folder used as `strip_prefix` (`extract_dialog.rs` `PathMode::Relative` → `self.prefix`). Both come from untrusted archive content / attacker-chosen member paths.
- **Sink:** `crates/shellzip-core/src/extractor/policy.rs:523` (`raw_norm[..head.len()]`); the same offset is sliced again on line 524 if the compare succeeds.
- **Validation:** Empty prefix returns early. Length is compared in bytes. There is no `is_char_boundary` / `get(..)` check. `safe_rel` runs only after `strip_prefix` in `destination`.

## Reachability trace
`shellzip` extract dialog (default `PathMode::Relative`) -> `App::start_extract` / `spawn_extract` -> `shellzip_core::extract` -> `Opened::extract_to` -> `extract_zip` / `extract_tar` / `extract_sevenz` / `extract_rar` -> `destination` or `symlink_destination` -> `strip_prefix`

Worker thread: `worker::spawn` does not `catch_unwind`. A panic drops the job without sending `JobDone`, so the extract never completes.

## Impact
Denial of service: extracting a crafted archive from the GUI (after entering a folder, with default Relative paths) panics the extract worker. Under `panic = "abort"` minisize builds the process would abort; the GUI release profile unwinds, but the worker still dies and the operation hangs without a result. Archive member names are untrusted under BOTH / REMOTE.

## Mitigations checked
- CLI `szip x` / `szip e` never assign `opts.strip_prefix`, so the empty-prefix early return avoids the slice.
- SFX extract uses default `ExtractOpts` with empty `strip_prefix`.
- GUI shell extract-to forces `strip_prefix: String::new()`.
- `member_filter` returning `None` (no selection) extracts every member, so a sibling name outside the open folder still reaches `destination`.
- `safe_rel` does not run before the slice.
- No `is_char_boundary` helper exists in this function.

## Recommendation
Compare prefixes with `str::get` (or `split_at_checked`) and treat a non-boundary offset as “prefix does not match”:

```rust
if let Some(head_slice) = raw_norm.get(..head.len())
    && head_slice.eq_ignore_ascii_case(&head)
{
    return raw_norm[head.len()..].to_string();
}
```

Prefer matching whole path components (`strip_prefix` on `/`-separated parts) so a prefix cannot land inside a character or a partial folder name.
