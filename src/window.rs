//! The window procedure only enqueues owned input. Native pickers, clipboard
//! providers and shell operations can all re-enter the message pump.
use crate::{
    common::{WM_WAKE, wide},
    geometry::{Point, Rect, Size, pt},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Power::*},
        UI::{
            Controls::MARGINS,
            HiDpi::*,
            Input::{KeyboardAndMouse::*, Touch::*},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};

const CLASS: PCWSTR = w!("OpenPhotos.Viewer.1");
const OPEN: usize = 0x4f50484f;

#[derive(Default, Clone, Copy)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub repeat: bool,
}

pub enum Event {
    Paint,
    Resize,
    Close,
    Activate,
    LostFocus,
    CancelDrag,
    Open(PathBuf),
    Move(Point),
    Leave,
    Down(Point),
    Up(Point),
    Double(Point),
    Context(Point),
    Scroll(Point, f32, bool),
    Middle,
    Step(isize),
    Key(u16, Keys),
    Character(u16),
    Gesture(Point, f32, bool),
}

#[derive(Default)]
struct Chrome {
    height: f32,
    buttons: Vec<Rect>,
    maximize: Rect,
    fullscreen: bool,
}

thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static CHROME: RefCell<Chrome> = RefCell::default();
    static CURSOR: Cell<PCWSTR> = const { Cell::new(IDC_ARROW) };
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static SIZING: Cell<bool> = const { Cell::new(false) };
}

fn emit(e: Event) {
    EVENTS.with_borrow_mut(|q| {
        if matches!(
            (&e, q.back()),
            (Event::Move(_), Some(Event::Move(_)))
                | (Event::Resize, Some(Event::Resize))
                | (Event::Paint, Some(Event::Paint))
        ) {
            q.pop_back();
        }
        q.push_back(e);
    });
}

pub fn next() -> Option<Event> {
    EVENTS.with_borrow_mut(VecDeque::pop_front)
}

pub fn motion_enabled() -> bool {
    let mut enabled = 0i32;
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    enabled != 0
}

pub fn messages() {
    unsafe {
        let mut msg = MSG::default();
        for _ in 0..128 {
            if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                break;
            }
            if msg.message == WM_QUIT {
                emit(Event::Close);
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub fn wait(watcher: Option<HANDLE>, deadline: Option<Instant>) -> bool {
    if EVENTS.with_borrow(|q| !q.is_empty()) {
        return false;
    }
    let ms = deadline.map_or(u32::MAX, |at| {
        at.saturating_duration_since(Instant::now())
            .as_micros()
            .div_ceil(1000)
            .min(u32::MAX as u128 - 1) as u32
    });
    let signal = unsafe {
        MsgWaitForMultipleObjectsEx(
            watcher.as_ref().map(std::slice::from_ref),
            ms,
            QS_ALLINPUT,
            MWMO_INPUTAVAILABLE,
        )
    };
    watcher.is_some() && signal == WAIT_OBJECT_0
}

pub fn try_forward(path: Option<&Path>) -> bool {
    unsafe {
        let Ok(hwnd) = FindWindowW(CLASS, None) else {
            return false;
        };
        let file = wide(path.unwrap_or(Path::new("")));
        let packet = COPYDATASTRUCT {
            dwData: OPEN,
            cbData: (file.len() * 2) as u32,
            lpData: file.as_ptr() as _,
        };
        let mut result = 0;
        let sent = SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&packet as *const _ as _),
            SMTO_ABORTIFHUNG,
            1600,
            Some(&mut result),
        );
        if sent.0 != 0 && result == 1 {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
            return true;
        }
        false
    }
}

// Our caption occupies the entire non-client area. Opt in explicitly so
// DWM can round the window and draw the shadow outside the swap chain.
// Windows handles snapping and maximizing. F11 uses a borderless popup.
fn set_frame(hwnd: HWND, fullscreen: bool) {
    let preference = if fullscreen {
        DWMWCP_DONOTROUND
    } else {
        DWMWCP_ROUND
    };
    unsafe {
        // The corner attribute is unavailable on Windows 10.
        if DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&preference as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            size_of_val(&preference) as u32,
        )
        .is_ok()
        {
            let edge = i32::from(!fullscreen);
            let _ = DwmExtendFrameIntoClientArea(
                hwnd,
                &MARGINS {
                    cxLeftWidth: edge,
                    cxRightWidth: edge,
                    cyTopHeight: edge,
                    cyBottomHeight: edge,
                },
            );
        }
    }
}

