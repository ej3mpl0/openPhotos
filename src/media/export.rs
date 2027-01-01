//! Encode from the original source or a paused GPU frame. A successful encoder
//! commit and a second file identity check precede any in-place replacement.
use super::image;
use crate::{
    catalog::{Item, extension},
    common::wide,
    geometry::{Rect, Size},
    render::ink::{self, Drawing},
};
use std::{
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr,
    time::SystemTime,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Imaging::*,
        Storage::FileSystem::*,
        System::{
            Com::{StructuredStorage::*, *},
            Variant::VARIANT,
        },
        UI::Shell::SHCreateStreamOnFileEx,
    },
    core::{Error, GUID, Interface, PCWSTR, PWSTR, Result, w},
};

pub enum Source {
    File(Item),
    Pixels(Size, Vec<u8>),
}

pub enum Target {
    Clipboard,
    Copy(PathBuf),
    Replace(Item),
}

pub enum Output {
    Clipboard { png: Vec<u8>, dib: Vec<u8> },
    Saved { path: PathBuf, replaced: bool },
}

pub struct Edit {
    pub source: Source,
    pub target: Target,
    pub turns: u8,
    pub crop: Option<Rect>,
    pub drawing: Drawing,
}

pub fn same_path(path: &Path, source: &Path) -> bool {
    if source.as_os_str().is_empty() {
        return false;
    }
    if path.as_os_str().eq_ignore_ascii_case(source.as_os_str()) {
        return true;
    }
    if !path.exists() {
        return false;
    }
    // A hard link can have a different canonical name. Compare the volume
    // and file ID when available, following junctions and symbolic links.
    fn identity(path: &Path) -> Option<(u64, [u8; 16])> {
        let file = std::fs::OpenOptions::new().access_mode(0).open(path).ok()?;
        let mut info = FILE_ID_INFO::default();
        unsafe {
            GetFileInformationByHandleEx(
                HANDLE(file.as_raw_handle()),
                FileIdInfo,
                (&mut info as *mut FILE_ID_INFO).cast(),
                size_of_val(&info) as u32,
            )
            .ok()?;
        }
        Some((info.VolumeSerialNumber, info.FileId.Identifier))
    }
    match (identity(path), identity(source)) {
        (Some(a), Some(b)) => a == b,
        _ => std::fs::canonicalize(path).ok() == std::fs::canonicalize(source).ok(),
    }
}

