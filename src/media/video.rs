//! Media Foundation in frame-server mode. A player owns its own event channel,
//! so late callbacks from an old file cannot affect the next selection.
use crate::{
    common::{Wake, trace, wide},
    geometry::Size,
    render::{Bitmap, Canvas},
};
use std::{
    path::Path,
    sync::{OnceLock, mpsc},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct3D11::*, Dxgi::Common::*},
        Media::MediaFoundation::*,
        System::{Com::*, LibraryLoader::*},
    },
    core::{BSTR, Error, HRESULT, Interface, PCWSTR, Result, implement, s, w},
};

// Avoid a load-time mfplat.dll dependency, including on Windows N installations.
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type Manager = unsafe extern "system" fn(*mut u32, *mut Option<IMFDXGIDeviceManager>) -> HRESULT;
type Attributes = unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT;
type OpenFile = unsafe extern "system" fn(
    MF_FILE_ACCESSMODE,
    MF_FILE_OPENMODE,
    MF_FILE_FLAGS,
    PCWSTR,
    *mut Option<IMFByteStream>,
) -> HRESULT;

struct Api {
    startup: Startup,
    shutdown: Shutdown,
    manager: Manager,
    attributes: Attributes,
    file: OpenFile,
}

impl Api {
    fn load() -> Option<Self> {
        // mfplat stays mapped for the lifetime of these function pointers.
        unsafe {
            let module =
                LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            macro_rules! function {
                ($name:literal,$ty:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(
                        GetProcAddress(module, s!($name))?,
                    )
                };
            }
            Some(Self {
                startup: function!("MFStartup", Startup),
                shutdown: function!("MFShutdown", Shutdown),
                manager: function!("MFCreateDXGIDeviceManager", Manager),
                attributes: function!("MFCreateAttributes", Attributes),
                file: function!("MFCreateFile", OpenFile),
            })
        }
    }
}

struct Runtime(&'static Api);
impl Runtime {
    fn start() -> Result<Self> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        let api = API
            .get_or_init(Api::load)
            .as_ref()
            .ok_or_else(|| Error::from(E_NOINTERFACE))?;
        unsafe {
            (api.startup)(MF_VERSION, MFSTARTUP_LITE).ok()?;
        }
        Ok(Self(api))
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.0.shutdown)();
        }
    }
}

#[implement(IMFMediaEngineNotify)]
struct Notify {
    events: mpsc::Sender<MF_MEDIA_ENGINE_EVENT>,
    wake: Wake,
}

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> Result<()> {
        let event = MF_MEDIA_ENGINE_EVENT(event as i32);
        if matches!(
            event,
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA
                | MF_MEDIA_ENGINE_EVENT_ENDED
                | MF_MEDIA_ENGINE_EVENT_ERROR
                | MF_MEDIA_ENGINE_EVENT_PLAYING
                | MF_MEDIA_ENGINE_EVENT_PAUSE
                | MF_MEDIA_ENGINE_EVENT_SEEKED
                | MF_MEDIA_ENGINE_EVENT_LOADEDDATA
                | MF_MEDIA_ENGINE_EVENT_CANPLAY
        ) && self.events.send(event).is_ok()
        {
            self.wake.signal();
        }
        Ok(())
    }
}

struct Surface {
    texture: ID3D11Texture2D,
    image: Bitmap,
    size: Size,
}

impl Surface {
    fn new(canvas: &Canvas, engine: &IMFMediaEngine) -> Result<Self> {
        unsafe {
            let mut size = Size::default();
            engine.GetNativeVideoSize(Some(&mut size.w), Some(&mut size.h))?;
            if size.area() == 0 || size.edge() > 16384 {
                return Err(E_FAIL.into());
            }
            let desc = D3D11_TEXTURE2D_DESC {
                Width: size.w,
                Height: size.h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            };
            let mut texture = None;
            canvas
                .device
                .CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = texture.ok_or_else(|| Error::from(E_FAIL))?;
            let image = canvas.wrap_texture(&texture)?;
            Ok(Self {
                texture,
                image,
                size,
            })
        }
    }
}

