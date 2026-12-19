//! Optional per-user registration. Never write UserChoice or change defaults.
//! All keys have a private application / ProgID prefix, including on removal.
use crate::{
    catalog::{PHOTO, VIDEO},
    common::wide,
};
use windows::{
    Win32::{
        Foundation::*,
        Storage::Packaging::Appx::GetCurrentPackageFullName,
        System::Registry::*,
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{PCWSTR, Result, w},
};

const APP: &str = "OpenPhotos.Viewer";
const CAPS: &str = r"Software\OpenPhotos.Viewer\Capabilities";
const REGISTERED: &str = r"Software\RegisteredApplications";

pub fn packaged() -> bool {
    let mut length = 0;
    unsafe { GetCurrentPackageFullName(&mut length, None) == ERROR_INSUFFICIENT_BUFFER }
}

fn value(key: &str, name: &str, text: &str) -> Result<()> {
    let bytes = wide(text);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            REG_SZ.0,
            Some(bytes.as_ptr().cast()),
            (bytes.len() * 2) as u32,
        )
        .ok()
    }
}
fn remove(key: &str, name: Option<&str>) -> Result<()> {
    let key = wide(key);
    let status = unsafe {
        if let Some(name) = name {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(wide(name).as_ptr()),
            )
        } else {
            RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()))
        }
    };
    if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
        Ok(())
    } else {
        status.ok()
    }
}

pub fn register(enabled: bool) -> Result<()> {
    // MSIX declares associations in the package manifest. Windows owns their lifecycle.
    if packaged() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from(E_FAIL))?;
    let icon = format!("\"{}\",0", exe.display());
    let command = format!("\"{}\" \"%1\"", exe.display());
    for (id, label, extensions) in [
        ("OpenPhotos.Viewer.Photo", "OpenPhotos image", PHOTO),
        ("OpenPhotos.Viewer.Video", "OpenPhotos video", VIDEO),
    ] {
        let class = format!(r"Software\Classes\{id}");
        if enabled {
            value(&class, "", label)?;
            value(&format!(r"{class}\DefaultIcon"), "", &icon)?;
            value(&format!(r"{class}\shell\open\command"), "", &command)?;
        }
        for ext in extensions {
            let key = format!(r"Software\Classes\.{ext}\OpenWithProgids");
            if enabled {
                value(&format!(r"{CAPS}\FileAssociations"), &format!(".{ext}"), id)?;
                value(&key, id, "")?;
            } else {
                remove(&key, Some(id))?;
            }
        }
        if !enabled {
            remove(&class, None)?;
        }
    }
    if enabled {
        value(CAPS, "ApplicationName", "OpenPhotos")?;
        value(CAPS, "ApplicationDescription", "Photo and video viewer")?;
        value(CAPS, "ApplicationIcon", &icon)?;
        value(REGISTERED, APP, CAPS)?;
    } else {
        remove(REGISTERED, Some(APP))?;
        remove(r"Software\OpenPhotos.Viewer", None)?;
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

pub fn default_apps(hwnd: HWND) -> Result<()> {
    let settings = if packaged() {
        w!("ms-settings:defaultapps")
    } else {
        register(true)?;
        w!("ms-settings:defaultapps?registeredAppUser=OpenPhotos.Viewer")
    };
    let result =
        unsafe { ShellExecuteW(Some(hwnd), w!("open"), settings, None, None, SW_SHOWNORMAL) };
    if result.0 as usize <= 32 {
        return Err(E_FAIL.into());
    }
    Ok(())
}
