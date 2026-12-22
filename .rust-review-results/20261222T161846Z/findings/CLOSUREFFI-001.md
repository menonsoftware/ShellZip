---
id: CLOSUREFFI-001
bug_class: closure-ffi
title: setup_proc unwinds across the Win32 dialog ABI when thread::spawn panics
location: crates/shellzip-sfx/src/setup.rs:487
function: setup_proc
confidence: Medium
worker: worker-17
fp_verdict: LIKELY_TP
fp_rationale: "setup_proc is nounwind extern system and calls thread::spawn with no catch_unwind; spawn panics on thread creation failure and crosses the DLGPROC ABI."
severity: MEDIUM
attack_vector: Local
exploitability: Difficult
severity_rationale: "Local SFX dialog DoS: rustc 1.81+ and minisize abort rather than classic unwind-UB, but the extractor still dies under thread pressure."
---

## Description
`setup_proc` is an `unsafe extern "system"` dialog procedure invoked by `DialogBoxIndirectParamW`. It is not `extern "C-unwind"` / `"system-unwind"`, and the body never wraps work in `std::panic::catch_unwind`. On `WM_COMMAND` for Extract it calls `on_extract` → `start_extract`, which uses `std::thread::spawn`. `spawn` panics if the OS cannot create the thread. That panic leaves the dialog procedure toward User32.

The same callback also runs `extract`-adjacent UI work (`read_dest`, `prepare_folder`, nested password dialogs, banner painting) with no panic fence. Workspace `rust-version` is 1.88, so rustc currently turns a panic in a nounwind `extern` function into a process abort rather than classic unwind-UB; the callback is still an unguarded FFI re-entry point. Shipped SFX builds use `[profile.minisize]` with `panic = "abort"`, which also aborts, but debug / non-minisize builds keep `panic = "unwind"`.

## Code
```rust
pub(super) unsafe extern "system" fn setup_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match msg {
        // ...
        WM_COMMAND => {
            let id = u16::try_from(wparam & 0xffff).unwrap_or(0);
            unsafe { on_command(hwnd, id) }
            1
        }
        // ...
    }
}

unsafe fn start_extract(hwnd: HWND) -> Result<(), Error> {
    // ...
    state.worker = Some(std::thread::spawn(move || {
        let mut opts = ExtractOpts::new(&dest);
        opts.password = password;
        opts.overwrite = Overwrite::Always;
        let result = extract(&exe, &opts, None, progress.as_ref());
        // ...
    }));
    // ...
}
```

`on_command(1)` calls `on_extract`, which calls `start_extract` on the dialog thread.

## Data flow
- **Source:** User presses Extract in the SFX setup dialog (`WM_COMMAND` id 1). The stub payload is attacker-controlled archive bytes, but this panic is the thread spawn on the dialog thread, not a parse of those bytes (`extract` itself runs on the worker).
- **Sink:** `setup_proc` at `crates/shellzip-sfx/src/setup.rs:487`, reached from `start_extract` at `crates/shellzip-sfx/src/setup.rs:649`.
- **Validation:** None. No `catch_unwind`, no `thread::Builder::spawn` returning `Result`, no `"system-unwind"` ABI.

## Reachability trace
`shellzip-sfx` `main` → `setup::run` → `show` → `DialogBoxIndirectParamW(..., Some(setup_proc), ...)` → `setup_proc` (`WM_COMMAND`) → `on_command` → `on_extract` → `start_extract` → `std::thread::spawn`

## Impact
A panic on the dialog thread crosses the Win32 `DLGPROC` boundary. On unwind builds this is undefined behaviour at the FFI edge (or a rustc abort on 1.81+). On shipped minisize SFX it aborts the extractor. Either outcome is a denial of service of the self-extractor after the user confirms Extract, including when the process is already under thread/memory pressure from a large payload.

## Mitigations checked
- No `catch_unwind` anywhere in the workspace (`Grep` for `catch_unwind` / `C-unwind` returned no matches).
- `[profile.minisize] panic = "abort"` applies to release SFX stubs (`make release-sfx`, `release.yml`). That prevents unwinding but still kills the process.
- Workspace `rust-version = "1.88"`: rustc aborts on panic in `extern "C"` / `"system"` instead of unwinding. That removes classic UB on current toolchains and still aborts the stub.
- `extract` panics on the worker thread do not unwind through `setup_proc`; `JoinHandle::join` is ignored with `let _ = ...`. The spawn panic is on the dialog thread.
- `password_dialog_proc` and `browse_initialized` are also nounwind `extern "system"` callbacks without `catch_unwind`; their bodies have no `spawn`/`unwrap` and were not filed separately.

## Recommendation
Make `setup_proc` panic-safe at the FFI boundary:

```rust
unsafe extern "system" fn setup_proc(...) -> isize {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| setup_proc_inner(...)))
        .unwrap_or(0)
}
```

Replace `std::thread::spawn` with `std::thread::Builder::spawn` and return the I/O error to the dialog instead of panicking. Apply the same `catch_unwind` fence to `password_dialog_proc` and `browse_initialized`.
