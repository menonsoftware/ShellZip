---
id: TOCTOU-003
bug_class: toctou
title: Large RAR members use UnRAR extract_to on a predictable staged path
location: crates/shellzip-core/src/extractor/rar.rs:407
function: take_member
confidence: Medium
worker: worker-20
fp_verdict: LIKELY_TP
fp_rationale: "Large RAR members use UnRAR extract_to on the same predictable staged path with no exclusive create in ShellZip first."
severity: HIGH
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local planted symlink at the staged path can redirect large RAR extracts; UnRAR replace-vs-follow behavior is platform-dependent."
---

## Description
RAR members larger than 32 MiB skip the in-memory path and call UnRAR `extract_to(dest)`. `dest` is the same predictable staged or temp path used by the small-member write. UnRAR creates the file at that path. If a local attacker planted a symlink there, extraction writes through it (or UnRAR may replace the link, depending on platform). The name is known from PID and member index, so the plant can be done before the victim starts.

## Code
```rust
    if size > DECODE_IN_MEMORY {
        return header
            .extract_to(dest)
            .map_err(|err| map_unrar(err, had_password));
    }
```

## Data flow
- **Source:** Large RAR member; attacker-writable extract directory or temp directory
- **Sink:** `header.extract_to(dest)` (`crates/shellzip-core/src/extractor/rar.rs:407-408`)
- **Validation:** `dest` is `stage_path` or a `temp_dir` join with PID. No exclusive create in ShellZip before handing the path to UnRAR.

## Reachability trace
`extract_rar` / `copy_rar_index` / `list_hashed` -> `take_member` -> `extract_to(staged)`

## Impact
Same class as the `fs::write` path: decoded archive bytes can land on a symlink target the victim can write. Large members make the write more damaging.

## Mitigations checked
- ShellZip still chooses `dest` after `safe_join` of the final member path for extract; UnRAR is not given the raw archive member name.
- The staged filename remains predictable and is not opened by ShellZip with `create_new` first.
- Comment in the file notes `extract_to` has crashed on Windows CI; the call remains for members above 32 MiB.

## Recommendation
Create the staged file exclusively in ShellZip, then have UnRAR write only to that already-opened file if the API allows; otherwise extract into a private temp directory with an unguessable name and `create_new`.
