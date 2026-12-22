---
id: LOSSYSTR-005
bug_class: lossy-str-conversion
title: Classic Explorer menu replaces non-UTF-8 paths with empty strings for packaged launch
location: crates/shellzip-shell/src/windows_ext.rs:318
function: launch_shellzip
confidence: Medium
worker: worker-12
fp_verdict: LIKELY_TP
fp_rationale: "Packaged launch_shellzip maps Path::to_str failure to empty args; unpaired UTF-16 surrogates are possible though uncommon on Windows."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local Explorer packaged launch can drop non-Unicode paths to empty arguments; unpackaged CreateProcess keeps PathBuf."
---

## Description
`launch_shellzip` builds `arg_refs` with `p.to_str().unwrap_or("")`. Paths that are not valid Unicode become empty arguments. For a packaged install, those `arg_refs` are passed to `activate_packaged_shellzip`. Distinct non-Unicode paths collapse to `""`, so the launched GUI can receive empty file arguments instead of the Explorer selection. The non-packaged `CreateProcess` path later uses `command.arg(file)` with the original `PathBuf`, so the empty-string rewrite is specific to the packaged activation branch (and to the unused quoted line).

## Code
```rust
    let arg_refs: Vec<&str> = if flag.is_empty() {
        files.iter().map(|p| p.to_str().unwrap_or("")).collect()
    } else {
        std::iter::once(flag)
            .chain(files.iter().map(|p| p.to_str().unwrap_or("")))
            .collect()
    };
    if let Some(aumid) = launch_aumid_for(&exe) {
        let _ = quote_command_line(&exe.to_string_lossy(), &arg_refs);
        return activate_packaged_shellzip(&aumid, &arg_refs);
    }
```

## Data flow
- **Source:** Explorer shell item paths collected into `files`
- **Sink:** `p.to_str().unwrap_or("")` (`windows_ext.rs:318` and `:321`)
- **Validation:** Empty `paths` is rejected before launch (`windows_ext.rs:202-204`), but a non-empty list of non-UTF-8 paths becomes empty strings and is still launched.

## Reachability trace
Explorer context menu -> `IContextMenu::InvokeCommand` -> `launch_shellzip` -> `to_str().unwrap_or("")` -> `activate_packaged_shellzip`

## Impact
On a Store/MSIX install, selecting files whose paths are not valid Unicode can activate ShellZip with empty arguments. The operation may run against the wrong inputs or no inputs. Distinct paths collide as `""`.

## Mitigations checked
- Unpackaged launch passes original `PathBuf` values to `Command::arg`.
- `quote_command_line` itself is infallible (`integrate/src/argv.rs`); the discarded Result is unrelated.
- Windows paths are usually well-formed UTF-16, but `Path::to_str` still fails on unpaired surrogates.

## Recommendation
Keep `OsStr`/`Path` arguments for packaged activation, or fail the invoke if any selected path is not valid Unicode. Do not substitute `""`.
