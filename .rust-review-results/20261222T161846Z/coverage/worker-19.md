# Coverage gate — worker-19 (cluster resource-handling)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| RAWFD | raw-fd-lifecycle | cleared (no FromRawFd/IntoRawFd/AsRawFd/FromRawHandle/OwnedFd/AsFd usage; File I/O is std::fs RAII; FFI sites are GDI/COM, not OS FDs) |
| DROPSKIP | destructor-skip | cleared (no mem::forget/ManuallyDrop/Box::leak; process::exit only after CLI/SFX/xtask work returns and GUI eframe startup failure; Password/temp/WorkerGuard Drop already ran) |