#[derive(Clone, Copy)]
pub struct Audio {
    pub volume: u8,
    pub muted: bool,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            volume: 75,
            muted: false,
        }
    }
}

pub struct Player {
    engine: IMFMediaEngine,
    events: mpsc::Receiver<MF_MEDIA_ENGINE_EVENT>,
    surface: Option<Surface>,
    pub ended: bool,
    frames: u64,
    play_requested: bool,
    seek_until: Option<Instant>,
    opened: Instant,
    next_tick: Instant,
    _manager: IMFDXGIDeviceManager,
    // Drop last, after all MF objects.
    _runtime: Runtime,
}

impl Drop for Player {
    fn drop(&mut self) {
        trace(format_args!("video frames={}", self.frames));
        unsafe {
            let _ = self.engine.Shutdown();
        }
    }
}

impl Player {
    pub fn open(
        path: &Path,
        canvas: &Canvas,
        wake: Wake,
        audio: Audio,
        looping: bool,
    ) -> Result<Self> {
        let runtime = Runtime::start()?;
        let api = runtime.0;
        unsafe {
            let context: ID3D11Multithread = canvas.device.GetImmediateContext()?.cast()?;
            let _ = context.SetMultithreadProtected(true);
            let mut token = 0;
            let mut manager = None;
            (api.manager)(&mut token, &mut manager).ok()?;
            let manager = manager.ok_or_else(|| Error::from(E_FAIL))?;
            manager.ResetDevice(&canvas.device, token)?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let mut attributes = None;
            (api.attributes)(&mut attributes, 4).ok()?;
            let attributes = attributes.ok_or_else(|| Error::from(E_FAIL))?;
            let (send, events) = mpsc::channel();
            let notify: IMFMediaEngineNotify = Notify { events: send, wake }.into();
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;
            let file = wide(path);
            let mut stream = None;
            (api.file)(
                MF_ACCESSMODE_READ,
                MF_OPENMODE_FAIL_IF_NOT_EXIST,
                MF_FILEFLAGS_ALLOW_WRITE_SHARING,
                PCWSTR(file.as_ptr()),
                &mut stream,
            )
            .ok()?;
            let stream = stream.ok_or_else(|| Error::from(E_FAIL))?;
            let now = Instant::now();
            let player = Self {
                engine: factory.CreateInstance(0, &attributes)?,
                events,
                surface: None,
                ended: false,
                frames: 0,
                play_requested: true,
                seek_until: None,
                opened: now,
                next_tick: now,
                _manager: manager,
                _runtime: runtime,
            };
            player.audio(audio);
            player.engine.SetAutoPlay(true)?;
            player.engine.SetLoop(looping)?;
            let source: IMFMediaEngineEx = player.engine.cast()?;
            source.SetSourceFromByteStream(&stream, &BSTR::from_wide(&file[..file.len() - 1]))?;
            Ok(player)
        }
    }
    pub fn playing(&self) -> bool {
        self.play_requested && !self.ended && unsafe { !self.engine.IsPaused().as_bool() }
    }
    pub fn toggle(&mut self) -> Result<()> {
        unsafe {
            if self.play_requested && !self.ended {
                self.engine.SetAutoPlay(false)?;
                self.engine.Pause()?;
                self.play_requested = false;
            } else {
                if self.ended {
                    self.seek(0.)?;
                }
                self.engine.Play()?;
                self.play_requested = true;
                self.next_tick = Instant::now();
            }
            Ok(())
        }
    }
    pub fn duration(&self) -> f64 {
        let t = unsafe { self.engine.GetDuration() };
        if t.is_finite() { t.max(0.) } else { 0. }
    }
    pub fn position(&self) -> f64 {
        unsafe { self.engine.GetCurrentTime().max(0.).min(self.duration()) }
    }
    pub fn seek(&mut self, time: f64) -> Result<()> {
        let duration = self.duration();
        if duration == 0. {
            return Ok(());
        }
        unsafe {
            self.engine.SetCurrentTime(time.clamp(0., duration))?;
        }
        self.ended = false;
        self.seek_until = Some(Instant::now() + Duration::from_secs(2));
        self.next_tick = Instant::now();
        Ok(())
    }
    pub fn set_loop(&self, enabled: bool) {
        unsafe {
            let _ = self.engine.SetLoop(enabled);
        }
    }
    pub fn speed(&self) -> f64 {
        unsafe { self.engine.GetPlaybackRate() }
    }
    pub fn set_speed(&self, rate: f64) -> Result<()> {
        unsafe { self.engine.SetPlaybackRate(rate) }
    }
    pub fn audio(&self, audio: Audio) {
        unsafe {
            let _ = self.engine.SetMuted(audio.muted);
            let _ = self.engine.SetVolume(audio.volume as f64 / 100.);
        }
    }
    pub fn has_audio(&self) -> bool {
        unsafe { self.engine.HasAudio().as_bool() }
    }
    pub fn frame(&self) -> Option<&Bitmap> {
        self.surface
            .as_ref()
            .filter(|_| self.frames != 0)
            .map(|s| &s.image)
    }
    pub fn size(&self) -> Option<Size> {
        self.surface.as_ref().map(|s| s.size)
    }
    pub fn deadline(&self) -> Option<Instant> {
        if self.playing() || self.seek_until.is_some() || self.frames == 0 {
            Some(self.next_tick)
        } else {
            None
        }
    }
    /// Return true only when the image or playback state has changed.
    pub fn update(&mut self, canvas: &Canvas, now: Instant) -> Result<bool> {
        let mut dirty = false;
        while let Ok(event) = self.events.try_recv() {
            dirty = true;
            match event {
                MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
                    self.surface = Some(Surface::new(canvas, &self.engine)?);
                    trace(format_args!(
                        "video metadata {:?} audio={}",
                        self.size(),
                        self.has_audio()
                    ));
                }
                MF_MEDIA_ENGINE_EVENT_ERROR => return Err(E_FAIL.into()),
                MF_MEDIA_ENGINE_EVENT_ENDED => {
                    self.ended = true;
                    self.play_requested = false;
                    self.seek_until = None;
                }
                MF_MEDIA_ENGINE_EVENT_PLAYING => {
                    self.ended = false;
                }
                MF_MEDIA_ENGINE_EVENT_SEEKED => {
                    self.seek_until = Some(now + Duration::from_millis(450));
                }
                _ => {}
            }
        }
        if self.frames == 0 && now.saturating_duration_since(self.opened) >= Duration::from_secs(15)
        {
            return Err(E_FAIL.into());
        }
        if self.seek_until.is_some_and(|until| now >= until) {
            self.seek_until = None;
        }
        if !dirty && self.deadline().is_none_or(|t| t > now) {
            return Ok(false);
        }
        self.next_tick = now + Duration::from_millis(if self.surface.is_some() { 8 } else { 100 });
        let Some(s) = &self.surface else {
            return Ok(dirty);
        };
        unsafe {
            // The projected Result<i64> also accepts S_FALSE, which means no new frame.
            let mut pts = 0;
            let tick = (self.engine.vtable().OnVideoStreamTick)(self.engine.as_raw(), &mut pts);
            if tick == S_OK {
                let dst = RECT {
                    right: s.size.w as i32,
                    bottom: s.size.h as i32,
                    ..Default::default()
                };
                let black = MFARGB {
                    rgbAlpha: 255,
                    ..Default::default()
                };
                self.engine
                    .TransferVideoFrame(&s.texture, None, &dst, Some(&black))?;
                if self.frames == 0 {
                    trace("video first frame");
                }
                self.frames += 1;
                self.seek_until = None;
                dirty = true;
            }
        }
        Ok(dirty)
    }
}
