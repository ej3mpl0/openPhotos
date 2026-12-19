//! Shell file operations. Keep the actual recycle-bin path returned by the
//! operation, so undo cannot confuse files with matching names or timestamps.
use crate::common::wide;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::MoveFileW,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{Error, HRESULT, PCWSTR, Ref, Result, implement, s},
};

fn valid_stem(name: &str) -> bool {
    if name.is_empty()
        || name.trim() != name
        || name.ends_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return false;
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        base.as_str(),
        "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
    ) && !(base.len() == 4
        && (base.starts_with("COM") || base.starts_with("LPT"))
        && base.as_bytes()[3].is_ascii_digit())
}

pub fn rename(path: &Path, stem: &str) -> Result<PathBuf> {
    if !valid_stem(stem) {
        return Err(E_INVALIDARG.into());
    }
    let mut name = std::ffi::OsString::from(stem);
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    let new = path.with_file_name(name);
    if new != path {
        // MoveFileW will never silently replace an existing destination.
        unsafe {
            MoveFileW(PCWSTR(wide(path).as_ptr()), PCWSTR(wide(&new).as_ptr()))?;
        }
    }
    Ok(new)
}

pub struct Recycled(PathBuf);

fn recycle_path(item: &IShellItem) -> Result<PathBuf> {
    let path = unsafe {
        item.GetDisplayName(SIGDN_FILESYSPATH)
            .or_else(|_| item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING))?
    };
    Ok(crate::shell::owned(path).into())
}

impl Recycled {
    pub fn restore(&self, hwnd: HWND, original: &Path) -> Result<()> {
        if original.try_exists().unwrap_or(true) {
            return Err(E_ACCESSDENIED.into());
        }
        unsafe {
            // PostDeleteItem returns a filesystem item. The undelete verb
            // belongs to its matching item in the virtual Recycle Bin folder.
            let bin: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
            let items: IEnumShellItems = bin.BindToHandler(None, &BHID_EnumItems)?;
            let item = loop {
                let mut next = [None];
                items.Next(&mut next, None)?;
                let Some(candidate) = next[0].take() else {
                    return Err(E_FAIL.into());
                };
                if recycle_path(&candidate)
                    .is_ok_and(|p| p.as_os_str().eq_ignore_ascii_case(self.0.as_os_str()))
                {
                    break candidate;
                }
            };
            let menu: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject)?;
            let info = CMINVOKECOMMANDINFO {
                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                hwnd,
                lpVerb: s!("undelete"),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            menu.InvokeCommand(&info)
        }
    }
}

#[implement(IFileOperationProgressSink)]
struct Sink {
    result: Arc<Mutex<Option<Recycled>>>,
}
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        hr.ok()?;
        if let Some(item) = new.as_ref() {
            *self.result.lock().unwrap() = Some(Recycled(recycle_path(item)?));
        }
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, hr: HRESULT) -> Result<()> {
        hr.ok()
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

pub fn recycle(hwnd: HWND, path: &Path) -> Result<Recycled> {
    if !path.is_file() {
        return Err(E_INVALIDARG.into());
    }
    let result = Arc::new(Mutex::new(None));
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        op.SetOwnerWindow(hwnd)?;
        op.SetOperationFlags(
            FOFX_RECYCLEONDELETE
                | FOF_ALLOWUNDO
                | FOF_NO_CONNECTED_ELEMENTS
                | FOF_WANTNUKEWARNING
                | FOF_SILENT
                | FOF_NOCONFIRMATION
                | FOF_NOERRORUI,
        )?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None)?;
        let sink: IFileOperationProgressSink = Sink {
            result: result.clone(),
        }
        .into();
        op.DeleteItem(&item, &sink)?;
        op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() {
            return Err(E_ABORT.into());
        }
    }
    let out = result.lock().unwrap().take();
    out.ok_or_else(|| Error::from(E_FAIL))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_paths_and_devices() {
        for s in [
            "", " ", "..", "aux", "CON", "com4", "a:b", "LPT3.txt", r"..\otra", "foto.", "a/b",
        ] {
            assert!(!valid_stem(s), "{s}");
        }
        assert!(valid_stem("Verano en Cádiz 02"));
        assert!(valid_stem("perfil.v2"));
    }
}
