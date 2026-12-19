use crate::{
    common::wide,
    media::image::{self, Picture},
};
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, ptr};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::HBITMAP,
        System::{DataExchange::*, Memory::*, Ole::*},
        UI::Shell::{DragQueryFileW, HDROP},
    },
    core::{Error, Result, w},
};

struct Clipboard;
impl Clipboard {
    fn open(hwnd: HWND) -> Result<Self> {
        unsafe {
            OpenClipboard(Some(hwnd))?;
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

fn read(format: u32) -> Result<Vec<u8>> {
    unsafe {
        let handle = HGLOBAL(GetClipboardData(format)?.0);
        let len = GlobalSize(handle);
        if len == 0 || len > 512 * 1024 * 1024 {
            return Err(E_INVALIDARG.into());
        }
        let data = GlobalLock(handle);
        if data.is_null() {
            return Err(Error::from_thread());
        }
        let bytes = std::slice::from_raw_parts(data.cast::<u8>(), len).to_vec();
        let _ = GlobalUnlock(handle);
        Ok(bytes)
    }
}

struct Block(HGLOBAL);
impl Block {
    fn new(data: &[u8]) -> Result<Self> {
        unsafe {
            let this = Self(GlobalAlloc(GMEM_MOVEABLE, data.len())?);
            let dst = GlobalLock(this.0);
            if dst.is_null() {
                return Err(Error::from_thread());
            }
            ptr::copy_nonoverlapping(data.as_ptr(), dst.cast(), data.len());
            let _ = GlobalUnlock(this.0);
            Ok(this)
        }
    }
    fn publish(self, format: u32) -> Result<()> {
        unsafe {
            SetClipboardData(format, Some(HANDLE(self.0.0)))?;
        }
        // Ownership passes to the system on success.
        std::mem::forget(self);
        Ok(())
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            let _ = GlobalFree(Some(self.0));
        }
    }
}

pub fn text(hwnd: HWND) -> Result<String> {
    let _guard = Clipboard::open(hwnd)?;
    let bytes = read(CF_UNICODETEXT.0 as u32)?;
    let units: Vec<_> = bytes
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .take_while(|v| *v != 0)
        .collect();
    Ok(String::from_utf16_lossy(&units))
}
pub fn copy_text(hwnd: HWND, text: &str) -> Result<()> {
    let bytes: Vec<_> = wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
    let block = Block::new(&bytes)?;
    let _guard = Clipboard::open(hwnd)?;
    unsafe {
        EmptyClipboard()?;
    }
    block.publish(CF_UNICODETEXT.0 as u32)
}
pub fn copy_image(hwnd: HWND, png: &[u8], dib: &[u8]) -> Result<()> {
    let png_block = Block::new(png)?;
    let dib_block = Block::new(dib)?;
    let _guard = Clipboard::open(hwnd)?;
    let format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    unsafe {
        EmptyClipboard()?;
    }
    if format != 0 {
        let _ = png_block.publish(format);
    }
    dib_block.publish(CF_DIB.0 as u32)
}

pub enum Pasted {
    File(PathBuf),
    Image(Picture),
}
pub fn paste(hwnd: HWND) -> Result<Pasted> {
    let guard = Clipboard::open(hwnd)?;
    unsafe {
        if let Ok(files) = GetClipboardData(CF_HDROP.0 as u32) {
            let files = HDROP(files.0);
            let mut path = vec![0; DragQueryFileW(files, 0, None) as usize + 1];
            let n = DragQueryFileW(files, 0, Some(&mut path)) as usize;
            if n > 0 {
                return Ok(Pasted::File(OsString::from_wide(&path[..n]).into()));
            }
        }
        let png = RegisterClipboardFormatW(w!("PNG"));
        if png != 0
            && let Ok(bytes) = read(png)
        {
            drop(guard);
            return image::memory(&bytes).map(Pasted::Image);
        }
        // Windows synthesizes CF_BITMAP for DIB/DIBV5 providers.
        let handle = HBITMAP(GetClipboardData(CF_BITMAP.0 as u32)?.0);
        image::from_handle(&image::factory()?, handle, None).map(Pasted::Image)
    }
}
