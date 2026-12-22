---
id: RESDISC-002
bug_class: result-discarded
title: ZIP listing discards symlink target read errors and keeps a partial or empty target
location: crates/shellzip-core/src/extractor/zip.rs:352
function: entry_from
confidence: High
worker: worker-12
fp_verdict: TRUE_POSITIVE
fp_rationale: "entry_from discards ZIP symlink read_to_string errors with .ok() and still stores Some(text); extract propagates the same read error."
severity: LOW
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Listing can show an empty or partial symlink target from a crafted ZIP; extract still re-reads the payload."
---

## Description
When listing a ZIP symlink, `entry_from` reads the target with `file.read_to_string(&mut text).ok()` and then stores `Some(text...)` even if the read failed. A decode error, truncated payload, or non-UTF-8 target is ignored. The listing can show an empty or partial target that does not match the archive bytes. Extract of the same member uses `read_to_string` with `?` (`zip.rs:213-215`), so list and extract disagree.

## Code
```rust
    let link_target = if kind == EntryKind::Symlink && !file.encrypted() && file.size() <= 8192 {
        let mut text = String::new();
        file.read_to_string(&mut text).ok();
        Some(text.trim_end_matches('\0').to_string())
    } else {
        None
    };
```

## Data flow
- **Source:** Untrusted ZIP symlink payload from `ZipFile::read_to_string`
- **Sink:** `.ok()` discarding the `Result` (`crates/shellzip-core/src/extractor/zip.rs:352`)
- **Validation:** Size is capped at 8192 and encrypted members are skipped, but the read `Result` is dropped. Extract path at `zip.rs:213-215` propagates the same read error.

## Reachability trace
`szip l` / GUI listing -> `ops::list` -> `list_zip` -> `entry_from` -> `read_to_string(...).ok()`

## Impact
Users and GUI actions that trust listed `link_target` see a wrong or empty symlink destination from an attacker-controlled archive. That hides the real target during inspection. Extract still re-reads the payload, but listing is an advertised security-relevant view of link targets.

## Mitigations checked
- Extract path propagates read errors.
- Encrypted and oversized symlink payloads skip the read (`file.size() <= 8192`).
- No check that `read_to_string` succeeded before `Some(text...)` is stored.

## Recommendation
Propagate the read error from `entry_from`, or set `link_target` to `None` and surface a listing warning when the target cannot be decoded. Do not keep a partial `text` buffer after a failed read.
