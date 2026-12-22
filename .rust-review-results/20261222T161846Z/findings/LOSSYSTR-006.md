---
id: LOSSYSTR-006
bug_class: lossy-str-conversion
title: Packaged IExplorerCommand launch replaces non-UTF-8 paths with empty strings
location: crates/shellzip-shell/src/explorer_command.rs:377
function: launch_package_shellzip
confidence: Medium
worker: worker-12
fp_verdict: LIKELY_TP
fp_rationale: "launch_package_shellzip uses to_str().unwrap_or(\"\") for quoted cmdline and packaged activation; non-Unicode paths become empty args."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local Store command launch integrity issue on rare non-Unicode Explorer paths."
---

## Description
The Store surrogate command `launch_package_shellzip` converts selected paths with `to_str().unwrap_or("")` before quoting and, when an AUMID is present, before `activate_packaged_shellzip`. Non-Unicode paths become empty arguments. Distinct selections can collapse to the same empty string, and the activated app does not receive the original Explorer paths.

## Code
```rust
    let arg_refs: Vec<&str> = if flag.is_empty() {
        files.iter().map(|p| p.to_str().unwrap_or("")).collect()
    } else {
        std::iter::once(flag)
            .chain(files.iter().map(|p| p.to_str().unwrap_or("")))
            .collect()
    };
    let cmdline = quote_command_line(&exe.to_string_lossy(), &arg_refs);
    ...
        return activate_packaged_shellzip(&aumid, &arg_refs);
```

## Data flow
- **Source:** `IShellItemArray` paths from `paths_from_items`
- **Sink:** `p.to_str().unwrap_or("")` (`explorer_command.rs:377` and `:380`)
- **Validation:** Command-line length is checked after quoting, but empty rewritten args still pass that check.

## Reachability trace
Store Explorer command -> `IExplorerCommand::Invoke` -> `launch_package_shellzip` -> `to_str().unwrap_or("")` -> packaged activation or `Command` args

## Impact
The packaged context-menu path can launch ShellZip with empty or collided file arguments when a selected path is not valid Unicode. Unlike the classic menu's unpackaged branch, this function uses `arg_refs` for the quoted command line as well.

## Mitigations checked
- `display_path` drops items whose display name is empty, but a non-UTF-8 `PathBuf` can still be present.
- Length cap on the quoted command line does not restore dropped path text.

## Recommendation
Pass the original path strings via UTF-16/`OsStr` quoting, or refuse to launch if any path fails `to_str()`. Do not map failures to `""`.
