# Coverage gate — worker-18 (cluster static-hygiene)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| CARGOLINT | cargo-lint-config | filed: CARGOLINT-001, CARGOLINT-002, CARGOLINT-003 |
| MSRV | msrv-mismatch | filed: MSRV-001, MSRV-002 |
| DEPRECAPI | deprecated-api | cleared (searched mem::uninitialized/zeroed, try!, Error::description/cause, home_dir, spin_loop_hint, ONCE_INIT, PanicInfo, deprecated temp/crypto APIs, zip sanitized_name/zip64_comment; cargo check --workspace --all-targets with -W deprecated produced no warnings) |
