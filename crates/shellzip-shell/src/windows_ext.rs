//! Win32 COM shell extension: context menu and compound-extension icons.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use shellzip_integrate::{
    MenuAction, MenuRow, action_flag, action_verb, aumid_from_windowsapps_path, icon_for_path,
    menu_for_selection, paths_for_action, quote_args, quote_command_line, registered_aumid,
    registered_host_exe,
};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_NOTIMPL, E_POINTER,
    HINSTANCE, S_FALSE, S_OK,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, HBITMAP, HGDIOBJ, SelectObject,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CoCreateInstance, IClassFactory, IClassFactory_Impl, IDataObject, IPersist_Impl,
    IPersistFile, IPersistFile_Impl, STGM,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Registry::HKEY;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, CMINVOKECOMMANDINFO, DROPFILES, ExtractIconExW,
    GCS_HELPTEXTA, GCS_VERBA, IApplicationActivationManager, IContextMenu, IContextMenu_Impl,
    IExtractIconW, IExtractIconW_Impl, IShellExtInit, IShellExtInit_Impl,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DI_NORMAL, DestroyIcon, DestroyMenu, DrawIconEx, GetSystemMetrics, HICON,
    HMENU, InsertMenuItemW, MENUITEMINFOW, MFS_ENABLED, MFT_SEPARATOR, MFT_STRING, MIIM_BITMAP,
    MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, SM_CXSMICON,
};
use windows::core::{
    BOOL, GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR, Ref, Result as WinResult, implement,
};

/// Matches `shellzip-integrate` / `SHELL_CLSID`.
pub const CLSID_SHELLZIP: GUID = GUID::from_u128(0xA7C3_E5B1_4D2F_4A91_9E6C_8B1F_0D2E_3A45);

const CF_HDROP: u16 = 15;
/// `CMF_DEFAULTONLY` — Explorer is only asking for a default verb.
const CMF_DEFAULTONLY: u32 = 0x0000_0001;

static LOCKS: AtomicU32 = AtomicU32::new(0);
static MODULE: OnceLock<usize> = OnceLock::new();

/// Bump or drop the DLL lock count used by [`DllCanUnloadNow`].
pub(crate) fn lock_server(lock: bool) {
    if lock {
        LOCKS.fetch_add(1, Ordering::SeqCst);
    } else {
        LOCKS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `HINSTANCE` captured in [`DllMain`], or null before attach.
pub(crate) fn module_instance() -> HINSTANCE {
    let raw = MODULE.get().copied().unwrap_or(0);
    HINSTANCE(raw as *mut core::ffi::c_void)
}

/// `shellzip.exe` sitting next to this DLL (Store / sidecar layout).
pub(crate) fn sibling_shellzip_exe() -> Option<PathBuf> {
    let module = module_instance();
    if module.0.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 520];
    // SAFETY: `module` is the HINSTANCE captured at process attach, and `buf`
    // is a live writable UTF-16 buffer.
    let len = unsafe { GetModuleFileNameW(Some(module.into()), &mut buf) } as usize;
    if len == 0 {
        return None;
    }
    buf.truncate(len);
    let dll = PathBuf::from(OsString::from_wide(&buf));
    let dir = dll.parent()?;
    let candidate = dir.join("shellzip.exe");
    candidate.is_file().then_some(candidate)
}

#[implement(IClassFactory)]
struct ClassFactory;

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Ref<'_, IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut core::ffi::c_void,
    ) -> WinResult<()> {
        if !punkouter.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let ext: IUnknown = Ext::new().into();
        // SAFETY: COM supplies `riid` and `ppvobject` for `IClassFactory::CreateInstance`.
        let hr = unsafe { ext.query(riid, ppvobject) };
        if hr.is_ok() { Ok(()) } else { Err(hr.into()) }
    }

    fn LockServer(&self, flock: BOOL) -> WinResult<()> {
        lock_server(flock.as_bool());
        Ok(())
    }
}

#[implement(IShellExtInit, IContextMenu, IExtractIconW, IPersistFile)]
struct Ext {
    files: std::sync::Mutex<Vec<PathBuf>>,
}

impl Ext {
    fn new() -> Self {
        Self {
            files: std::sync::Mutex::new(Vec::new()),
        }
    }
}