pub fn create() -> Result<HWND> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = |size| {
            LoadImageW(
                Some(instance),
                PCWSTR(1usize as _),
                IMAGE_ICON,
                size,
                size,
                LR_SHARED,
            )
            .map(|h| HICON(h.0))
            .unwrap_or_default()
        };
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hIcon: icon(GetSystemMetrics(SM_CXICON)),
            hIconSm: icon(GetSystemMetrics(SM_CXSMICON)),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(windows::core::Error::from_thread());
        }
        let mut area = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut area as *mut RECT).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )?;
        let dpi = GetDpiForSystem() as f32 / 96.;
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let width = ((1260. * dpi) as i32).min(aw * 93 / 100);
        let height = ((840. * dpi) as i32).min(ah * 92 / 100);
        let hwnd = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            CLASS,
            w!("OpenPhotos"),
            WS_OVERLAPPEDWINDOW,
            area.left + (aw - width) / 2,
            area.top + (ah - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let yes = 1u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&yes as *const u32).cast(),
            4,
        );
        set_frame(hwnd, false);
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
        let attr = [
            GESTURECONFIG {
                dwID: GID_ZOOM,
                dwWant: 1,
                dwBlock: 0,
            },
            GESTURECONFIG {
                dwID: GID_PAN,
                dwWant: 1,
                dwBlock: 2 | 4,
            },
        ];
        let _ = SetGestureConfig(hwnd, 0, &attr, size_of::<GESTURECONFIG>() as u32);
        Ok(hwnd)
    }
}

pub fn show(hwnd: HWND, place: Option<WINDOWPLACEMENT>) {
    unsafe {
        if let Some(mut p) = place {
            p.length = size_of::<WINDOWPLACEMENT>() as u32;
            if !MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONULL).is_invalid()
                && SetWindowPlacement(hwnd, &p).is_ok()
            {
                return;
            }
        }
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
    }
}
pub fn placement(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
    let mut p = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe {
        GetWindowPlacement(hwnd, &mut p).ok()?;
    }
    if p.showCmd != SW_SHOWMAXIMIZED.0 as u32 {
        p.showCmd = SW_SHOWNORMAL.0 as u32;
    }
    Some(p)
}
pub fn fullscreen(hwnd: HWND, enable: bool, saved: &mut Option<WINDOWPLACEMENT>) {
    CHROME.with_borrow_mut(|c| c.fullscreen = enable);
    unsafe {
        let flags = SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_NOZORDER | SWP_NOACTIVATE;
        if enable {
            *saved = placement(hwnd);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
            let r = mi.rcMonitor;
            SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
            set_frame(hwnd, true);
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                flags,
            );
        } else {
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                (WS_OVERLAPPEDWINDOW | WS_VISIBLE).0 as isize,
            );
            set_frame(hwnd, false);
            if let Some(p) = saved.take() {
                let _ = SetWindowPlacement(hwnd, &p);
            }
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, flags | SWP_NOMOVE | SWP_NOSIZE);
        }
    }
}
pub fn size(hwnd: HWND) -> Size {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    Size::new(r.right.max(0) as u32, r.bottom.max(0) as u32)
}
pub fn dpi(hwnd: HWND) -> f32 {
    (unsafe { GetDpiForWindow(hwnd) } as f32 / 96.).max(1.)
}
pub fn title(hwnd: HWND, s: &str) {
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(wide(s).as_ptr()));
    }
}
pub fn zoomed(hwnd: HWND) -> bool {
    unsafe { IsZoomed(hwnd).as_bool() }
}
pub fn minimized(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd).as_bool() }
}
pub fn minimize(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
    }
}
pub fn maximize(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(
            hwnd,
            if zoomed(hwnd) {
                SW_RESTORE
            } else {
                SW_MAXIMIZE
            },
        );
    }
}
pub fn close(hwnd: HWND) {
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}
pub fn power(awake: bool) {
    unsafe {
        SetThreadExecutionState(if awake {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED
        } else {
            ES_CONTINUOUS
        });
    }
}
pub fn capture(hwnd: HWND, on: bool) {
    unsafe {
        if on {
            SetCapture(hwnd);
        } else if GetCapture() == hwnd {
            let _ = ReleaseCapture();
        }
    }
}
pub fn cursor(id: PCWSTR) {
    CURSOR.set(id);
    unsafe {
        SetCursor(LoadCursorW(None, id).ok());
    }
}
pub fn chrome(height: f32, buttons: Vec<Rect>, maximize: Rect) {
    CHROME.with_borrow_mut(|c| {
        c.height = height;
        c.buttons = buttons;
        c.maximize = maximize;
    });
}
pub fn message(text: &str) {
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide(text).as_ptr()),
            w!("OpenPhotos"),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn point(hwnd: HWND, p: LPARAM, screen: bool) -> Point {
    let mut xy = POINT {
        x: p.0 as i16 as i32,
        y: (p.0 >> 16) as i16 as i32,
    };
    if screen {
        unsafe {
            let _ = ScreenToClient(hwnd, &mut xy);
        }
    }
    let scale = dpi(hwnd);
    pt(xy.x as f32 / scale, xy.y as f32 / scale)
}