fn encode(
    wic: &IWICImagingFactory,
    source: &IWICBitmapSource,
    stream: &IStream,
    format: GUID,
    meta: Option<&IWICBitmapFrameDecode>,
) -> Result<()> {
    unsafe {
        let encoder = wic.CreateEncoder(&format, ptr::null())?;
        encoder.Initialize(stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        let mut properties = None;
        encoder.CreateNewFrame(&mut frame, &mut properties)?;
        let frame = frame.ok_or_else(|| Error::from(E_FAIL))?;
        if format == GUID_ContainerFormatJpeg
            && let Some(props) = &properties
        {
            let mut key = wide("ImageQuality");
            let prop = PROPBAG2 {
                pstrName: PWSTR(key.as_mut_ptr()),
                ..Default::default()
            };
            props.Write(1, &prop, &VARIANT::from(0.95f32))?;
        }
        frame.Initialize(properties.as_ref())?;
        let size = image::dimensions(source)?;
        frame.SetSize(size.w, size.h)?;
        if let Some(original) = meta {
            if let (Ok(reader), Ok(writer)) = (
                original.cast::<IWICMetadataBlockReader>(),
                frame.cast::<IWICMetadataBlockWriter>(),
            ) {
                writer.InitializeFromBlockReader(&reader)?;
            }
            if image::orientation(original) != 1 {
                let writer = frame.GetMetadataQueryWriter()?;
                let one = PROPVARIANT::from(1u16);
                writer
                    .SetMetadataByName(w!("System.Photo.Orientation"), &one)
                    .or_else(|_| writer.SetMetadataByName(w!("/app1/ifd/{ushort=274}"), &one))
                    .or_else(|_| writer.SetMetadataByName(w!("/ifd/{ushort=274}"), &one))?;
            }
        }
        frame.WriteSource(source, ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
        stream.Commit(STGC_DEFAULT)
    }
}

fn clipboard(wic: &IWICImagingFactory, source: &IWICBitmapSource) -> Result<Output> {
    let size = image::dimensions(source)?;
    if size.area() > 48_000_000 {
        return Err(E_OUTOFMEMORY.into());
    }
    unsafe {
        let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        encode(wic, source, &stream, GUID_ContainerFormatPng, None)?;
        let mut stats = STATSTG::default();
        stream.Stat(&mut stats, STATFLAG_NONAME)?;
        if stats.cbSize > 512 * 1024 * 1024 {
            return Err(E_OUTOFMEMORY.into());
        }
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut png = vec![0; stats.cbSize as usize];
        let mut read = 0;
        stream
            .Read(png.as_mut_ptr().cast(), png.len() as u32, Some(&mut read))
            .ok()?;
        if read as usize != png.len() {
            return Err(E_FAIL.into());
        }
        let mut dib = vec![0; 40 + size.area() as usize * 4];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&size.w.to_le_bytes());
        dib[8..12].copy_from_slice(&(-(size.h as i32)).to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        let src = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, source)?;
        src.CopyPixels(ptr::null(), size.w * 4, &mut dib[40..])?;
        Ok(Output::Clipboard { png, dib })
    }
}

pub(super) struct Temp(pub PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub(super) fn temp_path(path: &Path) -> PathBuf {
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    path.with_file_name(format!(".openphotos-{}-{id}.tmp", std::process::id()))
}

fn staging_file(path: &Path) -> Result<(Temp, IStream)> {
    let tmp = temp_path(path);
    let stream = unsafe {
        SHCreateStreamOnFileEx(
            PCWSTR(wide(&tmp).as_ptr()),
            (STGM_WRITE | STGM_SHARE_EXCLUSIVE | STGM_FAILIFTHERE).0,
            FILE_ATTRIBUTE_NORMAL.0,
            true,
            None,
        )?
    };
    Ok((Temp(tmp), stream))
}

impl Edit {
    pub fn run(self) -> Result<Output> {
        let wic = image::factory()?;
        let mut original = None;
        let source = match &self.source {
            Source::File(item) => {
                if matches!(&self.target, Target::Copy(path) if same_path(path, &item.path)) {
                    return Err(E_INVALIDARG.into());
                }
                if &Item::file(item.path.clone()) != item {
                    return Err(E_ABORT.into());
                }
                let decoder = image::open(&wic, &item.path)?;
                if matches!(self.target, Target::Replace(_))
                    && unsafe { decoder.GetFrameCount()? } != 1
                {
                    return Err(E_INVALIDARG.into());
                }
                let frame = unsafe { decoder.GetFrame(0)? };
                let source = frame.cast()?;
                original = Some(frame);
                source
            }
            Source::Pixels(size, bytes) => {
                if size.area() == 0 || size.area() * 4 != bytes.len() as u64 {
                    return Err(E_INVALIDARG.into());
                }
                unsafe {
                    wic.CreateBitmapFromMemory(
                        size.w,
                        size.h,
                        &GUID_WICPixelFormat32bppPBGRA,
                        size.w * 4,
                        bytes,
                    )?
                    .cast()?
                }
            }
        };
        let tag = original.as_ref().map(image::orientation).unwrap_or(1);
        let full = image::dimensions(&source)?
            .turned((tag >= 5) as u8)
            .turned(self.turns);
        let source = image::edited(&wic, source, tag, self.turns, self.crop, original.is_some())?;
        let source = ink::composite(&wic, source, &self.drawing, full, self.turns, self.crop)?;
        let (path, replaced) = match &self.target {
            Target::Clipboard => return clipboard(&wic, &source),
            Target::Copy(path) => (path.clone(), false),
            Target::Replace(item) => (item.path.clone(), true),
        };
        let format = match extension(&path).as_str() {
            "jpg" | "jpeg" | "jpe" => GUID_ContainerFormatJpeg,
            "png" => GUID_ContainerFormatPng,
            "tif" | "tiff" if replaced => GUID_ContainerFormatTiff,
            "bmp" if replaced => GUID_ContainerFormatBmp,
            _ => return Err(E_INVALIDARG.into()),
        };
        let (tmp, stream) = staging_file(&path)?;
        encode(
            &wic,
            &source,
            &stream,
            format,
            if replaced { original.as_ref() } else { None },
        )?;
        drop(stream);
        drop(source);
        drop(original);
        if let Target::Replace(item) = self.target {
            if Item::file(path.clone()) != item {
                return Err(E_ABORT.into());
            }
            unsafe {
                ReplaceFileW(
                    PCWSTR(wide(&path).as_ptr()),
                    PCWSTR(wide(&tmp.0).as_ptr()),
                    None,
                    REPLACE_FILE_FLAGS(0),
                    None,
                    None,
                )?;
            }
        } else {
            if let Source::File(item) = &self.source
                && same_path(&path, &item.path)
            {
                return Err(E_INVALIDARG.into());
            }
            // The common Save dialog already made the user confirm overwrites.
            std::fs::rename(&tmp.0, &path).map_err(|_| Error::from(E_FAIL))?;
        }
        Ok(Output::Saved { path, replaced })
    }
}