impl IShellExtInit_Impl for Ext_Impl {
    fn Initialize(
        &self,
        _pidlfolder: *const ITEMIDLIST,
        pdtobj: Ref<'_, IDataObject>,
        _hkeyprogid: HKEY,
    ) -> WinResult<()> {
        let Some(data) = pdtobj.as_ref() else {
            return Ok(());
        };
        let files = read_drop_files(data).unwrap_or_default();
        if let Ok(mut guard) = self.files.lock() {
            *guard = files;
        }
        Ok(())
    }
}

impl IContextMenu_Impl for Ext_Impl {
    fn QueryContextMenu(
        &self,
        hmenu: HMENU,
        indexmenu: u32,
        idcmdfirst: u32,
        _idcmdlast: u32,
        uflags: u32,
    ) -> HRESULT {
        if uflags & CMF_DEFAULTONLY != 0 {
            return S_OK;
        }
        let files = self.files.lock().map(|g| g.clone()).unwrap_or_default();
        if files.is_empty() {
            return S_OK;
        }
        let model = menu_for_selection(&files);
        if model.rows.is_empty() {
            return S_OK;
        }
        // SAFETY: `CreatePopupMenu` has no preconditions beyond a live process.
        let submenu = match unsafe { CreatePopupMenu() } {
            Ok(menu) => menu,
            Err(_) => return E_FAIL,
        };
        let mut next_id = idcmdfirst;
        let mut position = 0u32;
        for row in &model.rows {
            let result = match row {
                MenuRow::Separator => insert_separator(submenu, position),
                MenuRow::Command { action: _, label } => {
                    let inserted = insert_string(submenu, position, next_id, label);
                    if inserted.is_ok() {
                        next_id = next_id.saturating_add(1);
                    }
                    inserted
                }
            };
            if result.is_err() {
                // SAFETY: `submenu` was created above and is not yet attached.
                let _ = unsafe { DestroyMenu(submenu) };
                return E_FAIL;
            }
            position = position.saturating_add(1);
        }
        if insert_submenu(hmenu, indexmenu, submenu, "ShellZip").is_err() {
            // SAFETY: `submenu` was created above and was not attached.
            let _ = unsafe { DestroyMenu(submenu) };
            return E_FAIL;
        }
        // MAKE_HRESULT(SEVERITY_SUCCESS, FACILITY_NULL, command count)
        let count = next_id.saturating_sub(idcmdfirst);
        HRESULT(i32::try_from(count).unwrap_or(1))
    }

    fn InvokeCommand(&self, pici: *const CMINVOKECOMMANDINFO) -> WinResult<()> {
        // SAFETY: Explorer passes a live `CMINVOKECOMMANDINFO` for the duration
        // of `InvokeCommand`. A null pointer is rejected.
        let info = unsafe { pici.as_ref() }.ok_or(E_POINTER)?;
        let verb = info.lpVerb.0 as usize;
        // When the high word is zero, lpVerb is a command-id offset.
        if verb > 0xffff {
            return Err(E_INVALIDARG.into());
        }
        let index = verb;
        let files = self.files.lock().map(|g| g.clone()).unwrap_or_default();
        let model = menu_for_selection(&files);
        let action = action_at(&model.rows, index).ok_or(E_INVALIDARG)?;
        let paths = paths_for_action(&model, action);
        if paths.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        launch_shellzip(action, paths)
    }

    fn GetCommandString(
        &self,
        idcmd: usize,
        utype: u32,
        _preserved: *const u32,
        pszname: windows::core::PSTR,
        cchmax: u32,
    ) -> WinResult<()> {
        let files = self.files.lock().map(|g| g.clone()).unwrap_or_default();
        let model = menu_for_selection(&files);
        let action = action_at(&model.rows, idcmd).ok_or(E_INVALIDARG)?;
        let text = if utype == GCS_VERBA {
            action_verb(action)
        } else if utype == GCS_HELPTEXTA {
            match model.rows.iter().filter_map(command_label).nth(idcmd) {
                Some(label) => label.as_str(),
                None => return Err(E_INVALIDARG.into()),
            }
        } else {
            return Err(E_NOTIMPL.into());
        };
        write_ansi(pszname.0, cchmax, text)
    }
}

impl IPersist_Impl for Ext_Impl {
    fn GetClassID(&self) -> WinResult<GUID> {
        Ok(CLSID_SHELLZIP)
    }
}

impl IPersistFile_Impl for Ext_Impl {
    fn IsDirty(&self) -> HRESULT {
        S_FALSE
    }

