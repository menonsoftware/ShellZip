---
id: LOSSYSTR-001
bug_class: lossy-str-conversion
title: Tar member names are converted with to_string_lossy before path checks and extract
location: crates/shellzip-core/src/extractor/tar.rs:397
function: entry_name
confidence: High
worker: worker-12
fp_verdict: TRUE_POSITIVE
fp_rationale: "entry_name uses to_string_lossy on tar member names; distinct non-UTF-8 names collapse and extract can overwrite with -y. RAR fails closed; tar does not."
severity: MEDIUM
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote tar can make two members extract to one path and silently replace; zip-slip checks still apply to the lossy name."
---

## Description
`entry_name` turns the tar crate `Path` into a `String` with `to_string_lossy()`. Tar member names are raw bytes and need not be UTF-8. Distinct invalid sequences all become U+FFFD, so two different archive members can collapse to one extract path. `safe_rel` then validates the rewritten name, not the original bytes. Listing, testing, selection (`name_filter`), and extract all use this lossy name. `find_member` will refuse a print/open when two listed names collide, but extract walks members in order and the second write replaces the first when overwrite is Always (`-y`).

## Code
```rust
fn entry_name(entry: &tar::Entry<'_, Input>) -> Result<String, Error> {
    let path = entry.path().map_err(|err| Error::io("tar path", err))?;
    let mut text = path.to_string_lossy().replace('\\', "/");
    while let Some(rest) = text.strip_prefix("./") {
        text = rest.to_string();
    }
    Ok(text.trim_end_matches('/').to_string())
}
```

## Data flow
- **Source:** Untrusted tar header / GNU long name / PAX path bytes via `entry.path()`
- **Sink:** `path.to_string_lossy()` (`crates/shellzip-core/src/extractor/tar.rs:397`)
- **Validation:** `safe_rel` / `safe_join` run on the lossy string in `destination`. They stop `..` and absolute paths, but they do not preserve distinct non-UTF-8 names. RAR extraction rejects non-Unicode names (`rar.rs:486-490`); tar does not.

## Reachability trace
`szip x archive.tar` / GUI extract / SFX is ZIP/7z only -> `ops::extract` -> `extract_tar` -> `entry_name` -> `destination` / `safe_rel`

## Impact
An attacker-controlled tar can ship two members whose names differ only in invalid UTF-8. Both extract to the same destination. With `-y` or overwrite Always, the later member silently replaces the earlier one. Include/exclude and exact-path filters also see only the lossy name.

## Mitigations checked
- `safe_rel` still rejects traversal on the lossy string.
- `find_member` errors if a user-facing name matches more than one listed entry (`ops.rs:828-841`).
- Extract itself does not detect two members mapping to the same lossy path.
- RAR uses `to_str()` and fails closed on non-Unicode names.

## Recommendation
Reject tar member names that are not valid UTF-8 (`path.to_str()`), matching the RAR path. Keep the original bytes only if extract can create the same OS path without rewriting. Do not use `to_string_lossy` on names that become filesystem destinations.
