---
id: RESDISC-004
bug_class: result-discarded
title: Shell DLL install treats dual canonicalize failure as "already installed"
location: crates/shellzip-integrate/src/install/windows.rs:428
function: install_shell_dll
confidence: Medium
worker: worker-12
fp_verdict: LIKELY_TP
fp_rationale: "install_shell_dll treats None == None canonicalize failure as same file when dest exists, skipping the DLL copy."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local integrate can report success while leaving a stale Explorer DLL; both canonicalize calls must fail."
---

## Description
`install_shell_dll` decides the source and destination are the same file with `source.canonicalize().ok() == dest.canonicalize().ok() && dest.is_file()`. In Rust, `None == None` is true. If both `canonicalize` calls fail and `dest` already exists as a file, `same` is true and the function returns `Ok(dest)` without copying. Integrate then reports success while leaving a stale or unexpected `shellzip_shell.dll` in place. The Explorer extension is loaded in-proc, so skipping the update is security-relevant.

## Code
```rust
    let same = source.canonicalize().ok() == dest.canonicalize().ok() && dest.is_file();
    if same {
        return Ok(dest);
    }
```

## Data flow
- **Source:** Integrate paths for the built DLL and `%LOCALAPPDATA%` destination
- **Sink:** `.ok()` on both `canonicalize` results compared for equality (`windows.rs:428`)
- **Validation:** `dest.is_file()` only checks that something exists at the destination, not that it matches `source`. Copy errors are otherwise propagated.

## Reachability trace
`shellzip --integrate` / Velopack `run_integrate` -> `integrate` -> `install_shell_dll` -> canonicalize `.ok()` compare

## Impact
A failed path resolution can skip replacing the in-proc Explorer DLL. The user believes integrate succeeded. An older or unexpected DLL remains loaded on the next Explorer start. Under LOCAL_UNPRIVILEGED, a dest that exists but cannot be canonicalized is enough to take this path if source canonicalize also fails.

## Mitigations checked
- If only one canonicalize fails, `None == Some(_)` is false and copy proceeds.
- If `dest` is not a file, `same` is false.
- Copy still runs when canonicalize succeeds and the paths differ.
- No explicit handling of canonicalize errors.

## Recommendation
Treat canonicalize failure as "not the same file" (or return the error). Compare canonical paths only when both calls succeed, then copy when they differ or when either call fails.
