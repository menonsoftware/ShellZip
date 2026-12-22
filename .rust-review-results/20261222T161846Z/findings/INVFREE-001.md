---
id: INVFREE-001
bug_class: invalid-free
title: IEnumExplorerCommand::Next drops the previous Option in an uninitialized COM out slot
location: crates/shellzip-shell/src/explorer_command.rs:294
function: Next
confidence: High
worker: worker-2
also_known_as: [UAF-001]
locations:
  - crates/shellzip-shell/src/explorer_command.rs:294
fp_verdict: TRUE_POSITIVE
fp_rationale: "Carrying framings invalid-free and absorbed use-after-free: *puicommand = Some(child) drops the previous Option in a COM [out] slot that may be uninitialized or already Released."
severity: HIGH
attack_vector: Local
exploitability: Reliable
severity_rationale: "Local COM Next can Release garbage or a dangling IExplorerCommand in the Store surrogate/Explorer path; memory corruption, exploitability depends on caller slot reuse."
---

## Description
`CommandEnum::Next` implements `IEnumExplorerCommand::Next`. The COM signature is `[out] IExplorerCommand **pUICommand`: the enumerator must write newly `AddRef`'d pointers into a caller-allocated array. windows 0.61 maps that array to `*mut Option<IExplorerCommand>`. `Option<IExplorerCommand>` drops by calling `IUnknown::Release` when the niche is non-null.

The implementation assigns `*puicommand = Some(child)`. Assignment drops the previous `Option` first. COM `[out]` slots are not required to be initialized or null. Dropping an uninitialized or leftover bit pattern runs `Release` on a garbage vtable pointer (invalid free / wild call). That is exactly the INVFREE pattern of assigning into uninitialized memory and dropping garbage.

## Code
```rust
        let child: IExplorerCommand = ChildCommand::new(self.commands[index].action).into();
        unsafe {
            *puicommand = Some(child);
            if !pceltfetched.is_null() {
                *pceltfetched = 1;
            }
        }
```

windows 0.61 `IEnumExplorerCommand_Impl`:

```rust
fn Next(&self, celt: u32, puicommand: *mut Option<IExplorerCommand>, pceltfetched: *mut u32) -> windows_core::HRESULT;
```

MSDN: `pUICommand` is `[out]` "Address of an IExplorerCommand interface pointer array of celt elements that, when this method returns, is an array of pointers to the retrieved elements."

## Data flow
- **Source:** COM caller (Explorer or any local process that can `CoCreateInstance` the Store `IExplorerCommand` CLSID) supplies `pUICommand` (`explorer_command.rs:277`)
- **Sink:** `*puicommand = Some(child)` (`explorer_command.rs:294`)
- **Validation:** null `puicommand` and `celt == 0` are rejected. The code never treats the slot as write-only (`ptr::write`) and never requires the previous value to be `None`.

## Reachability trace
Store/MSIX Explorer command -> `IExplorerCommand::EnumSubCommands` -> `CommandEnum::Next`

A local unprivileged process can also activate the registered surrogate and call `Next` with an uninitialized output array.

## Impact
Invalid `Release` / crash / possible code execution in the COM surrogate or Explorer when the Windows 11 compact menu enumerates ShellZip subcommands. Under BOTH, the caller controls the output buffer contents.

## Mitigations checked
- `puicommand.is_null()` is checked.
- `celt == 0` returns `E_INVALIDARG`.
- Explorer often stack-zeros enumerator outputs, which would make the first assignment drop `None`. COM does not require that, and a reused slot after the caller `Release`s is not null.
- No `ptr::write` / `ManuallyDrop` is used.

## Recommendation
Write the out slot without dropping the previous value: `unsafe { puicommand.write(Some(child)); }`. Do not read or `Release` whatever the caller left in an `[out]` interface array.
