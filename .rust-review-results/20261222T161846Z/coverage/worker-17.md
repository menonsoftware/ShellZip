# Coverage gate — worker-17 (cluster ffi-cross-language-2)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| FOREIGNDROP | foreign-drop | cleared (no `Box::from_raw` / `Vec::from_raw_parts` / `libc::free`; COM `GetDisplayName` PWSTR and `SHBrowseForFolderW` PIDL freed with `CoTaskMemFree`; `SHStrDupW` titles returned to Explorer; GDI `HICON`/`HBITMAP`/`HDC`/brushes released with `DestroyIcon`/`DeleteObject`/`DeleteDC`; `image::into_raw` stays in Rust `Vec` ownership) |
| CLOSUREFFI | closure-ffi | filed: CLOSUREFFI-001 |
| DYNFFI | dyn-trait-ffi | cleared (every `extern "system"` export/callback/`EnableWindow` import uses thin C ABI types: `HINSTANCE`, integers, `HWND`/`WPARAM`/`LPARAM`, `*const GUID`, `*mut c_void`; no `*const dyn Trait`, `&[T]`, or `&str` across those boundaries; `&dyn Trait` stays inside Rust) |
