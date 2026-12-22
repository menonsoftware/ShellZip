---
id: SAFETYDOC-015
bug_class: safety-doc
title: CommandEnum::Next raw COM out-parameter writes have no SAFETY comment
location: crates/shellzip-shell/src/explorer_command.rs:293
function: Next
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "CommandEnum::Next COM out-parameter writes have no SAFETY comment; the drop-on-assign defect is INVFREE-001."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comment on enumerator out-slot writes."
---

## Description
`IEnumExplorerCommand::Next` writes `*puicommand` and optionally `*pceltfetched` in `unsafe` blocks with no `// SAFETY:` comments. The method also ignores `celt > 1` (only the first slot is filled), which makes the missing documentation more important.

## Code
```rust
        unsafe {
            *puicommand = Some(child);
            if !pceltfetched.is_null() {
                *pceltfetched = 1;
            }
        }
```

## Data flow
- **Source:** COM enumerator caller buffers.
- **Sink:** `Next`.
- **Validation:** `puicommand` null and `celt == 0` rejected; `celt` array length undocumented.

## Reachability trace
Win11 cascade -> `IEnumExplorerCommand::Next`

## Impact
Missing documentation of the enumerator out-array invariant.

## Mitigations checked
- Null `puicommand` returns `E_INVALIDARG`.
- No `// SAFETY:` comment.

## Recommendation
Document that `puicommand` points to `celt` writable slots, and fill or reject `celt != 1` according to the COM contract.