fn hit_test(hwnd: HWND, p: Point) -> u32 {
    CHROME.with_borrow(|c| {
        if c.fullscreen {
            return HTCLIENT;
        }
        let size = size(hwnd);
        let scale = dpi(hwnd);
        let w = size.w as f32 / scale;
        let h = size.h as f32 / scale;
        if !zoomed(hwnd) {
            let (left, right, top, bottom) = (p.x < 6., p.x >= w - 6., p.y < 5., p.y >= h - 6.);
            match (left, right, top, bottom) {
                (true, _, true, _) => return HTTOPLEFT,
                (_, true, true, _) => return HTTOPRIGHT,
                (true, _, _, true) => return HTBOTTOMLEFT,
                (_, true, _, true) => return HTBOTTOMRIGHT,
                (true, _, _, _) => return HTLEFT,
                (_, true, _, _) => return HTRIGHT,
                (_, _, true, _) => return HTTOP,
                (_, _, _, true) => return HTBOTTOM,
                _ => {}
            }
        }
        if c.maximize.contains(p) {
            return HTMAXBUTTON;
        }
        if p.y < c.height && !c.buttons.iter().any(|r| r.contains(p)) {
            return HTCAPTION;
        }
        HTCLIENT
    })
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCCALCSIZE => {
                if wp.0!=0 && zoomed(hwnd) && !CHROME.with_borrow(|c| c.fullscreen) {
                    let r = &mut (*(lp.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                    let mut mi = MONITORINFO { cbSize:size_of::<MONITORINFO>() as u32,..Default::default() };
                    if GetMonitorInfoW(MonitorFromRect(r,MONITOR_DEFAULTTONEAREST),&mut mi).as_bool() {
                        *r = mi.rcWork;
                    }
                }
            }
            WM_NCHITTEST => return LRESULT(hit_test(hwnd,point(hwnd,lp,true)) as isize),
            WM_NCMOUSEMOVE => {
                emit(Event::Move(point(hwnd,lp,true)));
                return DefWindowProcW(hwnd,msg,wp,lp);
            }
            WM_NCLBUTTONDOWN if wp.0==HTMAXBUTTON as usize => maximize(hwnd),
            WM_GETMINMAXINFO => {
                let info = &mut *(lp.0 as *mut MINMAXINFO);
                let scale = dpi(hwnd);
                info.ptMinTrackSize = POINT { x:(550.*scale) as i32,y:(385.*scale) as i32 };
            }
            WM_SETCURSOR if lp.0 as u16 == HTCLIENT as u16 => {
                SetCursor(LoadCursorW(None,CURSOR.get()).ok());
                return LRESULT(1);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_DWMCOMPOSITIONCHANGED => set_frame(hwnd, CHROME.with_borrow(|c| c.fullscreen)),
            WM_PAINT => { let _ = ValidateRect(Some(hwnd),None); emit(Event::Paint); }
            WM_ENTERSIZEMOVE => SIZING.set(true),
            WM_EXITSIZEMOVE => { SIZING.set(false); emit(Event::Resize); }
            WM_SIZE => {
                if SIZING.get() { crate::resize_live(); }
                else { emit(Event::Resize); }
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(hwnd,None,r.left,r.top,r.right-r.left,r.bottom-r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER);
                emit(Event::Resize);
            }
            WM_CLOSE => emit(Event::Close),
            WM_DESTROY => PostQuitMessage(0),
            WM_SETFOCUS => emit(Event::Activate),
            WM_KILLFOCUS => emit(Event::LostFocus),
            WM_CAPTURECHANGED => emit(Event::CancelDrag),
            WM_MOUSEMOVE => {
                if !TRACKING.replace(true) {
                    let mut track = TRACKMOUSEEVENT { cbSize:size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags:TME_LEAVE,hwndTrack:hwnd,..Default::default() };
                    let _ = TrackMouseEvent(&mut track);
                }
                emit(Event::Move(point(hwnd,lp,false)));
            }
            0x02a3 /* WM_MOUSELEAVE */ => { TRACKING.set(false); emit(Event::Leave); }
            WM_LBUTTONDOWN => emit(Event::Down(point(hwnd,lp,false))),
            WM_LBUTTONUP => emit(Event::Up(point(hwnd,lp,false))),
            WM_LBUTTONDBLCLK => emit(Event::Double(point(hwnd,lp,false))),
            WM_MBUTTONDOWN => emit(Event::Middle),
            WM_RBUTTONUP => emit(Event::Context(point(hwnd,lp,false))),
            WM_XBUTTONDOWN => {
                emit(Event::Step(if wp.0>>16==1 { -1 } else { 1 }));
                return LRESULT(1);
            }
            WM_MOUSEWHEEL => emit(Event::Scroll(point(hwnd,lp,true), (wp.0>>16) as i16 as f32/120., wp.0 & 8!=0)),
            WM_GESTURE => {
                let handle = HGESTUREINFO(lp.0 as _);
                let mut g = GESTUREINFO { cbSize:size_of::<GESTUREINFO>() as u32,..Default::default() };
                if GetGestureInfo(handle,&mut g).is_ok() && (g.dwID==GID_ZOOM.0 || g.dwID==GID_PAN.0) {
                    let xy = LPARAM(g.ptsLocation.x as u16 as isize | ((g.ptsLocation.y as isize)<<16));
                    emit(Event::Gesture(point(hwnd,xy,true),if g.dwID==GID_ZOOM.0 { g.ullArguments as f32 } else { 0. },g.dwFlags&1!=0));
                    let _ = CloseGestureInfoHandle(handle);
                } else { return DefWindowProcW(hwnd,msg,wp,lp); }
            }
            WM_KEYDOWN => emit(Event::Key(wp.0 as u16, Keys {
                ctrl:GetKeyState(VK_CONTROL.0 as i32)<0,shift:GetKeyState(VK_SHIFT.0 as i32)<0,
                repeat:lp.0 & (1<<30)!=0,
            })),
            WM_CHAR => emit(Event::Character(wp.0 as u16)),
            WM_DROPFILES => {
                let drop = HDROP(wp.0 as _);
                let mut path = vec![0;DragQueryFileW(drop,0,None) as usize+1];
                let len = DragQueryFileW(drop,0,Some(&mut path)) as usize;
                if len>0 { emit(Event::Open(OsString::from_wide(&path[..len]).into())); }
                DragFinish(drop);
            }
            WM_COPYDATA if lp.0!=0 => {
                let data = &*(lp.0 as *const COPYDATASTRUCT);
                if data.dwData==OPEN && (2..=65536).contains(&data.cbData) && data.cbData.is_multiple_of(2)
                    && !data.lpData.is_null() {
                    let mut buf = vec![0u16;data.cbData as usize/2];
                    std::ptr::copy_nonoverlapping(data.lpData.cast::<u8>(),buf.as_mut_ptr().cast(),data.cbData as usize);
                    if buf.pop()!=Some(0) || buf.contains(&0) { return LRESULT(0); }
                    if !buf.is_empty() {
                        let path = PathBuf::from(OsString::from_wide(&buf));
                        if !path.is_absolute() { return LRESULT(0); }
                        emit(Event::Open(path));
                    }
                    emit(Event::Activate);
                    return LRESULT(1);
                }
            }
            WM_WAKE => {}
            _ => return DefWindowProcW(hwnd,msg,wp,lp),
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Checks the native frame on a hidden desktop window"]
    fn native_window_corners() {
        let hwnd = create().unwrap();
        let read = || {
            let mut value = DWMWCP_DEFAULT;
            unsafe {
                assert!(!IsWindowVisible(hwnd).as_bool());
                DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&mut value as *mut DWM_WINDOW_CORNER_PREFERENCE).cast(),
                    size_of_val(&value) as u32,
                )
                .map(|()| value)
            }
        };
        match read() {
            Err(error) if error.code() == E_INVALIDARG => {
                // Windows 10 keeps its standard frame.
                eprintln!("Windows does not support DWM corner preferences");
            }
            result => {
                assert_eq!(result.unwrap(), DWMWCP_ROUND);
                set_frame(hwnd, true);
                assert_eq!(read().unwrap(), DWMWCP_DONOTROUND);
                set_frame(hwnd, false);
                assert_eq!(read().unwrap(), DWMWCP_ROUND);
            }
        }
        let scale = dpi(hwnd);
        let size = size(hwnd);
        let (right, bottom) = (size.w as f32 / scale - 2., size.h as f32 / scale - 2.);
        for (x, y, expected) in [
            (2., 2., HTTOPLEFT),
            (right, 2., HTTOPRIGHT),
            (2., bottom, HTBOTTOMLEFT),
            (right, bottom, HTBOTTOMRIGHT),
        ] {
            assert_eq!(hit_test(hwnd, pt(x, y)), expected);
        }
        close(hwnd);
    }
}
