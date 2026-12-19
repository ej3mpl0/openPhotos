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
}

pub fn picker(hwnd: HWND, what: Pick) -> Result<Option<PathBuf>> {
    unsafe {
        let cls = if matches!(what, Pick::Save(_)) {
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
                dlg.SetTitle(w!("Abrir foto o vídeo"))?;
                dlg.SetFileTypes(&[
                    COMDLG_FILTERSPEC {
                        pszName: w!("Fotos y vídeos"),
                        pszSpec: PCWSTR(combined.as_ptr()),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Fotos"),
                        pszSpec: PCWSTR(photos.as_ptr()),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Vídeos"),
                        pszSpec: PCWSTR(videos.as_ptr()),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Todos los archivos"),
                        pszSpec: w!("*.*"),
                    },
                ])?;
                flags |= FOS_FILEMUSTEXIST;
            }
            Pick::Folder => {
                dlg.SetTitle(w!("Abrir carpeta"))?;
                flags |= FOS_PICKFOLDERS;
            }
            Pick::Save(suggest) => {
                dlg.SetTitle(w!("Guardar una copia"))?;
                dlg.SetFileTypes(&[
                    COMDLG_FILTERSPEC {
                        pszName: w!("Imagen PNG"),
                        pszSpec: w!("*.png"),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Imagen JPEG"),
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
            ("Captura", "System.Photo.DateTaken"),
            ("Grabación", "System.Media.DateEncoded"),
            ("Cámara", "System.Photo.CameraModel"),
            ("Objetivo", "System.Photo.LensModel"),
            ("Distancia focal", "System.Photo.FocalLength"),
            ("Apertura", "System.Photo.FNumber"),
            ("Exposición", "System.Photo.ExposureTime"),
            ("ISO", "System.Photo.ISOSpeed"),
            ("Latitud", "System.GPS.LatitudeDecimal"),
            ("Longitud", "System.GPS.LongitudeDecimal"),
            ("Fotogramas", "System.Video.FrameRate"),
            ("Tasa de bits", "System.Video.TotalBitrate"),
            ("Compresión", "System.Video.Compression"),
            ("Audio", "System.Audio.EncodingBitrate"),
            ("Canales", "System.Audio.ChannelCount"),
            ("Autor", "System.Author"),
            ("Modificado", "System.DateModified"),
            ("Creado", "System.DateCreated"),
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
