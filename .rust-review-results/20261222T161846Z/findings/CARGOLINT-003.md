---
id: CARGOLINT-003
bug_class: cargo-lint-config
title: Release and minisize profiles leave overflow-checks disabled
location: Cargo.toml:36
function: (file-level)
confidence: High
worker: worker-18
fp_verdict: TRUE_POSITIVE
fp_rationale: "Release and minisize profiles leave overflow-checks disabled while archive sizes are attacker-controlled; protocol treats this as a hardening gap."
severity: LOW
attack_vector: Both
exploitability: Theoretical
severity_rationale: "Defense-in-depth: shipped binaries wrap on overflow instead of panicking; source-level checked arithmetic is still required."
---

## Description
Cargo disables `overflow-checks` in release by default. The workspace `[profile.release]` sets LTO, one codegen unit, and strip, and does not turn overflow checks back on. `[profile.minisize]` inherits release, so the shipped SFX stub also wraps on overflow. ShellZip parses attacker-controlled sizes, offsets, and counts from archives; wrapping arithmetic in the binaries users run can bypass later bounds or ratio checks instead of panicking.

## Code
```36:45:Cargo.toml
[profile.release]
lto = true
codegen-units = 1
strip = true

# Size-sensitive binaries. `cargo build -p shellzip-sfx --profile minisize`
[profile.minisize]
inherits = "release"
opt-level = "z"
panic = "abort"
```

## Data flow
N/A — file-level finding (no attacker-controlled data flow)

## Reachability trace
N/A — file-level finding (no attacker-controlled data flow)

## Impact
Release `szip`, `shellzip`, `shellzip-sfx`, and `shellzip_shell` compile with overflow wrapping. Any remaining unchecked `+`/`*` on header-derived integers becomes silent wraparound rather than a panic. Debug/CI test builds still check overflow, so the shipped configuration is weaker than the configuration CI exercises.

## Mitigations checked
- No `overflow-checks` key exists in any `Cargo.toml`, workflow, or Makefile profile.
- Project rules ask for `checked_*` on archive integers; that is source-level discipline, not a profile backstop.
- `[profile.minisize] panic = "abort"` changes panic strategy only; it does not enable overflow checks.
- Default debug `overflow-checks = true` does not apply to `--release` or `--profile minisize` artifacts from `release.yml`.

## Recommendation
Set `overflow-checks = true` on `[profile.release]` (and therefore on `minisize`, unless a measured size exception is documented). Keep `checked_*` / `try_from` on untrusted lengths so overflow is an error even if a future profile turns checks off again.
