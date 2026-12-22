---
id: CHANSTARVE-002
bug_class: channel-starvation
title: SFX extract dialog treats a dropped worker sender as still busy
location: crates/shellzip-sfx/src/setup.rs:688
function: finish_if_ready
confidence: Medium
worker: worker-4
fp_verdict: LIKELY_TP
fp_rationale: "SFX finish_if_ready treats Disconnected like Empty; shipped minisize uses panic=abort so a worker panic kills the process, but debug/non-minisize hangs the dialog."
severity: LOW
attack_vector: Remote
exploitability: Difficult
severity_rationale: "Shipped SFX aborts on panic; hang requires a non-abort build and a worker that exits without sending."
---

## Description
Windows SFX setup starts extract on a worker thread and stores the result `Receiver` in `SetupState::inbox`. The worker sends one `Result` and posts `WM_EXTRACT_DONE`. `finish_if_ready` only handles `Ok` from `try_recv()`. Both `Empty` and `Disconnected` take `Err(_) => return`, so a worker that exits without sending leaves `busy == true`. `request_close` refuses to `EndDialog` while busy, `on_extract` returns immediately, and the progress timer keeps polling. The setup window stays stuck until the process is killed.

Release SFX is built with `[profile.minisize]` (`panic = "abort"`), which turns a worker panic into process death. Debug / non-minisize builds unwind, drop `tx`, and hit this hang. The `Err(_)` match is still wrong for any future path that drops the sender without aborting.

## Code
```rust
            match inbox.try_recv() {
                Ok(result) => {
                    state.busy = false;
                    result
                }
                Err(_) => return,
            }
```

```rust
        state.worker = Some(std::thread::spawn(move || {
            let mut opts = ExtractOpts::new(&dest);
            opts.password = password;
            opts.overwrite = Overwrite::Always;
            let result = extract(&exe, &opts, None, progress.as_ref());
            opts.password = None;
            let _ = tx.send(result);
            unsafe {
                let _ = PostMessageW(ui as HWND, WM_EXTRACT_DONE, 0, 0);
            }
        }));
```

```rust
        let busy = state_mut(hwnd).is_some_and(|state| {
            if state.busy {
                state.progress.cancel.store(true, Ordering::Release);
            }
            state.busy
        });
        if !busy {
            EndDialog(hwnd, 2);
        }
```

## Data flow
- **Source:** Attacker-controlled SFX payload (ZIP or 7z) extracted by `shellzip_core::extract` on the worker. The stub opens its own image; a crafted package is the REMOTE/BOTH archive input.
- **Sink:** `inbox.try_recv()` at `crates/shellzip-sfx/src/setup.rs:688`.
- **Validation:** Successful and `Error` results are sent. Disconnect is not distinguished from “not ready yet”. Cancel sets `progress.cancel` but still waits for a channel result that never arrives if the thread is gone.

## Reachability trace
SFX Windows UI: `on_extract` → `start_extract` → `thread::spawn` → `extract(&exe, ...)` → send / `PostMessageW`. UI: `WM_TIMER` / `WM_EXTRACT_DONE` → `finish_if_ready` → `try_recv`. Close: `WM_CLOSE` → `request_close` sees `busy` and does not end the dialog.

## Impact
Under BOTH, a self-extractor whose worker thread dies without sending leaves the setup dialog busy and unclosable (non-abort builds). The user cannot retry extract or dismiss the window through the normal close path.

## Mitigations checked
- `let _ = tx.send(result)` still sends on `extract` `Ok`/`Err`.
- `WM_EXTRACT_DONE` and the 100 ms timer both call `finish_if_ready`; neither handles `Disconnected`.
- `[profile.minisize] panic = "abort"` mitigates panic-induced disconnect in the shipped stub by aborting the process instead.
- `finish_worker` joins the thread on some teardown paths; the busy dialog close path only sets cancel and returns.

## Recommendation
Treat `TryRecvError::Disconnected` as failure: clear `busy`, kill the timer, and show an error. Optionally `catch_unwind` around `extract` and always send a `Result`. Keep `Empty` as “still running”.
