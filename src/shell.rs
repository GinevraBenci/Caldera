use std::ffi::OsString;
use std::mem::size_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Com::*, DataExchange::*, Memory::*, Ole::*, Registry::*},
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow, Shell::*, WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR, Result as WinResult, w},
};

pub struct Apartment;
impl Apartment {
    pub fn init() -> WinResult<Self> {
        unsafe {
            OleInitialize(None)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

pub fn known_folders() -> Vec<(&'static str, PathBuf)> {
    [
        ("Desktop", FOLDERID_Desktop),
        ("Downloads", FOLDERID_Downloads),
        ("Documents", FOLDERID_Documents),
        ("Pictures", FOLDERID_Pictures),
        ("Music", FOLDERID_Music),
        ("Videos", FOLDERID_Videos),
    ]
    .into_iter()
    .filter_map(|(name, id)| unsafe {
        let p = SHGetKnownFolderPath(&id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let path = PathBuf::from(OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.0.cast()));
        Some((name, path))
    })
    .collect()
}

pub fn drives() -> Vec<PathBuf> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char)))
        .collect()
}

fn wide(path: &Path) -> HSTRING {
    HSTRING::from(path.as_os_str())
}

pub fn open(path: &Path) -> Result<(), String> {
    let app = unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            &wide(path),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = app.0 as isize;
    if code <= 32 {
        Err(format!(
            "Windows could not open {} (shell code {code})",
            path.display()
        ))
    } else {
        Ok(())
    }
}

pub fn properties(path: &Path) -> Result<(), String> {
    if unsafe { SHObjectProperties(None, SHOP_FILEPATH, &wide(path), PCWSTR::null()) }.as_bool() {
        Ok(())
    } else {
        Err("Windows could not display properties".into())
    }
}

pub enum Job {
    Folder(PathBuf),
    Rename(PathBuf, PathBuf),
    Transfer(Vec<PathBuf>, PathBuf, bool),
    Recycle(Vec<PathBuf>),
}

impl Job {
    pub fn run(self) -> Result<String, String> {
        let _com = Apartment::init().map_err(|e| e.to_string())?;
        match self {
            Self::Folder(p) => std::fs::create_dir(&p)
                .map(|_| "Folder created".into())
                .map_err(|e| e.to_string()),
            Self::Rename(src, dst) => {
                let a = extended(&src);
                let b = extended(&dst);
                unsafe { MoveFileW(&a, &b) }
                    .map(|_| "Renamed".into())
                    .map_err(|e| e.to_string())
            }
            Self::Transfer(paths, dest, moving) => {
                if paths.iter().any(|p| dest.starts_with(p)) {
                    return Err("A folder cannot be placed inside itself.".into());
                }
                if moving && paths.iter().all(|p| p.parent() == Some(&dest)) {
                    return Err("Already in this folder".into());
                }
                operate(paths, Some(&dest), moving).map_err(|e| e.to_string())?;
                Ok(if moving {
                    "Move complete"
                } else {
                    "Copy complete"
                }
                .into())
            }
            Self::Recycle(paths) => {
                operate(paths, None, false).map_err(|e| e.to_string())?;
                Ok("Delete operation finished".into())
            }
        }
    }
}

fn extended(path: &Path) -> HSTRING {
    if path.as_os_str().len() < 240 {
        return wide(path);
    }
    match std::path::absolute(path) {
        Ok(abs) => {
            let v = abs.as_os_str().encode_wide().collect::<Vec<_>>();
            if v.starts_with(&[92, 92, 63, 92]) {
                return wide(&abs);
            }
            let mut p = if v.starts_with(&[92, 92]) {
                OsString::from("\\\\?\\UNC\\")
            } else {
                OsString::from("\\\\?\\")
            };
            p.push(OsString::from_wide(if v.starts_with(&[92, 92]) {
                &v[2..]
            } else {
                &v
            }));
            HSTRING::from(p.as_os_str())
        }
        Err(_) => wide(path),
    }
}

fn item(path: &Path) -> WinResult<IShellItem> {
    unsafe {
        SHCreateItemFromParsingName(&wide(path), None)
            .or_else(|_| SHCreateItemFromParsingName(&extended(path), None))
    }
}

