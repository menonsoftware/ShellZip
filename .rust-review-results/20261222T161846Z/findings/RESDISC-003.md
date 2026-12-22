---
id: RESDISC-003
bug_class: result-discarded
title: Linux Velopack pack ignores GPG signing failure
location: xtask/src/main.rs:250
function: pack
confidence: High
worker: worker-12
fp_verdict: LIKELY_FP
fp_rationale: "xtask pack discards gpg_sign_dir Result, but this is a maintainer release path with no remote-archive or local-unprivileged attacker flow."
---

## Description
After a successful `vpk pack` on the Linux channel, `pack` calls `gpg_sign_dir(&output)` and discards the `Result` with `let _ =`. If `GPG_PRIVATE_KEY` or `GPG_KEY_ID` is set and signing fails (missing `gpg`, bad key, write error), `pack` still returns `Ok(())`. Release artifacts can be published without the detached signatures the signing step is meant to produce. Other xtask paths propagate the same function (`xtask/src/main.rs:1524`).

## Code
```rust
    if channel == "linux" {
        let _ = gpg_sign_dir(&output);
    }
    Ok(())
```

## Data flow
- **Source:** N/A as attacker archive input; the discarded Result is the signing step for release outputs under `finding_scope_root`
- **Sink:** `let _ = gpg_sign_dir(&output)` (`xtask/src/main.rs:250`)
- **Validation:** `gpg_sign_dir` returns `Ok` when no key is configured, and `Err` when signing was requested and failed. The caller drops that `Err`.

## Reachability trace
Release / `xtask pack` -> `pack` -> `gpg_sign_dir` (Result discarded)

## Impact
A Linux release can complete unsigned even though signing was enabled. Consumers of Velopack/GitHub packages lose the detached-signature check. Combined with the GUI update path (`shellzip-gui/src/update.rs`), that weakens update integrity if signature verification is expected downstream.

## Mitigations checked
- `gpg_sign_dir` itself fails closed when keys are set and files cannot be signed (`xtask/src/main.rs:1527-1583`).
- The dedicated sign command at line 1524 propagates the error.
- `pack` is the path that swallows it.

## Recommendation
Return `gpg_sign_dir(&output)?` from `pack` so a requested signing failure fails the release job.
