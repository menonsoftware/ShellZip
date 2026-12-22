---
threat_model: BOTH
severity_filter: all
scope_subpath: .
finding_scope_root: .
context_roots: .
has_unsafe: true
has_ffi: true
has_concurrency: true
has_async: false
has_packed_repr: false
has_fs_io: true
output_dir: /home/ajaymenon/code/ShellZip/.rust-review-results/20261222T161846Z
cargo_manifest: workspace
---

# ShellZip security-review context

## Purpose

ShellZip is a Rust archive manager: desktop window (`shellzip`), CLI (`szip`), and self-extracting stub (`shellzip-sfx`). The library crate `shellzip-core` packs and unpacks ZIP, 7z, tar, gzip, and zstd, and extracts xz, bzip2, and RAR. Front ends stay thin; archive bytes, entry names, and declared sizes are treated as untrusted.

## Scope

`finding_scope_root` is the whole repository (`.`). Findings must sit in this tree. Workers may read the rest of the repo (`context_roots=.`) to trace callers, wrappers, Cargo config, and mitigations. Out of scope: third-party crate internals except as they affect ShellZip call sites, and secret/key zeroization coverage (not part of this workflow).

## Entry points

- **Files / archives:** `szip` and `shellzip` open user-supplied archives. Format detection uses magic bytes. Extract, list, test, print, add, update, delete, rename, and SFX wrap/unwrap all consume attacker-controlled archive content.
- **CLI:** `szip <command> [options] <archive> [files…]` including WinRAR-style switches (`-p`, `-mt`, `-sfx`, `-hp`, `-si`, …). Passwords from `--password`, prompt, or `SZIP_PASSWORD`.
- **GUI / IPC:** eframe window; drag-and-drop; Windows Explorer COM DLL (`shellzip_shell`) starts `shellzip.exe`. File associations via `shellzip --integrate`.
- **SFX:** stub locates a 24-byte trailer, then extracts ZIP or 7z payload. Windows setup dialogs and Linux zenity/kdialog folder pickers.
- **Network:** optional Velopack/GitHub update check in the GUI. No general network archive fetch.
- **FFI:** Windows COM (`extern "system"`) in `shellzip-shell`; Win32 dialogs in `shellzip-sfx`; one Win32 package-identity call in the GUI. UnRAR is linked when the `rar` feature is on.
- **serde:** settings TOML in the GUI; not a primary untrusted-archive parser.

## Trust boundaries

- Archive member names, symlink targets, declared sizes, CRCs, and compressed streams are untrusted (REMOTE and BOTH).
- Destination paths, overwrite choices, and CLI/GUI options come from the local user; under LOCAL_UNPRIVILEGED, another local user may still supply archives, filenames, and environment (`SZIP_PASSWORD`).
- The Explorer DLL runs in-proc in Explorer and receives shell item paths.
- SFX packages are self-contained executables that extract their own payload.
- `shellzip-core` forbids `unsafe`. `shellzip-sfx`, `shellzip-shell`, and the GUI opt into `unsafe_code = "deny"` with targeted `allow` for FFI.

## Existing hardening

- Workspace `unsafe_code = "forbid"`; clippy `all = warn` treated as errors in CI (`-D warnings`).
- `shellzip-core` uses `#![forbid(unsafe_code)]`.
- Documented zip-slip checks: `safe_rel` then `safe_join`; symlink targets must stay inside dest unless `--allow-unsafe-links`.
- Zip-bomb defaults: 64 GiB uncompressed (`--max-size`) and 1_000_000:1 ratio (`--max-ratio`); streaming through a fixed buffer.
- Permission restore drops setuid/setgid/world-writable. Atomic temp-then-rename updates. Passwords in a `Password` newtype with `zeroize`.
- CI on Windows and Linux: `cargo deny`, fmt, clippy, tests. No dedicated fuzz target or MIRI job in the default CI workflow.
- `deny.toml` ignores several zip/zstd RUSTSEC items on the claim that ShellZip never calls `ZipArchive::extract`.
