---
id: ATOMICRACE-001
bug_class: atomic-race
title: IEnumExplorerCommand::Next advances the cursor with a split load/store
location: crates/shellzip-shell/src/explorer_command.rs:283
function: Next
confidence: Medium
worker: worker-5
fp_verdict: LIKELY_TP
fp_rationale: "CommandEnum::Next load/store of AtomicUsize is not a single RMW; concurrent COM Next can lose updates. STA registration is a host convention, not a Rust exclusion."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local COM enumerator race can duplicate or skip menu items; STA makes concurrent Next uncommon and there is no memory unsafety."
---

## Description
`CommandEnum` stores its enumeration cursor in an `AtomicUsize`, which makes the COM object `Sync` and allows `&self` mutation. `Next` does not advance that cursor with a single read-modify-write. It loads the current index, returns `commands[index]`, then stores `index + 1`. `Ordering::SeqCst` on each individual operation does not make the load/compute/store sequence atomic. Two overlapping `Next` (or `Next` and `Skip`) calls can observe the same index, emit the same child command twice, and lose one increment.

The enumerator is created from `RootCommand::EnumSubCommands` and handed to Explorer. The Store package registers the class as `ThreadingModel="STA"`, which is meant to marshal calls onto one apartment thread. The `windows` `#[implement]` object is still `Send + Sync` at the Rust level, and COM clients (or a marshaler that treats an agile object as free-threaded) can invoke `Next` from more than one thread. STA registration is therefore a host convention, not a Rust-enforced exclusion of concurrent `&self` calls.

## Code
```rust
fn Next(
    &self,
    celt: u32,
    puicommand: *mut Option<IExplorerCommand>,
    pceltfetched: *mut u32,
) -> HRESULT {
    if celt == 0 || puicommand.is_null() {
        return E_INVALIDARG;
    }
    let index = self.index.load(Ordering::SeqCst);
    if index >= self.commands.len() {
        if !pceltfetched.is_null() {
            unsafe {
                *pceltfetched = 0;
            }
        }
        return S_FALSE;
    }
    let child: IExplorerCommand = ChildCommand::new(self.commands[index].action).into();
    unsafe {
        *puicommand = Some(child);
        if !pceltfetched.is_null() {
            *pceltfetched = 1;
        }
    }
    self.index.store(index + 1, Ordering::SeqCst);
    S_OK
}
```

## Data flow
- **Source:** Explorer (or any COM client) calling `IEnumExplorerCommand::Next` on the object returned by `RootCommand::EnumSubCommands` (`crates/shellzip-shell/src/explorer_command.rs:139`)
- **Sink:** split `index.load` / `index.store(index + 1)` (`crates/shellzip-shell/src/explorer_command.rs:283` and `:299`)
- **Validation:** `celt == 0` and null `puicommand` are rejected; `index >= commands.len()` ends enumeration. There is no exclusive lock and no `fetch_add` / `compare_exchange` around the cursor update. SeqCst does not fuse the two operations.

## Reachability trace
`DllGetClassObject` -> `ExplorerCommandFactory::CreateInstance` -> `RootCommand::EnumSubCommands` -> `CommandEnum::new` -> `IEnumExplorerCommand::Next`

## Impact
Concurrent enumeration can duplicate or skip cascade items (Add / Extract / Open). A skipped Extract command or a duplicated Invoke target is a local integrity failure of the Explorer menu. The race does not by itself produce a Rust data race on the `Vec` (`commands` is immutable after construction) and the bounds check uses the loaded index, so this is a lost-update race rather than an out-of-bounds access. Under BOTH, a local COM client that drives the enumerator from two threads can trigger it; remote archive bytes do not reach this cursor.

## Mitigations checked
- `xtask` AppxManifest sets `ThreadingModel="STA"` for `EXPLORER_COMMAND_CLSID`. That serializes apartment-marshaled calls for a well-behaved STA client. It does not change the Rust type: `CommandEnum` is `Sync`, and `Next` takes `&self`.
- `AtomicUsize` prevents a data race on the integer itself; it does not make load-then-store a single increment.
- `commands` is never mutated after `new`, so a torn index does not become a use-after-free of the vector.
- No `compare_exchange` loop or `Mutex<usize>` is present.

## Recommendation
Advance the cursor with one atomic RMW, for example a `compare_exchange` loop that publishes `index + 1` only after claiming `index`, or `fetch_add(1)` with a saturating clamp at `commands.len()`. A `Mutex<usize>` around the whole `Next` body is also sufficient. Apply the same RMW discipline to `Skip`.
