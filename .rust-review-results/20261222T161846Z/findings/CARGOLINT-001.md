---
id: CARGOLINT-001
bug_class: cargo-lint-config
title: shellzip-shell crate root allows unsafe_code for the entire Windows crate
location: crates/shellzip-shell/src/lib.rs:5
function: (file-level)
confidence: High
worker: worker-18
fp_verdict: TRUE_POSITIVE
fp_rationale: "shellzip-shell crate-root allow(unsafe_code) on Windows silences the deny lint for the whole COM crate; hardening gap per protocol."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Defense-in-depth lint gap on the Explorer DLL; not itself an attacker-triggered defect."
---

## Description
`shellzip-shell` opts out of the workspace `unsafe_code = "forbid"` by setting `unsafe_code = "deny"` in `Cargo.toml`, then immediately weakens that deny with a crate-root `#![cfg_attr(windows, allow(unsafe_code))]`. On Windows the lint no longer fires for any `unsafe` in the crate, including future modules. Sibling FFI crates (`shellzip-sfx`, `shellzip-gui`) keep `deny` and attach `#[allow(unsafe_code)]` only to the functions that actually perform FFI.

The Explorer COM DLL is in-process in Explorer and receives shell item paths, so unscoped `unsafe` is a safety-lint gap on a high-trust boundary.

## Code
```5:5:crates/shellzip-shell/src/lib.rs
#![cfg_attr(windows, allow(unsafe_code))] // COM shell extension FFI
```

```35:39:crates/shellzip-shell/Cargo.toml
[lints.rust]
unsafe_code = "deny"

[lints.clippy]
all = { level = "warn", priority = -1 }
```

## Data flow
N/A — file-level finding (no attacker-controlled data flow)

## Reachability trace
N/A — file-level finding (no attacker-controlled data flow)

## Impact
The `unsafe_code` lint cannot catch newly added `unsafe` in `windows_ext.rs`, `explorer_command.rs`, or any later module. Unreviewed FFI or raw-pointer code can land without a targeted allow, which is how COM/Win32 bugs typically enter this crate.

## Mitigations checked
- Workspace `[workspace.lints.rust] unsafe_code = "forbid"` does not apply: the package replaces rust lints with `deny`.
- `shellzip-core` and `shellzip-integrate` keep `#![forbid(unsafe_code)]`.
- `shellzip-sfx` and `shellzip-gui` use function-level `#[allow(unsafe_code)]` with comments. `shellzip-shell` does not.
- CI `clippy -D warnings` still runs, but `allow(unsafe_code)` silences the rustc lint the comment claims to restrict to COM glue.

## Recommendation
Drop the crate-root allow. Keep `unsafe_code = "deny"` and put `#[allow(unsafe_code)]` on each COM/Win32 function or `unsafe` block, matching `shellzip-sfx` and `shellzip-gui`. Prefer `unsafe_op_in_unsafe_fn = "deny"` as well so `unsafe fn` bodies still need inner `unsafe` blocks.
