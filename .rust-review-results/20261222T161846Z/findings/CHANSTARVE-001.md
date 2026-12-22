---
id: CHANSTARVE-001
bug_class: channel-starvation
title: GUI job poll treats a dropped worker sender as still running
location: crates/shellzip-gui/src/app.rs:1476
function: poll
confidence: Medium
worker: worker-4
fp_verdict: LIKELY_TP
fp_rationale: "GUI poll only matches Ok from try_recv; a worker panic drops tx and listing/operation stay set. Archive-driven panics such as STRSLICE-001 can trigger this."
severity: MEDIUM
attack_vector: Remote
exploitability: Difficult
severity_rationale: "Remote archive that panics the GUI worker leaves the window stuck until restart; requires a panic, not just a Result error."
---

## Description
`worker::spawn` sends exactly one `JobDone` after `job()` returns. If the worker thread unwinds without sending, `tx` is dropped and the GUI `Receiver` is disconnected. `ShellZipApp::poll` only consumes `Ok` values from `try_recv()`, so `TryRecvError::Disconnected` is ignored the same way as `Empty`. `listing`, `browse_job`, `operation`, and related busy flags stay set. `refuse_operation` / `shell_locked` then reject further archive commands, and `update` keeps requesting repaint because `listing` or `operation` is still set.

Release GUI builds do not set `panic = "abort"` (only the SFX `minisize` profile does), so a panic in list/extract/test on the worker unwinds that thread instead of killing the process.

## Code
```rust
    fn poll(&mut self) {
        while let Ok(JobDone { outcome, elapsed }) = self.rx.try_recv() {
```

```rust
    std::thread::spawn(move || {
        let started = Instant::now();
        let outcome = match job() {
            Ok(outcome) => outcome,
            Err(Error::Interrupted) => Outcome::Finished {
                token,
                summary: "cancelled".to_string(),
            },
            Err(err) => Outcome::Failed {
                token,
                message: err.to_string(),
            },
        };
        let _ = tx.send(JobDone {
            outcome,
            elapsed: started.elapsed(),
        });
    });
```

## Data flow
- **Source:** Attacker-controlled archive bytes and member metadata consumed on the worker (`list_archive`, `extract`, `test`, preview, and similar jobs started from `start_list_with` / `spawn_extract`).
- **Sink:** `self.rx.try_recv()` in `crates/shellzip-gui/src/app.rs:1476`, which never matches `Disconnected`.
- **Validation:** `job()` `Result` errors become `Outcome::Failed`. Panics and any other thread exit that skips `tx.send` are not turned into `JobDone`. The tree loader, by contrast, marks itself dead when `send` fails.

## Reachability trace
`eframe::App::update` → `ShellZipApp::poll` → `try_recv`. Worker side: `start_list_with` / `spawn_extract` / other ops → `worker::spawn` → `job()` on attacker archive → panic skips send → `rx` disconnected → `listing` or `operation` remains.

## Impact
Under BOTH, a malicious archive that panics the GUI worker leaves the window stuck in “Opening …” or a running operation. Further opens and archive commands are refused until the process is restarted. This is availability loss on top of the panic itself.

## Mitigations checked
- `worker::spawn` maps `Error` to `Outcome::Failed`; that path still sends.
- `request_repaint` while `listing` / `operation` keeps the event loop alive, but `poll` still never observes disconnect.
- Default `[profile.release]` does not set `panic = "abort"`; only `[profile.minisize]` does, and that profile is used for the SFX stub, not `shellzip`.
- Tree loader `tx.send` failure calls `mark_loader_dead`; the job channel has no equivalent.

## Recommendation
Match `try_recv` fully: on `Disconnected`, clear `listing` / `operation` / in-flight job ids and show a failure. In `worker::spawn`, wrap `job()` in `std::panic::catch_unwind` and send `Outcome::Failed` before the thread exits. Keep the UI `Sender` clone so a single worker death does not disconnect the shared channel if other jobs still run; still treat a missing `JobDone` for the active token as failure.