    fn Load(&self, pszfilename: &PCWSTR, _dwmode: STGM) -> WinResult<()> {
        // SAFETY: COM requires `pszfilename` to be a NUL-terminated UTF-16 path.
        let path = unsafe { pszfilename.to_string() }.map_err(|_| E_FAIL)?;
        if let Ok(mut guard) = self.files.lock() {
            *guard = vec![PathBuf::from(path)];
        }
        Ok(())
    }

    fn Save(&self, _pszfilename: &PCWSTR, _fremember: BOOL) -> WinResult<()> {
        Err(E_NOTIMPL.into())
    }

    fn SaveCompleted(&self, _pszfilename: &PCWSTR) -> WinResult<()> {
        Ok(())
    }

    fn GetCurFile(&self) -> WinResult<PWSTR> {
        Err(E_NOTIMPL.into())
    }
}

impl IExtractIconW_Impl for Ext_Impl {
    fn GetIconLocation(
        &self,
        _uflags: u32,
        psziconfile: PWSTR,
        cchmax: u32,
        piindex: *mut i32,
        pwflags: *mut u32,
    ) -> WinResult<()> {
        let path = self
            .files
            .lock()
            .ok()
            .and_then(|g| g.first().cloned())
            .ok_or(E_FAIL)?;
        let icon = icon_file_for(&path).ok_or(E_FAIL)?;
        // SAFETY: COM out-pointers are either null or writable for this call.
        unsafe {
            if !piindex.is_null() {
                *piindex = 0;
            }
            if !pwflags.is_null() {
                *pwflags = 0;
            }
        }
        write_wide(psziconfile.0, cchmax, &icon.to_string_lossy())
    }

    fn Extract(
        &self,
        _pszfile: &PCWSTR,
        _niconindex: u32,
        _phiconlarge: *mut windows::Win32::UI::WindowsAndMessaging::HICON,
        _phiconsmall: *mut windows::Win32::UI::WindowsAndMessaging::HICON,
        _niconsize: u32,
    ) -> WinResult<()> {
        Err(S_FALSE.into())
    }
}

fn icon_file_for(path: &Path) -> Option<PathBuf> {
    let stem = icon_for_path(path)?.0;
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    let ico = base
        .join("ShellZip")
        .join("icons")
        .join(format!("{stem}.ico"));
    ico.is_file().then_some(ico)
}

fn utf8_launch_args<'a>(flag: &'a str, files: &'a [PathBuf]) -> WinResult<Vec<&'a str>> {
    let mut args = Vec::new();
    if !flag.is_empty() {
        args.push(flag);
    }
    for file in files {
        let text = file.to_str().ok_or(E_FAIL)?;
        args.push(text);
    }
    Ok(args)
}

fn launch_shellzip(action: MenuAction, files: &[PathBuf]) -> WinResult<()> {
    let exe = shellzip_exe().ok_or(E_FAIL)?;
    let flag = action_flag(action);
    let arg_refs = utf8_launch_args(flag, files)?;
    // Packaged installs refuse CreateProcess on the WindowsApps path
    // (Access Denied). Activate by AUMID instead.
    if let Some(aumid) = launch_aumid_for(&exe) {
        let _ = quote_command_line(&exe.to_string_lossy(), &arg_refs);
        return activate_packaged_shellzip(&aumid, &arg_refs);
    }
    let _ = quote_command_line(&exe.to_string_lossy(), &arg_refs);
    let mut command = std::process::Command::new(&exe);
    if !flag.is_empty() {
        command.arg(flag);
    }
    for file in files {
        command.arg(file);
    }
    command
        .spawn()
        .map_err(|_| windows::core::Error::from(E_FAIL))?;
    Ok(())
}

pub(crate) fn launch_aumid_for(exe: &Path) -> Option<String> {
    aumid_from_windowsapps_path(exe).or_else(registered_aumid)
}

pub(crate) fn activate_packaged_shellzip(aumid: &str, args: &[&str]) -> WinResult<()> {
    let arguments = quote_args(args);
    let aumid_wide = wide_null(aumid);
    let args_wide = wide_null(&arguments);
    // SAFETY: COM activation uses NUL-terminated UTF-16 buffers that stay live
    // for the duration of the call.
    unsafe {
        let activator: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
        activator.ActivateApplication(
            PCWSTR(aumid_wide.as_ptr()),
            PCWSTR(args_wide.as_ptr()),
            AO_NONE,
        )?;
    }
    Ok(())
}

