use std::{
    ffi::OsStr, io::Write, os::windows::ffi::OsStrExt, path::PathBuf, sync::OnceLock, time::Instant,
};
use windows::{
    Win32::{Foundation::*, System::Com::*, UI::WindowsAndMessaging::*},
    core::Result,
};

pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

/// Only a wake-up crosses the window boundary. Rust channels own all payloads,
/// including for workers that finish while a window is closing.
#[derive(Clone, Copy)]
pub struct Wake(isize);
pub const WM_WAKE: u32 = WM_APP + 12;

impl Wake {
    pub fn new(hwnd: HWND) -> Self {
        Self(hwnd.0 as isize)
    }
    pub fn signal(self) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.0 as _)), WM_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

pub struct Apartment(std::marker::PhantomData<*const ()>);
impl Apartment {
    pub fn init(mode: COINIT) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, mode | COINIT_DISABLE_OLE1DDE).ok()?;
        }
        Ok(Self(std::marker::PhantomData))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

static TRACE: OnceLock<Option<(Instant, PathBuf)>> = OnceLock::new();
pub fn trace(msg: impl std::fmt::Display) {
    if let Some((start, path)) = TRACE
        .get_or_init(|| std::env::var_os("OPENPHOTOS_TRACE").map(|p| (Instant::now(), p.into())))
    {
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{elapsed:9.2} ms  {msg}");
        }
    }
}
