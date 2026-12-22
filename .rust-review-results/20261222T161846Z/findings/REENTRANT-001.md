---
id: REENTRANT-001
bug_class: reentrancy-unsafe
title: RAR extract holds the process-global UnRAR mutex across blocking user callbacks
location: crates/shellzip-core/src/extractor/rar.rs:125
function: extract_rar
confidence: High
worker: worker-4
fp_verdict: TRUE_POSITIVE
fp_rationale: "extract_rar holds non-reentrant unrar_lock across selected/progress/decide; GUI Ask recv and CLI stdin wait while the process-global mutex is held."
severity: MEDIUM
attack_vector: Both
exploitability: Reliable
severity_rationale: "Crafted RAR plus an existing dest name stalls all other RAR work in-process for the prompt duration; library callbacks that re-enter RAR deadlock."
---

## Description
`extract_rar` takes the process-global, non-reentrant `unrar_lock()` and keeps `_lock` alive for the whole extract. While that guard is live it invokes three caller-supplied callbacks on the same thread: `selected`, `progress` (`ProgressSink`), and `decide` (`ConflictDecider`). `std::sync::Mutex` is not reentrant, so any callback that lists, tests, extracts, or copies from a RAR archive on this thread deadlocks on `LOCK.lock()`.

The GUI conflict path makes the hold last for unbounded user time: `Overwrite::Ask` calls `destination` → `decide` → `decide_member`, which `recv()`s until the window answers. A background RAR extract can sit on that dialog while `start_list_with` still launches a browse job (`shell_locked` is false for background ops). That browse worker then blocks in `list_rar` on the same mutex until the user dismisses the prompt.

`test_rar` (line 70) and `copy_rar_index` (line 205) hold the same mutex across `ProgressSink` / `Write` callbacks; `extract_rar` is the site that also blocks on `decide`.

## Code
```rust
pub fn extract_rar(
    path: &Path,
    opts: &ExtractOpts,
    decide: Option<&ConflictDecider<'_>>,
    selected: &dyn Fn(&str) -> bool,
    progress: &dyn ProgressSink,
) -> Result<ExtractReport, Error> {
    let _lock = unrar_lock();
    refuse_multipart(path)?;
    let mut archive = open_process(path, opts.password.as_ref())?;
    progress.begin(&format!("extract {}", path.display()), 0);
    // ...
        if name.is_empty() || !selected(&name) {
            archive = header.skip().map_err(|err| map_unrar(err, had_password))?;
            continue;
        }
    // ...
        match destination(&name, opts, opts.flat, false, modified, decide)? {
```

```rust
fn unrar_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
```

```rust
    match replies.recv() {
        Ok(AskReply::Replace) => Ok(ConflictChoice::Overwrite),
        // ...
        Ok(AskReply::Cancel) | Err(_) => Err(shellzip_core::Error::Interrupted),
    }
```

## Data flow
- **Source:** Attacker-controlled RAR member names and payloads (`extract` / GUI extract / `szip x`). Collision with an existing destination file is enough to enter `Overwrite::Ask`. Local destination layout is also attacker-influenced under BOTH when another user can plant files, but a normal extract into a non-empty folder is sufficient.
- **Sink:** `unrar_lock()` at `crates/shellzip-core/src/extractor/rar.rs:125`, still held at `selected` (`:140`), `progress.*`, and `destination(..., decide)` (`:173`).
- **Validation:** The mutex serializes UnRAR correctly for non-reentrant callers. It does not drop the guard before callbacks. GUI `decide_member` (`crates/shellzip-gui/src/app.rs:3022`) blocks on `replies.recv()`. CLI `Ask::decide` (`crates/shellzip-cli/src/ui.rs:117`) blocks on stdin. Neither shipped callback re-enters UnRAR, but both run while the global lock is held. `name_filter` does not re-enter.

## Reachability trace
GUI: `ShellZipApp::spawn_extract` → `worker::spawn` → `shellzip_core::extract` → `Opened::extract_to` → `extract_rar` → `destination` → `decide_member` (`recv` while `_lock` lives).
CLI: `commands::extract` → `unpack(..., Some(&decide), ...)` → `extract_rar` → `Ask::decide` (stdin while `_lock` lives).
Library: `shellzip_core::extract(..., Some(&decide), progress)` with any `ConflictDecider` / `ProgressSink`.

## Impact
Under BOTH, a crafted RAR plus an existing destination name stalls every other RAR list/test/extract/print in the process for as long as the overwrite prompt is unanswered. In the GUI, a background extract can freeze opening another RAR. A `ConflictDecider` or `ProgressSink` that touches RAR on the same thread deadlocks the extract permanently. UnRAR itself stays serialized; the failure is availability of all RAR work, not memory corruption.

## Mitigations checked
- `unrar_lock` recovers poison and is taken on every public RAR entry (`list_rar`, `test_rar`, `extract_rar`, `copy_rar_index`). That prevents concurrent UnRAR use; it does not make the mutex reentrant or safe to hold across callbacks.
- GUI `refuse_operation` blocks a second archive operation, but `start_list_with` only checks `shell_locked()`, which is false during a background extract.
- `ProgressSink` docs say implementations must be cheap and non-blocking; `extract_rar` still holds the UnRAR mutex while calling them.
- Workspace `unsafe_code` lints do not affect `std::sync::Mutex` deadlock.

## Recommendation
Drop `_lock` before `selected`, `progress`, and `decide`. Re-acquire only around UnRAR calls (`open_process`, `read_header`, `skip`, `test`, `read` / `extract_to`). Do not wait on user I/O or channel `recv` while the global UnRAR mutex is held. If UnRAR state cannot survive unlock, copy the needed header fields, unlock, run callbacks, then re-lock and continue.
