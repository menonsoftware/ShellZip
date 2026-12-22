---
id: SAFETYDOC-016
bug_class: safety-doc
title: display_path_with GetDisplayName and CoTaskMemFree have no SAFETY comments
location: crates/shellzip-shell/src/explorer_command.rs:359
function: display_path_with
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "display_path_with GetDisplayName/to_string/CoTaskMemFree unsafe blocks have no SAFETY comments; free-after-read order looks correct."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comments on COM string ownership."
---

## Description
`display_path_with` calls `GetDisplayName`, `to_string`, and `CoTaskMemFree` in separate `unsafe` blocks with no `// SAFETY:` comments. The COM-allocated string must be freed exactly once after the last read.

## Code
```rust
    let name = unsafe { item.GetDisplayName(sigdn).ok()? };
    let text = unsafe { name.to_string().ok() };
    unsafe {
        CoTaskMemFree(Some(name.0 as *const _));
    }
```

## Data flow
- **Source:** `IShellItem` from the shell item array.
- **Sink:** `display_path_with`.
- **Validation:** `ok()?` on COM failures; free happens even if `to_string` fails. No safety docs.

## Reachability trace
`paths_from_items` -> `display_path` -> `display_path_with`

## Impact
Missing documentation of the COM string ownership invariant. The free-after-read order looks correct.

## Mitigations checked
- `CoTaskMemFree` runs after `to_string`.
- No `// SAFETY:` comments.

## Recommendation
Add `// SAFETY:` comments for the shell-allocated PWSTR lifetime and the matching free.
