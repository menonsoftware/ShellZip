---
id: MSRV-001
bug_class: msrv-mismatch
title: Workspace members never inherit rust-version, so Cargo reports none
location: Cargo.toml:25
function: (file-level)
confidence: High
worker: worker-18
also_known_as: [MSRV-002]
locations:
  - Cargo.toml:25
fp_verdict: TRUE_POSITIVE
fp_rationale: "Carrying MSRV-001 plus absorbed MSRV-002: members do not inherit rust-version, and declared 1.88 is below sysinfo/aes/uuid floors. Protocol: missing MSRV is TP+LOW."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Build/MSRV hygiene gap with no attacker data flow."
---

## Description
`[workspace.package]` declares `rust-version = "1.88"`, and README / BUILDING.md tell users that is the workspace MSRV. Cargo only applies `[workspace.package]` fields when a member sets `field.workspace = true`. Every member inherits `version`, `edition`, `license`, and `publish`, and none inherit `rust-version`. `cargo metadata --no-deps` reports `rust_version=None` for `shellzip-core`, `shellzip-cli`, `shellzip-gui`, `shellzip-sfx`, `shellzip-integrate`, `shellzip-shell`, and `xtask`.

`rust-toolchain.toml` pins `channel = "stable"` (this host: 1.99.1), and CI/release use `dtolnay/rust-toolchain@stable`. Nothing in the manifests makes Cargo refuse a compiler older than the documented MSRV, and nothing records the real compiler floor of the dependency graph.

## Code
```20:25:Cargo.toml
[workspace.package]
version = "0.1.24"
edition = "2024"
license = "MIT"
publish = false
rust-version = "1.88"
```

```1:6:crates/shellzip-core/Cargo.toml
[package]
name = "shellzip-core"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true
```

## Data flow
N/A — file-level finding (no attacker-controlled data flow)

## Reachability trace
N/A — file-level finding (no attacker-controlled data flow)

## Impact
A builder on an older stable than the real requirement gets a late compile error from a dependency or language feature instead of Cargo’s rust-version check. The documented 1.88 floor is not what Cargo enforces. Combined with a floating `stable` toolchain, the project can silently move past the advertised MSRV.

## Mitigations checked
- `cargo metadata --no-deps --format-version 1` listed `rust_version=None` for all seven workspace members.
- Grep of `**/Cargo.toml` found `rust-version` only on the workspace root.
- `.cursor/rules/cargo-manifest.mdc` tells members to inherit version/edition/license/publish and never override rust-version per crate, but does not require `rust-version.workspace = true`.
- CI does not run an MSRV job; it builds with current stable.

## Recommendation
Add `rust-version.workspace = true` to every member `[package]` table. After that, set the workspace value to the actual minimum required by language features and dependencies (see MSRV-002), and pin or document the toolchain separately from that MSRV.
