use crate::{
    catalog::{Item, PHOTO, VIDEO},
    common::wide,
};
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr,
};
use windows::{
    Win32::{
        Foundation::*,
        System::Com::{StructuredStorage::PropVariantClear, *},
        UI::{
            Shell::{Common::COMDLG_FILTERSPEC, PropertiesSystem::*, *},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, PWSTR, Result, w},
};

pub(crate) fn owned(raw: PWSTR) -> OsString {
    unsafe {
        if raw.is_null() {
            return OsString::new();
        }
        let value = OsString::from_wide(raw.as_wide());
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        value
    }
}

pub enum Pick<'a> {
    File,
    Folder,
    Save(&'a str),
    SaveVideo(&'a str),
}

pub fn picker(hwnd: HWND, what: Pick) -> Result<Option<PathBuf>> {
    unsafe {
        let cls = if matches!(what, Pick::Save(_) | Pick::SaveVideo(_)) {
            &FileSaveDialog
        } else {
            &FileOpenDialog
        };
        let dlg: IFileDialog = CoCreateInstance(cls, None, CLSCTX_INPROC_SERVER)?;
        let mut flags =
            dlg.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_PATHMUSTEXIST;
        match what {
            Pick::File => {
                let filter = |ext: &[&str]| {
                    ext.iter()
                        .map(|x| format!("*.{x}"))
                        .collect::<Vec<_>>()
                        .join(";")
                };
                let photos = filter(PHOTO);
                let videos = filter(VIDEO);
                let combined = wide(format!("{photos};{videos}"));
                let photos = wide(photos);
                let videos = wide(videos);
                dlg.SetTitle(w!("Open a photo or video"))?;
                dlg.SetFileTypes(&[
                    COMDLG_FILTERSPEC {
                        pszName: w!("Photos and videos"),
                        pszSpec: PCWSTR(combined.as_ptr()),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Photos"),
                        pszSpec: PCWSTR(photos.as_ptr()),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Videos"),
                        pszSpec: PCWSTR(videos.as_ptr()),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("All files"),
                        pszSpec: w!("*.*"),
                    },
                ])?;
                flags |= FOS_FILEMUSTEXIST;
            }
            Pick::Folder => {
                dlg.SetTitle(w!("Open folder"))?;
                flags |= FOS_PICKFOLDERS;
            }
            Pick::SaveVideo(suggest) => {
                dlg.SetTitle(w!("Save video clip"))?;
                dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("MP4 video"),
                    pszSpec: w!("*.mp4"),
                }])?;
                dlg.SetDefaultExtension(w!("mp4"))?;
                dlg.SetFileName(PCWSTR(wide(suggest).as_ptr()))?;
                flags |= FOS_OVERWRITEPROMPT | FOS_STRICTFILETYPES;
            }
            Pick::Save(suggest) => {
                dlg.SetTitle(w!("Save a copy"))?;
                dlg.SetFileTypes(&[
                    COMDLG_FILTERSPEC {
                        pszName: w!("PNG image"),
                        pszSpec: w!("*.png"),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("JPEG image"),
                        pszSpec: w!("*.jpg;*.jpeg"),
                    },
                ])?;
                dlg.SetDefaultExtension(w!("png"))?;
                dlg.SetFileName(PCWSTR(wide(suggest).as_ptr()))?;
                flags |= FOS_OVERWRITEPROMPT | FOS_STRICTFILETYPES;
            }
        }
        dlg.SetOptions(flags)?;
        match dlg.Show(Some(hwnd)) {
            Ok(()) => Ok(Some(
                owned(dlg.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?).into(),
            )),
            Err(err) if err.code() == windows::core::HRESULT::from_win32(ERROR_CANCELLED.0) => {
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }
}

pub fn reveal(path: &Path) -> Result<()> {
    unsafe {
        let mut item = ptr::null_mut();
        SHParseDisplayName(PCWSTR(wide(path).as_ptr()), None, &mut item, 0, None)?;
        let result = SHOpenFolderAndSelectItems(item, None, 0);
        CoTaskMemFree(Some(item.cast()));
        result
    }
}
pub fn open_with(hwnd: HWND, path: &Path) -> Result<()> {
    let path = wide(path);
    let params = OPENASINFO {
        pcszFile: PCWSTR(path.as_ptr()),
        pcszClass: PCWSTR::null(),
        oaifInFlags: OAIF_EXEC,
    };
    unsafe { SHOpenWithDialog(Some(hwnd), &params) }
}

pub fn privacy_policy(hwnd: HWND) -> Result<()> {
    let result = unsafe {
        ShellExecuteW(
            Some(hwnd),
            w!("open"),
            w!("https://github.com/ej3mpl0/openPhotos/blob/main/PRIVACY.md"),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err(E_FAIL.into());
    }
    Ok(())
}

pub fn wallpaper(path: &Path) -> Result<()> {
    let mut path = wide(path);
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(path.as_mut_ptr().cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
}

pub type Properties = Vec<(&'static str, String)>;
pub fn properties(item: &Item) -> Properties {
    let mut rows = Vec::new();
    if item.virtual_image() {
        return rows;
    }
    unsafe {
        let Ok(store): Result<IPropertyStore> =
            SHGetPropertyStoreFromParsingName(PCWSTR(wide(&item.path).as_ptr()), None, GPS_DEFAULT)
        else {
            return rows;
        };
        for (label, id) in [
            ("Date taken", "System.Photo.DateTaken"),
            ("Date encoded", "System.Media.DateEncoded"),
            ("Camera", "System.Photo.CameraModel"),
            ("Lens", "System.Photo.LensModel"),
            ("Focal length", "System.Photo.FocalLength"),
            ("Aperture", "System.Photo.FNumber"),
            ("Exposure time", "System.Photo.ExposureTime"),
            ("ISO", "System.Photo.ISOSpeed"),
            ("Latitude", "System.GPS.LatitudeDecimal"),
            ("Longitude", "System.GPS.LongitudeDecimal"),
            ("Frame rate", "System.Video.FrameRate"),
            ("Bit rate", "System.Video.TotalBitrate"),
            ("Compression", "System.Video.Compression"),
            ("Audio bit rate", "System.Audio.EncodingBitrate"),
            ("Audio channels", "System.Audio.ChannelCount"),
            ("Author", "System.Author"),
            ("Date modified", "System.DateModified"),
            ("Date created", "System.DateCreated"),
        ] {
            let mut key = PROPERTYKEY::default();
            if PSGetPropertyKeyFromName(PCWSTR(wide(id).as_ptr()), &mut key).is_err() {
                continue;
            }
            if let Ok(mut value) = store.GetValue(&key) {
                if let Ok(raw) = PSFormatForDisplayAlloc(&key, &value, PDFF_DEFAULT) {
                    let s = owned(raw).to_string_lossy().trim().to_owned();
                    if !s.is_empty() {
                        rows.push((label, s));
                    }
                }
                let _ = PropVariantClear(&mut value);
            }
        }
    }
    rows
}
