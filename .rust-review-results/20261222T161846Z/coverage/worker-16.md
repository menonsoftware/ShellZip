# Coverage gate — worker-16 (cluster ffi-cross-language-1)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| CSTRDANGLE | cstring-dangling | cleared (no CString/CStr in repo; every Win32/COM `as_ptr` is on a named UTF-16 `Vec`/`[u16]` that lives across the synchronous call) |
| ABIMISMATCH | abi-mismatch | cleared (DllMain/COM/`DLGPROC`/`BFFCALLBACK` use `extern "system"`; custom `EnableWindow` matches user32 `BOOL`; `DrawItem` matches `DRAWITEMSTRUCT`; crate bindings match windows 0.61 / windows-sys 0.59) |
| REPRCPAD | repr-c-padding | cleared (sole `#[repr(C)]` is `DrawItem`, read field-wise from a Win32 `WM_DRAWITEM` buffer; DLGTEMPLATE and SFX trailer are built field-by-field, not dumped from padded structs) |
| OPAQUEPTR | opaque-pointer | cleared (`*mut c_void` COM out-params, HGLOBAL/HBITMAP/HICON, GWLP_USERDATA, DROPFILES, and DIB bits recover the expected types; generated QueryInterface null-checks `iid`/`interface`; handle round-trips preserve type) |
