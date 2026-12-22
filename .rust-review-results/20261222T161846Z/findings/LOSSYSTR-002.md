---
id: LOSSYSTR-002
bug_class: lossy-str-conversion
title: Tar extract rewrites symlink targets with to_string_lossy before creating the link
location: crates/shellzip-core/src/extractor/tar.rs:165
function: extract_tar
confidence: High
worker: worker-12
fp_verdict: TRUE_POSITIVE
fp_rationale: "Tar extract converts symlink targets with to_string_lossy before stay-inside checks and create_symlink; Unix targets need not be UTF-8."
severity: MEDIUM
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote tar can rewrite the checked and created symlink target; stay-inside still runs on the lossy string."
---

## Description
On tar symlink extract, the link target `Path` is converted with `to_string_lossy()` and that string is passed to `symlink_destination` and `create_symlink`. Unix symlink targets are arbitrary bytes. Lossy conversion changes the target that is checked and the target that is written. Distinct invalid targets can collapse to the same string, and the created link no longer matches the archive.

## Code
```rust
            EntryType::Symlink => {
                let target = entry
                    .link_name()
                    .map_err(|err| Error::io(format!("link {name}"), err))?
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ...
                let link = symlink_destination(&name, &target, opts)?;
                match crate::fs::metadata::create_symlink(&link.target, &link.path) {
```

## Data flow
- **Source:** Untrusted tar symlink `link_name` bytes
- **Sink:** `p.to_string_lossy()` (`crates/shellzip-core/src/extractor/tar.rs:165`)
- **Validation:** `symlink_stays_inside` runs on the lossy target string. RAR extract refuses a non-Unicode target (`rar.rs:311-313`). Tar does not.

## Reachability trace
`ops::extract` -> `extract_tar` -> symlink arm -> `to_string_lossy` -> `symlink_destination` -> `create_symlink`

## Impact
Extract writes a different symlink than the archive stored. An attacker can make two different targets extract as the same link text, or make the on-disk link point at a rewritten path. The stay-inside check sees the rewritten string, not the original bytes.

## Mitigations checked
- Empty/default target is rejected later by `symlink_target_text` (`target.is_empty()`).
- `symlink_stays_inside` still blocks `..` escapes on the lossy string.
- RAR fails closed on non-Unicode targets; tar listing uses the same lossy conversion (`tar.rs:372`).

## Recommendation
Require `link_name` to be valid UTF-8 (`to_str()`) and refuse the member otherwise, matching RAR. Create the symlink from that exact string.