fn operate(paths: Vec<PathBuf>, dest: Option<&Path>, moving: bool) -> WinResult<()> {
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        let mut flags = FOF_ALLOWUNDO | FOFX_ADDUNDORECORD | FOF_NOCONFIRMMKDIR;
        if dest.is_none() {
            flags |= FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING;
        }
        if !moving && dest.is_some() && paths.iter().any(|p| p.parent() == dest) {
            flags |= FOF_RENAMEONCOLLISION;
        }
        op.SetOperationFlags(flags)?;
        let folder = dest.map(item).transpose()?;
        for p in &paths {
            let src = item(p)?;
            match folder.as_ref() {
                Some(out) if moving => op.MoveItem(&src, out, PCWSTR::null(), None)?,
                Some(out) => op.CopyItem(&src, out, PCWSTR::null(), None)?,
                None => op.DeleteItem(&src, None)?,
            }
        }
        op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() {
            return Err(windows::core::Error::from_hresult(E_ABORT));
        }
    }
    Ok(())
}

struct Clipboard;
impl Clipboard {
    fn open() -> WinResult<Self> {
        unsafe {
            OpenClipboard(Some(GetActiveWindow()))?;
        }
        Ok(Self)
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn set_data(fmt: u32, data: &[u8]) -> WinResult<()> {
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len())?;
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return Err(windows::core::Error::from_hresult(E_OUTOFMEMORY));
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast(), data.len());
        let _ = GlobalUnlock(mem);
        if let Err(e) = SetClipboardData(fmt, Some(HANDLE(mem.0))) {
            let _ = GlobalFree(Some(mem));
            return Err(e);
        }
        Ok(())
    }
}

pub fn copy(paths: &[PathBuf], cut: bool) -> WinResult<u32> {
    let mut bytes = vec![0u8; size_of::<DROPFILES>()];
    bytes[..4].copy_from_slice(&(size_of::<DROPFILES>() as u32).to_le_bytes());
    bytes[16] = 1;
    for p in paths {
        for c in p.as_os_str().encode_wide().chain([0]) {
            bytes.extend(c.to_le_bytes());
        }
    }
    bytes.extend([0, 0]);
    unsafe {
        let fmt = RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT);
        let guard = Clipboard::open()?;
        EmptyClipboard()?;
        set_data(CF_HDROP.0.into(), &bytes)?;
        set_data(
            fmt,
            &(if cut {
                DROPEFFECT_MOVE
            } else {
                DROPEFFECT_COPY
            })
            .0
            .to_le_bytes(),
        )?;
        drop(guard);
        Ok(GetClipboardSequenceNumber())
    }
}

pub fn current_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub fn paste_key() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_V};
    unsafe { GetKeyState(VK_V.0 as i32) < 0 }
}

pub fn clear_cut(id: u32) {
    if let Ok(_guard) = Clipboard::open()
        && current_sequence() == id
    {
        unsafe {
            let _ = EmptyClipboard();
        }
    }
}

pub fn paste() -> WinResult<(Vec<PathBuf>, bool, u32)> {
    unsafe {
        let _guard = Clipboard::open()?;
        let drop = HDROP(GetClipboardData(CF_HDROP.0.into())?.0);
        let mut paths = Vec::new();
        for i in 0..DragQueryFileW(drop, u32::MAX, None) {
            let n = DragQueryFileW(drop, i, None) as usize;
            if n == 0 || n > 32767 {
                return Err(windows::core::Error::from_hresult(E_INVALIDARG));
            }
            let mut path = vec![0u16; n + 1];
            if DragQueryFileW(drop, i, Some(&mut path)) as usize != n {
                return Err(windows::core::Error::from_hresult(E_FAIL));
            }
            let p = PathBuf::from(OsString::from_wide(&path[..n]));
            if !p.is_absolute() {
                return Err(windows::core::Error::from_hresult(E_INVALIDARG));
            }
            paths.push(p);
        }
        let mut cut = false;
        if let Ok(h) = GetClipboardData(RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT)) {
            let mem = HGLOBAL(h.0);
            if GlobalSize(mem) >= 4 {
                let ptr = GlobalLock(mem);
                if !ptr.is_null() {
                    cut = ptr.cast::<u32>().read_unaligned() & DROPEFFECT_MOVE.0 != 0;
                    let _ = GlobalUnlock(mem);
                }
            }
        }
        Ok((paths, cut, current_sequence()))
    }
}

