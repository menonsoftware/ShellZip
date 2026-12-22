---
id: ATOMICRACE-002
bug_class: atomic-race
title: IEnumExplorerCommand::Skip advances the cursor with a split load/store
location: crates/shellzip-shell/src/explorer_command.rs:305
function: Skip
confidence: Medium
worker: worker-5
fp_verdict: LIKELY_TP
fp_rationale: "CommandEnum::Skip uses the same split load/store cursor update as Next; overlapping Skip/Next/Reset can lose enumerator updates."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local logical race on Explorer command enumeration; STA serializes typical clients and impact is menu integrity only."
---

## Description
`CommandEnum::Skip` uses the same split cursor update as `Next`: load the current index, compute `index + celt` clamped to `commands.len()`, then store the result. Concurrent `Skip`/`Next`/`Reset` calls can lose updates, so a later `Next` may re-emit a command that `Skip` intended to drop, or skip past a command that `Next` already claimed.

`SeqCst` on the load and the store does not combine them into one read-modify-write. The type is `Sync`, so the COM `&self` methods may run together if the host or marshaler does not keep the enumerator on a single thread.

## Code
```rust
fn Skip(&self, celt: u32) -> WinResult<()> {
    let add = usize::try_from(celt).unwrap_or(usize::MAX);
    let index = self.index.load(Ordering::SeqCst);
    let next = index.saturating_add(add).min(self.commands.len());
    self.index.store(next, Ordering::SeqCst);
    if next == index && celt > 0 && index >= self.commands.len() {
        Err(S_FALSE.into())
    } else {
        Ok(())
    }
}
```

## Data flow
- **Source:** COM client calling `IEnumExplorerCommand::Skip` on the enumerator created in `RootCommand::EnumSubCommands` (`crates/shellzip-shell/src/explorer_command.rs:139`)
- **Sink:** split `index.load` / saturating add / `index.store` (`crates/shellzip-shell/src/explorer_command.rs:305`–`:307`)
- **Validation:** `celt` is converted with `try_from` and the sum is clamped to `commands.len()`. That prevents wrapping the stored index past the end. It does not serialize the load/store pair against a concurrent `Next` or `Skip`.

## Reachability trace
`DllGetClassObject` -> `ExplorerCommandFactory::CreateInstance` -> `RootCommand::EnumSubCommands` -> `CommandEnum::new` -> `IEnumExplorerCommand::Skip`

## Impact
A lost `Skip` update leaves the enumerator pointing at an earlier command than the client requested, so the next `Next` can return a verb the client already consumed or skipped. Combined with concurrent `Next`, the cascade can duplicate or omit ShellZip Explorer commands. This is a logical race on menu enumeration, not a memory-safety bug. Remote archive content does not feed this cursor; a local COM client that overlaps enumerator calls can.

## Mitigations checked
- Store package `ThreadingModel="STA"` (`xtask/src/main.rs:1385`) is the intended COM serialization. The Rust object remains `Sync`.
- Saturating arithmetic and `.min(self.commands.len())` keep the stored index in range even if `celt` is huge.
- `Reset` is a plain `store(0)` and races with `Skip` in the same way: the last writer wins, with no happens-before between overlapping cursor updates beyond SeqCst on each atomic op.
- No `fetch_add` or `compare_exchange` is used.

## Recommendation
Replace the load/compute/store with a `compare_exchange` loop that writes `min(len, index + add)` only if the index is still the value that was read. Keep `Next` on the same RMW protocol so `Skip` and `Next` cannot claim the same slot.