/// Host `shellzip.exe` for launch and brand-icon resolution.
pub(crate) fn shellzip_exe() -> Option<PathBuf> {
    // Prefer the path written by `--integrate`. The DLL is copied to
    // `%LOCALAPPDATA%\ShellZip`, so a sibling `shellzip.exe` is usually absent,
    // and Explorer's PATH rarely includes cargo or the install folder.
    if let Some(path) = registered_host_exe() {
        return Some(path);
    }
    sibling_shellzip_exe().or_else(|| which("shellzip.exe").or_else(|| which("shellzip")))
}

/// `IExplorerCommand::GetIcon` / shell verb form: `{path\to\shellzip.exe},0`.
pub(crate) fn brand_icon_spec() -> Option<String> {
    let exe = shellzip_exe()?;
    Some(format!("{},0", exe.display()))
}

/// Cached PARGB bitmap for the classic cascade parent (`MIIM_BITMAP`).
fn brand_menu_bitmap() -> Option<HBITMAP> {
    static CACHE: OnceLock<isize> = OnceLock::new();
    let raw = *CACHE.get_or_init(|| match create_brand_menu_bitmap() {
        Some(bitmap) => bitmap.0 as isize,
        None => 0,
    });
    if raw == 0 {
        None
    } else {
        Some(HBITMAP(raw as *mut core::ffi::c_void))
    }
}

fn create_brand_menu_bitmap() -> Option<HBITMAP> {
    let exe = shellzip_exe()?;
    let wide: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `GetSystemMetrics` has no pointer arguments.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let mut icon = HICON::default();
    // SAFETY: `wide` is a NUL-terminated path and `icon` is a live out slot.
    let count = unsafe { ExtractIconExW(PCWSTR(wide.as_ptr()), 0, None, Some(&mut icon), 1) };
    if count == 0 || icon.0.is_null() {
        return None;
    }
    let bitmap = icon_to_pargb_bitmap(icon, size);
    // SAFETY: `icon` was returned by `ExtractIconExW` and is no longer used.
    let _ = unsafe { DestroyIcon(icon) };
    bitmap
}

fn icon_to_pargb_bitmap(icon: HICON, size: i32) -> Option<HBITMAP> {
    // SAFETY: GDI handles stay live until the matching delete/select calls, and
    // `bits` is the DIB pixel buffer returned by `CreateDIBSection`.
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.0.is_null() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(
            Some(hdc),
            &info as *const BITMAPINFO,
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        ) {
            Ok(bitmap) if !bitmap.0.is_null() && !bits.is_null() => bitmap,
            _ => {
                let _ = DeleteDC(hdc);
                return None;
            }
        };
        let previous = SelectObject(hdc, HGDIOBJ(bitmap.0));
        let pixel_bytes = (size as usize)
            .saturating_mul(size as usize)
            .saturating_mul(4);
        std::ptr::write_bytes(bits as *mut u8, 0, pixel_bytes);
        let drawn = DrawIconEx(hdc, 0, 0, icon, size, size, 0, None, DI_NORMAL);
        SelectObject(hdc, previous);
        let _ = DeleteDC(hdc);
        if drawn.is_err() {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            return None;
        }
        // DrawIconEx often leaves alpha at 0; mark opaque pixels for menus.
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        for pixel in pixels {
            let rgb = *pixel & 0x00FF_FFFF;
            if rgb != 0 && (*pixel >> 24) == 0 {
                *pixel |= 0xFF00_0000;
            }
        }
        Some(bitmap)
    }
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn action_at(rows: &[MenuRow], index: usize) -> Option<MenuAction> {
    rows.iter()
        .filter_map(|row| match row {
            MenuRow::Command { action, .. } => Some(*action),
            MenuRow::Separator => None,
        })
        .nth(index)
}

fn command_label(row: &MenuRow) -> Option<&String> {
    match row {
        MenuRow::Command { label, .. } => Some(label),
        MenuRow::Separator => None,
    }
}