struct IdList(Vec<*const Common::ITEMIDLIST>);
impl Drop for IdList {
    fn drop(&mut self) {
        for p in &self.0 {
            unsafe {
                CoTaskMemFree(Some((*p).cast()));
            }
        }
    }
}

pub fn drag_out(paths: &[PathBuf]) -> WinResult<()> {
    unsafe {
        let mut list = IdList(Vec::new());
        for path in paths {
            list.0.push(SHGetIDListFromObject(&item(path)?)?);
        }
        let array = SHCreateShellItemArrayFromIDLists(&list.0)?;
        let data: IDataObject = array.BindToHandler(None, &BHID_DataObject)?;
        SHDoDragDrop(
            Some(GetActiveWindow()),
            &data,
            None,
            DROPEFFECT_COPY | DROPEFFECT_MOVE,
        )?;
    }
    Ok(())
}

fn write_value(key: &str, name: PCWSTR, value: &str) -> WinResult<()> {
    let mut h = HKEY::default();
    let bytes = value
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut h,
            None,
        )
        .ok()?;
        let result = RegSetValueExW(h, name, None, REG_SZ, Some(&bytes));
        let _ = RegCloseKey(h);
        result.ok()
    }
}

pub fn context_menu(enable: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    for (class, arg) in [
        ("Directory", "%1"),
        ("Drive", "%1"),
        ("Directory\\Background", "%V"),
    ] {
        let key = format!("Software\\Classes\\{class}\\shell\\Caldera.Open");
        if enable {
            write_value(&key, PCWSTR::null(), "Open in Caldera").map_err(|e| e.to_string())?;
            write_value(&key, w!("Icon"), &format!("\"{}\",0", exe.display()))
                .map_err(|e| e.to_string())?;
            write_value(
                &format!("{key}\\command"),
                PCWSTR::null(),
                &format!("\"{}\" \"{arg}\\.\"", exe.display()),
            )
            .map_err(|e| e.to_string())?;
        } else {
            let result = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)) };
            if result != ERROR_FILE_NOT_FOUND && result != ERROR_PATH_NOT_FOUND {
                result.ok().map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn rename_never_overwrites() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("caldera-rename-{}", std::process::id()));
        Job::Folder(root.clone()).run()?;
        let a = root.join("first.txt");
        let b = root.join("second.txt");
        fs::write(&a, "first")?;
        fs::write(&b, "second")?;
        assert!(Job::Rename(a.clone(), b.clone()).run().is_err());
        assert_eq!(fs::read_to_string(&b)?, "second");
        fs::remove_file(&b)?;
        Job::Rename(a, b.clone()).run()?;
        assert_eq!(fs::read_to_string(&b)?, "first");
        fs::remove_file(b)?;
        fs::remove_dir(root)?;
        Ok(())
    }

    #[test]
    #[ignore]
    fn shell_copy_move() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("caldera-transfer-{}", std::process::id()));
        let child = root.join("child");
        let other = root.join("other");
        fs::create_dir(&root)?;
        fs::create_dir(&child)?;
        fs::create_dir(&other)?;
        let a = root.join("text.txt");
        let b = child.join("text.txt");
        let c = other.join("text.txt");
        fs::write(&a, "Caldera")?;
        Job::Transfer(vec![a.clone()], child.clone(), false).run()?;
        assert_eq!(fs::read_to_string(&b)?, "Caldera");
        assert!(a.exists());
        Job::Transfer(vec![b.clone()], other.clone(), true).run()?;
        assert_eq!(fs::read_to_string(&c)?, "Caldera");
        assert!(!b.exists());
        fs::remove_file(a)?;
        fs::remove_file(c)?;
        fs::remove_dir(child)?;
        fs::remove_dir(other)?;
        fs::remove_dir(root)?;
        Ok(())
    }
}
