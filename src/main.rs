#![windows_subsystem = "windows"]
mod app;
mod associations;
mod catalog;
#[cfg(test)]
mod checks;
mod clipboard;
mod common;
mod files;
mod geometry;
mod jobs;
mod media;
mod preferences;
mod render;
mod shell;
mod ui;
mod window;

use app::App;
use common::{Apartment, Wake, trace};
use preferences::Preferences;
use render::Canvas;
use std::{cell::RefCell, path::PathBuf, sync::mpsc, time::Instant};
use windows::{
    Win32::{Graphics::Direct3D11::ID3D11Device, System::Com::COINIT_APARTMENTTHREADED},
    core::Result,
};

/// WARP creates a D2D swap chain in a few milliseconds, without waking the
/// discrete GPU. Open the hardware driver on its own thread for DXVA video.
enum Acceleration {
    Cold,
    Starting(mpsc::Receiver<Result<ID3D11Device>>),
    Ready,
}

struct Host {
    app: App,
    canvas: Option<Canvas>,
    acceleration: Acceleration,
}

thread_local! {
    static LIVE:RefCell<Option<Host>>=const {RefCell::new(None)};
}

impl Host {
    fn resize(&mut self) -> Result<()> {
        let hwnd = self.app.hwnd;
        let c = self.canvas.as_mut().unwrap();
        let minimized = window::minimized(hwnd);
        self.app.minimized(c, minimized);
        if minimized {
            return Ok(());
        }
        c.resize(window::size(hwnd), window::dpi(hwnd))?;
        self.app.resized(c);
        Ok(())
    }
    fn recover(&mut self) -> Result<()> {
        trace("recreating graphics device");
        self.app.device_lost();
        self.canvas = None;
        let c = Canvas::new(self.app.hwnd, window::dpi(self.app.hwnd))?;
        self.app.restore();
        self.canvas = Some(c);
        self.acceleration = Acceleration::Ready;
        Ok(())
    }
    fn video(&mut self) -> Result<()> {
        if !self.app.needs_player() || window::minimized(self.app.hwnd) {
            return Ok(());
        }
        match &self.acceleration {
            Acceleration::Cold => {
                let wake = Wake::new(self.app.hwnd);
                let (send, recv) = mpsc::channel();
                std::thread::Builder::new()
                    .name("video-device".into())
                    .spawn(move || {
                        let _ = send.send(render::hardware());
                        wake.signal();
                    })
                    .expect("video device thread");
                self.acceleration = Acceleration::Starting(recv);
                return Ok(());
            }
            Acceleration::Starting(rx) => {
                match rx.try_recv() {
                    Err(mpsc::TryRecvError::Empty) => return Ok(()),
                    Ok(Ok(device)) => {
                        // Only one flip swap chain can be attached to a given HWND.
                        self.app.device_lost();
                        self.canvas = None;
                        let hwnd = self.app.hwnd;
                        let canvas = Canvas::with_device(hwnd, window::dpi(hwnd), device)
                            .or_else(|_| Canvas::new(hwnd, window::dpi(hwnd)))?;
                        self.app.restore();
                        self.canvas = Some(canvas);
                    }
                    _ => trace("hardware unavailable, using WARP"),
                }
                self.acceleration = Acceleration::Ready;
            }
            Acceleration::Ready => {}
        }
        self.app.start_player(self.canvas.as_ref().unwrap());
        Ok(())
    }
    fn tick(&mut self) -> Result<()> {
        while let Some(e) = window::next() {
            if matches!(e, window::Event::Resize) {
                if self.resize().is_err() {
                    self.recover()?;
                }
            } else {
                self.app.event(self.canvas.as_ref().unwrap(), e);
            }
            if self.app.exiting {
                return Ok(());
            }
        }
        self.app
            .update(self.canvas.as_ref().unwrap(), Instant::now());
        self.video()?;
        let canvas = self.canvas.as_ref().unwrap();
        if self.app.dirty
            && !window::minimized(self.app.hwnd)
            && let Err(e) = self.app.draw(canvas)
        {
            trace(format_args!("present failed {:?}", e.code()));
            self.recover()?;
            self.app.draw(self.canvas.as_ref().unwrap())?;
        }
        Ok(())
    }
}

// DefWindowProc owns the message loop during a drag. Leave queued commands,
// file changes and device recovery to the outer pump. A synchronous resize
// can also arrive inside a draw or native dialog while the host is borrowed.
fn live_frame(resize: bool) -> Option<Instant> {
    LIVE.with(|state| {
        let mut live = state.try_borrow_mut().ok()?;
        let host = live.as_mut()?;
        if resize {
            host.resize().ok()?;
        }
        if (!resize && host.app.video.is_none()) || window::minimized(host.app.hwnd) {
            return None;
        }
        let canvas = host.canvas.as_ref()?;
        if host.app.video.is_some() {
            host.app.advance_video(canvas, Instant::now());
        }
        if host.app.dirty && host.app.draw(canvas).is_err() {
            host.app.dirty = true;
            return None;
        }
        host.app.video.as_ref()?.deadline()
    })
}

fn run() -> Result<()> {
    trace("start");
    let mut path = None;
    let mut separate = false;
    for arg in std::env::args_os().skip(1) {
        if arg == "--new-window" {
            separate = true;
        } else if arg == "--register" || arg == "--unregister" {
            return associations::register(arg == "--register");
        } else if path.is_none() {
            path = Some(std::path::absolute(PathBuf::from(&arg)).unwrap_or_else(|_| arg.into()));
        }
    }
    if !separate && window::try_forward(path.as_deref()) {
        return Ok(());
    }
    let _apartment = Apartment::init(COINIT_APARTMENTTHREADED)?;
    let prefs = Preferences::load();
    let hwnd = window::create()?;
    let mut app = App::new(hwnd, prefs);
    trace("window created");
    // Let WIC decode the requested image while Direct3D and DirectWrite
    // initialize. The window thread only needs the device for the upload.
    if let Some(path) = path {
        app.open(path);
    }
    let c = Canvas::new(hwnd, window::dpi(hwnd))?;
    trace("graphics ready");
    window::show(hwnd, app.prefs.place);
    let acceleration = if std::env::var_os("OPENPHOTOS_SOFTWARE").is_some() {
        Acceleration::Ready
    } else {
        Acceleration::Cold
    };
    let mut host = Host {
        app,
        canvas: Some(c),
        acceleration,
    };
    host.resize()?;
    host.tick()?;
    trace("window shown");
    LIVE.set(Some(host));
    let result = loop {
        window::messages();
        let tick = LIVE.with_borrow_mut(|state| {
            let host = state.as_mut().unwrap();
            host.tick().map(|_| {
                (
                    host.app.exiting,
                    host.app.watcher.as_ref().map(|w| w.0),
                    host.app.deadline(),
                )
            })
        });
        let (exit, watch, deadline) = match tick {
            Ok(state) => state,
            Err(err) => break Err(err),
        };
        if exit {
            break Ok(());
        }
        if window::wait(watch, deadline) {
            LIVE.with_borrow_mut(|state| state.as_mut().unwrap().app.changed());
        }
    };
    if let Some(mut host) = LIVE.take() {
        host.app.shutdown();
    }
    window::close(hwnd);
    result
}

fn main() {
    if let Err(e) = run() {
        trace(format_args!("fatal {:?}", e.code()));
        window::message(&format!(
            "OpenPhotos couldn't complete the operation.\n\n{e}"
        ));
        std::process::exit(1);
    }
}