fn insert_string(hmenu: HMENU, position: u32, id: u32, text: &str) -> WinResult<()> {
    let wide = wide_null(text);
    let info = MENUITEMINFOW {
        cbSize: u32::try_from(std::mem::size_of::<MENUITEMINFOW>()).unwrap_or(0),
        fMask: MIIM_ID | MIIM_STRING | MIIM_FTYPE | MIIM_STATE,
        fType: MFT_STRING,
        fState: MFS_ENABLED,
        wID: id,
        dwTypeData: PWSTR(wide.as_ptr() as *mut u16),
        cch: u32::try_from(text.encode_utf16().count()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: `hmenu` is a live menu and `info`/`wide` stay valid for the call.
    let result = unsafe { InsertMenuItemW(hmenu, position, true, &info) };
    drop(wide);
    result?;
    Ok(())
}

fn insert_separator(hmenu: HMENU, position: u32) -> WinResult<()> {
    let info = MENUITEMINFOW {
        cbSize: u32::try_from(std::mem::size_of::<MENUITEMINFOW>()).unwrap_or(0),
        fMask: MIIM_FTYPE,
        fType: MFT_SEPARATOR,
        ..Default::default()
    };
    // SAFETY: `hmenu` is a live menu and `info` stays valid for the call.
    unsafe { InsertMenuItemW(hmenu, position, true, &info) }?;
    Ok(())
}

fn insert_submenu(hmenu: HMENU, position: u32, submenu: HMENU, text: &str) -> WinResult<()> {
    let wide = wide_null(text);
    let bitmap = brand_menu_bitmap();
    let mut mask = MIIM_STRING | MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU;
    if bitmap.is_some() {
        mask |= MIIM_BITMAP;
    }
    let info = MENUITEMINFOW {
        cbSize: u32::try_from(std::mem::size_of::<MENUITEMINFOW>()).unwrap_or(0),
        fMask: mask,
        fType: MFT_STRING,
        fState: MFS_ENABLED,
        hSubMenu: submenu,
        dwTypeData: PWSTR(wide.as_ptr() as *mut u16),
        cch: u32::try_from(text.encode_utf16().count()).unwrap_or(0),
        hbmpItem: bitmap.unwrap_or_default(),
        ..Default::default()
    };
    // SAFETY: `hmenu` is a live menu and `info`/`wide` stay valid for the call.
    let result = unsafe { InsertMenuItemW(hmenu, position, true, &info) };
    drop(wide);
    result?;
    Ok(())
}

fn write_wide(dest: *mut u16, cch: u32, text: &str) -> WinResult<()> {
    if dest.is_null() || cch == 0 {
        return Err(E_POINTER.into());
    }
    let wide = wide_null(text);
    let copy = wide.len().min(cch as usize);
    // SAFETY: `dest` is non-null and COM guarantees it is writable for `cch` UTF-16 units.
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dest, copy);
        if copy > 0 {
            *dest.add(copy - 1) = 0;
        }
    }
    Ok(())
}

fn write_ansi(dest: *mut u8, cch: u32, text: &str) -> WinResult<()> {
    if dest.is_null() || cch == 0 {
        return Err(E_POINTER.into());
    }
    let bytes = text.as_bytes();
    let copy = bytes.len().min(cch as usize - 1);
    // SAFETY: `dest` is non-null and COM guarantees it is writable for `cch` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, copy);
        *dest.add(copy) = 0;
    }
    Ok(())
}

fn wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_drop_files(data: &IDataObject) -> WinResult<Vec<PathBuf>> {
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};

    let fmt = FORMATETC {
        cfFormat: CF_HDROP,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    // SAFETY: `data` is the COM data object supplied to `Initialize`.
    let medium = unsafe { data.GetData(&fmt)? };
    // SAFETY: `tymed` selects the active `STGMEDIUM` union arm. Reading
    // `hGlobal` is valid only for `TYMED_HGLOBAL`.
    if medium.tymed != TYMED_HGLOBAL.0 as u32 {
        return Err(E_FAIL.into());
    }
    // SAFETY: `tymed` was checked to be `TYMED_HGLOBAL`, so `hGlobal` is the active arm.
    let hglobal = unsafe { medium.u.hGlobal };
    if hglobal.0.is_null() {
        return Err(E_FAIL.into());
    }
    // SAFETY: `hglobal` is a live HGLOBAL from the checked medium.
    let size = unsafe { GlobalSize(hglobal) };
    if size < std::mem::size_of::<DROPFILES>() {
        return Err(E_FAIL.into());
    }
    // SAFETY: `hglobal` is locked only for the duration of the parse.
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return Err(E_FAIL.into());
    }
    let parsed = parse_hdrop(ptr, size);
    // SAFETY: this matches the `GlobalLock` above.
    unsafe {
        let _ = GlobalUnlock(hglobal);
    }
    parsed
}

