---
id: STATICMUT-001
bug_class: static-mut-race
title: Unsynchronized static mut MODULE accessed from DllMain and COM threads
location: crates/shellzip-shell/src/windows_ext.rs:66
function: module_instance
confidence: Medium
worker: worker-6
fp_verdict: LIKELY_TP
fp_rationale: "static mut MODULE is written in DllMain and read unsynchronized in module_instance; Windows loader lock is not a Rust happens-before."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Write-once HINSTANCE with platform ordering; practical impact is sibling-exe lookup, plus latent Rust UB."
---

## Description
`shellzip_shell.dll` stores its `HINSTANCE` in `static mut MODULE`. `DllMain` writes that location on `DLL_PROCESS_ATTACH`, and `module_instance` later copies it with a plain `unsafe { MODULE }` read. Neither access uses an atomic, `OnceLock`, mutex, or any other Rust synchronization. The DLL is an in-process COM server loaded by Explorer (and by the Store surrogate). COM methods that resolve the sibling `shellzip.exe` path call `module_instance` on apartment threads that are not the loader thread that ran `DllMain`. Icon handlers registered against the same CLSID are invoked while Explorer extracts icons, including from worker threads.

A data race on `static mut` is undefined behavior in the Rust memory model. The write-once `DllMain` pattern is a common Win32 habit, but the Rust compiler is not told about the Windows loader lock, so it may treat `MODULE` as exclusively accessed. There is no `// SAFETY:` comment on either access. The crate already uses `AtomicU32` for `LOCKS` and `OnceLock` for the menu bitmap cache, so the unsynchronized `static mut` is an outlier.

Windows `LoadLibrary` normally completes `DllMain` before later COM entry points run, which is a platform happens-before for the first publication. That OS ordering is not expressed in Rust, does not make `static mut` `Sync`, and does not cover later concurrent reads if any future write is added. Concurrent COM/`IExtractIconW` activity is enough for this pass: unsynchronized reads of `static mut` across threads.

## Code
```rust
static LOCKS: AtomicU32 = AtomicU32::new(0);
static mut MODULE: HINSTANCE = HINSTANCE(std::ptr::null_mut());

/// `HINSTANCE` captured in [`DllMain`], or null before attach.
pub(crate) fn module_instance() -> HINSTANCE {
    unsafe { MODULE }
}

pub(crate) fn sibling_shellzip_exe() -> Option<PathBuf> {
    let module = module_instance();
    if module.0.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 520];
    let len = unsafe { GetModuleFileNameW(Some(module.into()), &mut buf) } as usize;
    // ...
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(
    module: HINSTANCE,
    reason: u32,
    _reserved: *mut core::ffi::c_void,
) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        unsafe {
            MODULE = module;
        }
    }
    BOOL(1)
}
```

Call sites that read `MODULE` after attach include `windows_ext::shellzip_exe` / `brand_icon_spec` / `create_brand_menu_bitmap` and `explorer_command::launch_package_shellzip` (`let _ = module_instance();` then `sibling_shellzip_exe()`). `IExplorerCommand::GetIcon` calls `brand_icon_spec()`.

## Data flow
- **Source:** Explorer / COM surrogate loads `shellzip_shell.dll` and invokes `DllMain`, then COM methods (`IContextMenu`, `IExtractIconW`, `IExplorerCommand`) with shell item paths (`crates/shellzip-shell/src/windows_ext.rs:618`, `crates/shellzip-integrate/src/install/windows.rs:92-97`, `xtask/src/main.rs:1385`).
- **Sink:** Unsynchronized copy of `static mut MODULE` in `module_instance` (`crates/shellzip-shell/src/windows_ext.rs:66`) and unsynchronized store in `DllMain` (`crates/shellzip-shell/src/windows_ext.rs:625`).
- **Validation:** `DllMain` writes only when `reason == DLL_PROCESS_ATTACH`. `MODULE` is not written again. There is no atomic publication, `OnceLock`, or mutex. `ThreadingModel=Apartment` / `STA` serializes a given COM object onto one STA, but `DllMain` still runs on the loader thread, icon extraction can use other apartments, and `static mut` remains unsynchronized in Rust.

## Reachability trace
`Explorer LoadLibrary(shellzip_shell.dll)` -> `DllMain` (write `MODULE`) -> `DllGetClassObject` -> `IExplorerCommand::GetIcon` / `IContextMenu::QueryContextMenu` / `InvokeCommand` -> `brand_icon_spec` / `shellzip_exe` / `sibling_shellzip_exe` -> `module_instance` (read `MODULE`).

Package path: `IExplorerCommand::Invoke` -> `launch_package_shellzip` -> `module_instance` / `sibling_shellzip_exe`.

## Impact
Under BOTH, a local or remote user can cause Explorer to load the shell extension by selecting an archive (including a downloaded file). A torn or stale `HINSTANCE` can make `GetModuleFileNameW` fail or operate on the wrong module handle, so the menu/icon path cannot find `shellzip.exe`. In the Rust abstract machine, concurrent unsynchronized access to `static mut` is UB and can be miscompiled. Practical impact is mainly loss of the sibling-exe fallback and latent unsoundness in an in-proc Explorer DLL, not a direct archive-parser memory corruption.

## Mitigations checked
- Write occurs only on `DLL_PROCESS_ATTACH`; later `DllMain` reasons do not touch `MODULE`. That limits the write side but does not synchronize the later reads in Rust.
- Windows loader lock / `LoadLibrary` completion is a platform happens-before for first use, but it is not a Rust synchronization edge and is undocumented in the code.
- COM `ThreadingModel` is `Apartment` (`install/windows.rs:343`) and Store `STA` (`xtask/src/main.rs:1385`). STA does not make `static mut` `Sync`, and `DllMain` is outside the apartment.
- `LOCKS` is already `AtomicU32`; `brand_menu_bitmap` already uses `OnceLock`. Those primitives were not applied to `MODULE`.
- No `// SAFETY:` comment on `unsafe { MODULE }` or `MODULE = module`.
- `shellzip-sfx` uses `GetModuleHandleW` instead of `static mut`; the shell DLL does not.
- `&'static mut SetupState` in `shellzip-sfx/src/setup.rs` is a window-userdata lifetime, not a `static mut` item.

## Recommendation
Drop `static mut`. Store the instance in `OnceLock<HINSTANCE>` (or `AtomicPtr`) set from `DllMain`, and load it with acquire ordering. Prefer resolving the DLL path with `GetModuleHandleExW` (`GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT`) at the call site so no process-global mutable handle is required.
