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
        System::{
            Com::{StructuredStorage::*, *},
            LibraryLoader::*,
        },
    },
    core::{BSTR, Error, HRESULT, Interface, PCWSTR, Result, implement, s, w},
};

mod strip;
pub(super) use strip::preview_frames;

// Avoid a load-time mfplat.dll dependency, including on Windows N installations.
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type Manager = unsafe extern "system" fn(*mut u32, *mut Option<IMFDXGIDeviceManager>) -> HRESULT;
type Attributes = unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT;
type MediaType = unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT;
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
    media_type: MediaType,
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
                media_type: function!("MFCreateMediaType", MediaType),
                file: function!("MFCreateFile", OpenFile),
            })
        }
    }

    fn attributes(&self, count: u32) -> Result<IMFAttributes> {
        let mut attributes = None;
        unsafe { (self.attributes)(&mut attributes, count).ok()? };
        attributes.ok_or_else(|| Error::from(E_FAIL))
    }

    unsafe fn open(&self, file: PCWSTR) -> Result<IMFByteStream> {
        let mut stream = None;
        unsafe {
            (self.file)(
                MF_ACCESSMODE_READ,
                MF_OPENMODE_FAIL_IF_NOT_EXIST,
                MF_FILEFLAGS_ALLOW_WRITE_SHARING,
                file,
                &mut stream,
            )
            .ok()?;
        }
        stream.ok_or_else(|| Error::from(E_FAIL))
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
    fn transfer(&self, engine: &IMFMediaEngine) -> Result<()> {
        let dst = RECT {
            right: self.size.w as i32,
            bottom: self.size.h as i32,
            ..Default::default()
        };
        let black = MFARGB {
            rgbAlpha: 255,
            ..Default::default()
        };
        unsafe { engine.TransferVideoFrame(&self.texture, None, &dst, Some(&black)) }
    }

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
    background_interval: Option<Duration>,
    deferred_frame: bool,
    pending_seek: Option<f64>,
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
            let attributes = api.attributes(4)?;
            let (send, events) = mpsc::channel();
            let notify: IMFMediaEngineNotify = Notify { events: send, wake }.into();
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;
            let file = wide(path);
            let stream = api.open(PCWSTR(file.as_ptr()))?;
            let now = Instant::now();
            let player = Self {
                engine: factory.CreateInstance(0, &attributes)?,
                events,
                surface: None,
                ended: false,
                frames: 0,
                play_requested: true,
                background_interval: None,
                deferred_frame: false,
                pending_seek: None,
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
            let finished =
                self.ended || self.seek_until.is_none() && self.engine.IsEnded().as_bool();
            if self.play_requested && !finished {
                self.engine.SetAutoPlay(false)?;
                self.engine.Pause()?;
                self.play_requested = false;
            } else {
                if let Some(time) = self.pending_seek.take() {
                    self.seek_now(if time >= self.duration() { 0. } else { time })?;
                } else if finished {
                    self.seek_now(0.)?;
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
        if let Some(time) = self.pending_seek {
            time
        } else if self.ended {
            self.duration()
        } else {
            unsafe { self.engine.GetCurrentTime().max(0.).min(self.duration()) }
        }
    }
    pub fn seek(&mut self, time: f64) -> Result<()> {
        let duration = self.duration();
        if duration == 0. || !time.is_finite() {
            return Ok(());
        }
        let time = time.clamp(0., duration);
        // Consume only the latest pointer position at the next video tick.
        // The slider itself reflects the request immediately, even in pause.
        if self.ended {
            return self.seek_now(time);
        }
        self.pending_seek = Some(time);
        Ok(())
    }
    fn frame_duration(&self) -> Option<f64> {
        let ex: IMFMediaEngineEx = self.engine.cast().ok()?;
        unsafe {
            for stream in 0..ex.GetNumberOfStreams().ok()? {
                let Ok(mut value) = ex.GetStreamAttribute(stream, &MF_MT_FRAME_RATE) else {
                    continue;
                };
                let rate = PropVariantToUInt64(&value);
                let _ = PropVariantClear(&mut value);
                if let Ok(rate) = rate {
                    let (num, den) = (rate >> 32, rate as u32);
                    if num != 0 && den != 0 {
                        return Some(den as f64 / num as f64);
                    }
                }
            }
        }
        None
    }
    fn seek_now(&mut self, time: f64) -> Result<()> {
        unsafe {
            // End of stream stops presentation without necessarily pausing
            // the media clock. Seeking back must not silently resume audio.
            if self.ended || self.engine.IsEnded().as_bool() {
                self.engine.SetAutoPlay(false)?;
                self.engine.Pause()?;
                self.play_requested = false;
            }
            // Some codecs (notably WMV) return EOF with no frame when
            // asked for duration itself. Decode the last sample instead.
            let end = !self.play_requested && time >= self.duration();
            let target = if end {
                (time - self.frame_duration().unwrap_or(1. / 30.)).max(0.)
            } else {
                time
            };
            self.engine.SetCurrentTime(target)?;
            self.ended = end;
        }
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
        // Play() restores the default rate, including on an automatic resume.
        // Keep it in sync with the current rate even when the user is paused.
        unsafe {
            let previous = self.speed();
            self.engine.SetPlaybackRate(rate)?;
            if let Err(e) = self.engine.SetDefaultPlaybackRate(rate) {
                let _ = self.engine.SetPlaybackRate(previous);
                return Err(e);
            }
        }
        Ok(())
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
    pub fn set_background(&mut self, background: bool) {
        if self.background_interval.is_some() == background {
            return;
        }
        self.background_interval = background.then(|| {
            // Some frame servers stall the audio clock or miss keyframes
            // if nobody drains samples. Allow up to two frame periods,
            // with headroom for the normal Windows timer granularity.
            let period = self.frame_duration().unwrap_or(1. / 60.);
            let delay = (period * 1.75 / self.speed().max(0.5)).clamp(0.008, 0.100);
            Duration::from_secs_f64(delay)
        });
        if !background
            && std::mem::take(&mut self.deferred_frame)
            && let Some(s) = &self.surface
        {
            // A low-rate or ended stream may never signal another frame.
            match s.transfer(&self.engine) {
                Ok(()) => self.frames += 1,
                Err(e) => trace(format_args!("video restore transfer {:?}", e.code())),
            }
        }
        self.next_tick = Instant::now();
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
        if self.pending_seek.is_some()
            || self.seek_until.is_some()
            || self.frames == 0
            || self.playing()
        {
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
                MF_MEDIA_ENGINE_EVENT_ENDED if unsafe { self.engine.IsEnded().as_bool() } => {
                    self.ended = true;
                    self.play_requested = false;
                    self.seek_until = None;
                }
                MF_MEDIA_ENGINE_EVENT_PLAYING if self.play_requested => {
                    self.ended = false;
                }
                MF_MEDIA_ENGINE_EVENT_SEEKED if self.seek_until.is_some() => {
                    self.seek_until = Some(now + Duration::from_millis(450));
                }
                _ => {}
            }
        }
        if self.frames == 0 && now.saturating_duration_since(self.opened) >= Duration::from_secs(15)
        {
            return Err(E_FAIL.into());
        }
        if !dirty && self.deadline().is_none_or(|t| t > now) {
            return Ok(false);
        }
        if self.seek_until.is_some_and(|until| now >= until) {
            self.seek_until = None;
        }
        // A paused Media Engine can wait for TransferVideoFrame before
        // signalling SEEKED. Drain the previous frame before submitting
        // another seek, otherwise the thumb can stop on the wrong image.
        let ready = self.seek_until.is_none() || !unsafe { self.engine.IsSeeking().as_bool() };
        let Some(s) = &self.surface else {
            self.next_tick = now + Duration::from_millis(100);
            return Ok(dirty);
        };
        // The first frame and seeks need a real transfer, even while hidden.
        // During continuous background playback skip the full texture copy.
        let background = self.background_interval.filter(|_| {
            self.frames > 0
                && self.play_requested
                && !self.ended
                && self.seek_until.is_none()
                && self.pending_seek.is_none()
        });
        self.next_tick = now + background.unwrap_or(Duration::from_millis(8));
        unsafe {
            // The projected Result<i64> also accepts S_FALSE, which means no new frame.
            let mut pts = 0;
            let tick = (self.engine.vtable().OnVideoStreamTick)(self.engine.as_raw(), &mut pts);
            if tick == S_OK {
                self.deferred_frame = background.is_some();
                if !self.deferred_frame {
                    s.transfer(&self.engine)?;
                    if self.frames == 0 {
                        trace("video first frame");
                    }
                    self.frames += 1;
                    self.seek_until = None;
                    dirty = true;
                }
            }
        }
        if ready && let Some(time) = self.pending_seek.take() {
            if let Err(e) = self.seek_now(time) {
                trace(format_args!("video seek error {:?}", e.code()));
            }
            dirty = true;
        }
        Ok(dirty)
    }
}