/// Parse a locked `CF_HDROP` block whose allocation is `size` bytes.
fn parse_hdrop(ptr: *mut core::ffi::c_void, size: usize) -> WinResult<Vec<PathBuf>> {
    const MAX_DROP_PATH: usize = 32_767;
    if !(ptr as usize).is_multiple_of(std::mem::align_of::<DROPFILES>()) {
        return Err(E_FAIL.into());
    }
    // SAFETY: `ptr` is a live `GlobalLock` mapping of at least `size_of::<DROPFILES>()`
    // bytes, checked by the caller, and is aligned for `DROPFILES`.
    let header = unsafe { &*(ptr as *const DROPFILES) };
    let offset = header.pFiles as usize;
    if offset < std::mem::size_of::<DROPFILES>() || offset >= size {
        return Err(E_FAIL.into());
    }
    // SAFETY: `offset` is inside the locked allocation of `size` bytes.
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, size) };
    let payload = &bytes[offset..];
    if header.fWide.as_bool() {
        parse_hdrop_wide(ptr as usize + offset, payload, MAX_DROP_PATH)
    } else {
        parse_hdrop_ansi(payload, MAX_DROP_PATH)
    }
}

fn parse_hdrop_wide(addr: usize, payload: &[u8], max_path: usize) -> WinResult<Vec<PathBuf>> {
    if !payload.len().is_multiple_of(2) || !addr.is_multiple_of(2) {
        return Err(E_FAIL.into());
    }
    // SAFETY: `payload` is even-sized and `addr` is 2-aligned, so the UTF-16
    // view covers exactly the locked bytes after `pFiles`.
    let units =
        unsafe { std::slice::from_raw_parts(payload.as_ptr() as *const u16, payload.len() / 2) };
    let mut paths = Vec::new();
    let mut index = 0usize;
    loop {
        if index >= units.len() {
            return Err(E_FAIL.into());
        }
        let start = index;
        while index < units.len() && units[index] != 0 {
            index += 1;
            if index - start > max_path {
                return Err(E_FAIL.into());
            }
        }
        if index >= units.len() {
            return Err(E_FAIL.into());
        }
        if index == start {
            return Ok(paths);
        }
        paths.push(PathBuf::from(OsString::from_wide(&units[start..index])));
        index += 1;
    }
}

fn parse_hdrop_ansi(payload: &[u8], max_path: usize) -> WinResult<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let mut index = 0usize;
    loop {
        if index >= payload.len() {
            return Err(E_FAIL.into());
        }
        let start = index;
        while index < payload.len() && payload[index] != 0 {
            index += 1;
            if index - start > max_path {
                return Err(E_FAIL.into());
            }
        }
        if index >= payload.len() {
            return Err(E_FAIL.into());
        }
        if index == start {
            return Ok(paths);
        }
        let text = String::from_utf8_lossy(&payload[start..index]);
        paths.push(PathBuf::from(text.as_ref()));
        index += 1;
    }
}

/// DLL entry point.
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(
    module: HINSTANCE,
    reason: u32,
    _reserved: *mut core::ffi::c_void,
) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        let _ = MODULE.set(module.0 as usize);
    }
    BOOL(1)
}

/// COM class object lookup.
///
/// Not `pub`: a `pub` `#[no_mangle]` would also emit `/EXPORT:` without
/// `PRIVATE`, which fights `exports.def` and triggers LNK4104.
#[unsafe(no_mangle)]
#[allow(clippy::not_unsafe_ptr_arg_deref)] // COM export; the shell owns the pointers
extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> HRESULT {
    if rclsid.is_null() {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    // SAFETY: COM requires `rclsid` to point at a live CLSID for this call.
    let clsid = unsafe { *rclsid };
    let factory: IClassFactory = if clsid == CLSID_SHELLZIP {
        ClassFactory.into()
    } else if clsid == crate::explorer_command::CLSID_EXPLORER_COMMAND {
        crate::explorer_command::ExplorerCommandFactory.into()
    } else {
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    // SAFETY: COM requires `riid` and `ppv` to be valid out-pointers.
    unsafe { factory.query(riid, ppv) }
}

/// True when no outstanding locks remain.
#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LOCKS.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
