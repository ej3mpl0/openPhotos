//! The composition and its codecs live on a worker, only while editing.
//! Playback keeps its own Media Foundation device and never waits on the encoder.
use super::{
    export::{Output, Temp, same_path, temp_path},
    image::{self, Picture},
};
use crate::{
    catalog::{Item, extension},
    common::{Wake, trace},
    geometry::Size,
    jobs::Queue,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
};
use windows::{
    Foundation::TimeSpan,
    Media::{
        Editing::{MediaClip, MediaComposition, VideoFramePrecision},
        MediaProperties::{MediaEncodingProfile, VideoEncodingQuality},
        Transcoding::MediaTranscoder,
    },
    Storage::{
        StorageFile,
        Streams::{Buffer, DataReader, InputStreamOptions},
    },
    Win32::{
        Foundation::{E_ABORT, E_FAIL, E_INVALIDARG},
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    },
    core::{Error, HSTRING, Result},
};
use windows_collections::IIterable;
use windows_future::AsyncActionProgressHandler;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub start: f64,
    pub end: f64,
    pub duration: f64,
}

impl Range {
    pub fn new(duration: f64) -> Self {
        Self {
            start: 0.,
            end: duration,
            duration,
        }
    }
    pub fn length(self) -> f64 {
        self.end - self.start
    }
    pub fn value(self, edge: Edge) -> f64 {
        match edge {
            Edge::Start => self.start,
            Edge::End => self.end,
        }
    }
    pub fn set(&mut self, edge: Edge, time: f64) -> f64 {
        let minimum = 0.1_f64.min(self.duration);
        match edge {
            Edge::Start => self.start = time.clamp(0., (self.end - minimum).max(0.)),
            Edge::End => {
                self.end = time.clamp((self.start + minimum).min(self.duration), self.duration)
            }
        }
        self.value(edge)
    }
}

struct Runtime;
impl Runtime {
    fn start() -> Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

fn file(path: &Path) -> Result<StorageFile> {
    // StorageFile rejects mixed separators, even for an absolute Win32 path.
    let path = std::path::absolute(path).map_err(|_| Error::from(E_INVALIDARG))?;
    StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()
}

fn ticks(seconds: f64) -> i64 {
    (seconds * 10_000_000.).round() as i64
}

pub struct Progress {
    percent: AtomicU8,
    cancel: AtomicBool,
    notify: OnceLock<mpsc::Sender<EncodeEvent>>,
    wake: Wake,
}

enum EncodeEvent {
    Cancel,
    Finished(Result<()>),
}

impl Progress {
    pub fn new(wake: Wake) -> Arc<Self> {
        Arc::new(Self {
            percent: AtomicU8::new(0),
            cancel: AtomicBool::new(false),
            notify: OnceLock::new(),
            wake,
        })
    }
    pub fn percent(&self) -> u8 {
        self.percent.load(Ordering::Relaxed)
    }
    pub fn cancel(&self) {
        if !self.cancel.swap(true, Ordering::SeqCst)
            && let Some(sender) = self.notify.get()
        {
            let _ = sender.send(EncodeEvent::Cancel);
        }
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

pub struct Clip {
    pub item: Item,
    pub path: PathBuf,
    pub range: Range,
    pub audio: bool,
}

impl Clip {
    pub fn run(self, progress: Arc<Progress>) -> Result<Output> {
        let source = &self.item.path;
        if extension(&self.path) != "mp4"
            || same_path(&self.path, source)
            || !(self.range.start >= 0.
                && self.range.start < self.range.end
                && self.range.end <= self.range.duration
                && self.range.duration.is_finite())
        {
            return Err(E_INVALIDARG.into());
        }
        if progress.cancelled() || Item::file(source.clone()) != self.item {
            return Err(E_ABORT.into());
        }
        let _runtime = Runtime::start()?;
        let tmp = temp_path(&self.path);
        fs::File::create_new(&tmp).map_err(|_| Error::from(E_FAIL))?;
        let tmp = Temp(tmp);
        self.render(&tmp.0, &progress)?;
        if progress.cancelled() || Item::file(source.clone()) != self.item {
            return Err(E_ABORT.into());
        }
        // Only publish a complete file. A failed or cancelled render cannot
        // damage an existing destination chosen in the Save dialog.
        if !fs::metadata(&tmp.0).is_ok_and(|m| m.len() > 0) {
            return Err(E_FAIL.into());
        }
        fs::rename(&tmp.0, &self.path).map_err(|_| Error::from(E_FAIL))?;
        Ok(Output::Saved {
            path: self.path,
            replaced: false,
        })
    }

    fn render(&self, path: &Path, progress: &Arc<Progress>) -> Result<()> {
        let input = file(&self.item.path)?;
        let original = MediaEncodingProfile::CreateFromFileAsync(&input)?.join()?;
        let transcoder = MediaTranscoder::new()?;
        transcoder.SetHardwareAccelerationEnabled(true)?;
        transcoder.SetAlwaysReencode(true)?;
        transcoder.SetTrimStartTime(TimeSpan {
            Duration: ticks(self.range.start),
        })?;
        if self.range.end < self.range.duration {
            transcoder.SetTrimStopTime(TimeSpan {
                Duration: ticks(self.range.end),
            })?;
        }
        let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)?;
        let source = original.Video()?;
        let video = profile.Video()?;
        let (w, h) = (source.Width()?, source.Height()?);
        video.SetWidth(w)?;
        video.SetHeight(h)?;
        let fps = source.FrameRate()?;
        let (n, d) = (fps.Numerator()?, fps.Denominator()?);
        if n > 0 && d > 0 {
            video.FrameRate()?.SetNumerator(n)?;
            video.FrameRate()?.SetDenominator(d)?;
        }
        let rate = if d == 0 || n == 0 {
            30.
        } else {
            n as f64 / d as f64
        };
        let target = (w as f64 * h as f64 * rate * 0.16) as u32;
        video.SetBitrate(source.Bitrate()?.max(target).clamp(800_000, 100_000_000))?;
        if !self.audio || original.Audio().is_err() {
            profile.SetAudio(None)?;
        }
        if progress.cancelled() {
            return Err(E_ABORT.into());
        }
        let output = file(path)?;
        let prepare = || {
            let prepared = transcoder
                .PrepareFileTranscodeAsync(&input, &output, &profile)?
                .join()?;
            if prepared.CanTranscode()? {
                Ok(prepared)
            } else {
                trace(format_args!(
                    "cannot transcode {:?}",
                    prepared.FailureReason()?
                ));
                Err(Error::from(E_FAIL))
            }
        };
        let prepared = prepare().or_else(|err| {
            if progress.cancelled() {
                return Err(Error::from(E_ABORT));
            }
            trace(format_args!(
                "retrying software encoding after {:?}",
                err.code()
            ));
            transcoder.SetHardwareAccelerationEnabled(false)?;
            prepare()
        })?;
        if progress.cancelled() {
            return Err(E_ABORT.into());
        }
        let operation = prepared.TranscodeAsync()?;
        let state = progress.clone();
        let handler = AsyncActionProgressHandler::<f64>::new(move |_, value| {
            let value = (*value).clamp(0., 99.) as u8;
            if state.percent.swap(value, Ordering::Relaxed) != value {
                state.wake.signal();
            }
            Ok(())
        });
        operation.SetProgress(&handler)?;
        let (send, receive) = mpsc::channel();
        let _ = progress.notify.set(send.clone());
        operation.when(move |result| {
            let _ = send.send(EncodeEvent::Finished(result));
        })?;
        // Calling Cancel inside the progress callback can deadlock the Windows
        // encoder. Cancel on this worker and keep the staging file alive until
        // the operation has actually stopped.
        let mut cancelling = progress.cancelled();
        if cancelling {
            let _ = operation.Cancel();
        }
        loop {
            match receive.recv().map_err(|_| Error::from(E_FAIL))? {
                EncodeEvent::Cancel if !cancelling => {
                    cancelling = true;
                    let _ = operation.Cancel();
                }
                EncodeEvent::Cancel => {}
                EncodeEvent::Finished(result) => return result,
            }
        }
    }
}

/// A short, fixed-size strip, independent of the duration and source resolution.
pub const SAMPLES: usize = 14;
pub type Previews = Queue<Item, Result<Vec<Picture>>>;

/// At most one decoder, even when the editor is closed and reopened quickly.
pub fn previews(wake: Wake) -> Box<Previews> {
    Box::new(Queue::new("trim-preview", 1, wake, |item: &Item| {
        sample(&item.path)
    }))
}

fn sample(path: &Path) -> Result<Vec<Picture>> {
    let _runtime = Runtime::start()?;
    match super::video::preview_frames(path) {
        Ok(frames) => return Ok(frames),
        Err(err) => trace(format_args!(
            "using composition thumbnails after {:?}",
            err.code()
        )),
    }
    // Some codecs cannot negotiate reduced RGB32 output with a source reader.
    let clip = MediaClip::CreateFromFileAsync(&file(path)?)?.join()?;
    let properties = clip.GetVideoEncodingProperties()?;
    let size = Size::new(properties.Width()?, properties.Height()?).bounded(160, 160 * 90);
    let composition = MediaComposition::new()?;
    composition.Clips()?.Append(&clip)?;
    let duration = clip.OriginalDuration()?.Duration;
    let times = (0..SAMPLES)
        .map(|i| TimeSpan {
            Duration: duration / (2 * SAMPLES) as i64 * (2 * i + 1) as i64,
        })
        .collect::<Vec<_>>();
    // Let Windows reuse the decoder for the entire strip.
    let streams = composition
        .GetThumbnailsAsync(
            &IIterable::<TimeSpan>::from(times),
            size.w as i32,
            size.h as i32,
            if duration > ticks(120.) {
                VideoFramePrecision::NearestKeyFrame
            } else {
                VideoFramePrecision::NearestFrame
            },
        )?
        .join()?;
    let mut frames = Vec::with_capacity(SAMPLES);
    for i in 0..streams.Size()?.min(SAMPLES as u32) {
        let stream = streams.GetAt(i)?;
        let size = stream.Size()?;
        // Windows may return the same stream for adjacent times on short clips.
        stream.Seek(0)?;
        if size == 0 || size > 1_048_576 {
            return Err(E_FAIL.into());
        }
        let size = size as u32;
        let buffer = stream
            .ReadAsync(&Buffer::Create(size)?, size, InputStreamOptions::None)?
            .join()?;
        let mut bytes = vec![0; buffer.Length()? as usize];
        DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
        frames.push(image::memory(&bytes)?);
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Scratch;
    use windows::Win32::Foundation::HWND;

    #[test]
    fn trim_edges_never_cross() {
        for duration in [0.07, 0.1, 1., 16., 9000.] {
            let mut range = Range::new(duration);
            for edge in [Edge::End, Edge::Start, Edge::End] {
                for position in [-10., 0.01, duration * 0.5, duration + 5.] {
                    range.set(edge, position);
                    assert!(range.start >= 0. && range.end <= duration);
                    assert!(range.length() + 1e-8 >= duration.min(0.1));
                }
            }
        }
    }

    #[test]
    fn cancelled_and_stale_exports_preserve_both_files() {
        let dir = Scratch::new();
        let input = dir.path("original.mp4");
        let output = dir.path("copy.mp4");
        fs::write(&input, b"source").unwrap();
        fs::write(&output, b"destination").unwrap();
        let item = Item::file(input.clone());
        let job = |path| Clip {
            item: item.clone(),
            path,
            range: Range::new(1.),
            audio: true,
        };
        let progress = || Progress::new(Wake::new(HWND::default()));
        assert_eq!(
            job(input.clone()).run(progress()).err().unwrap().code(),
            E_INVALIDARG
        );
        let cancelled = progress();
        cancelled.cancel();
        assert!(job(output.clone()).run(cancelled).is_err());
        fs::write(&input, b"changed").unwrap();
        assert_eq!(
            job(output.clone()).run(progress()).err().unwrap().code(),
            E_ABORT
        );
        assert_eq!(fs::read(input).unwrap(), b"changed");
        assert_eq!(fs::read(output).unwrap(), b"destination");
    }

    #[test]
    #[ignore = "Requires tools/test-media.ps1 and Windows media codecs"]
    fn interrupted_transcode_leaves_no_partial_file() {
        let dir = Scratch::new();
        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-media/02_video.mp4");
        let output = dir.path("existing.mp4");
        fs::write(&output, b"existing").unwrap();
        let clip = Clip {
            item: Item::file(input),
            path: output.clone(),
            range: Range::new(4.),
            audio: true,
        };
        let progress = Progress::new(Wake::new(HWND::default()));
        let worker = {
            let progress = progress.clone();
            std::thread::spawn(move || clip.run(progress))
        };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
        // A short clip can send its first progress notification at completion.
        // Wait for the live operation itself before simulating a click on Cancel.
        while progress.notify.get().is_none()
            && !worker.is_finished()
            && std::time::Instant::now() < until
        {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        progress.cancel();
        assert!(worker.join().unwrap().is_err());
        assert!(progress.notify.get().is_some(), "the encoder never started");
        assert_eq!(fs::read(&output).unwrap(), b"existing");
        assert_eq!(fs::read_dir(output.parent().unwrap()).unwrap().count(), 1);
    }

    // The test clips use red, green and blue sections or just the middle
    // green section. On the rotated phone clip a yellow stripe is at the bottom.
    fn verify_strip(frames: &[Picture], portrait: bool, green_only: bool) {
        assert_eq!(frames.len(), SAMPLES);
        for (i, frame) in frames.iter().enumerate() {
            let image::Content::Pixels(pixels) = &frame.content else {
                panic!()
            };
            let (w, h) = (frame.size.w as usize, frame.size.h as usize);
            assert_eq!(h > w, portrait);
            let pixel = |x, y| {
                let at = 4 * (y * w + x);
                &pixels[at..at + 4]
            };
            let color = match i {
                _ if green_only => [0, 255, 0, 255],
                0..=4 => [0, 0, 255, 255],
                5..=8 => [0, 255, 0, 255],
                _ => [255, 0, 0, 255],
            };
            let center = pixel(w / 2, h / 2);
            assert!(
                center
                    .iter()
                    .zip(color)
                    .all(|(&c, ref_c)| c.abs_diff(ref_c) < 60),
                "preview {i} time {center:?}"
            );
            if portrait {
                let bottom = pixel(w / 2, h * 95 / 100);
                assert!(
                    bottom[2] > 180 && bottom[1] > 180,
                    "preview {i} rotation {bottom:?}"
                );
            }
        }
    }

    #[test]
    #[ignore = "Requires tools/test-media.ps1 and Windows media codecs"]
    fn thumbnails_span_short_long_and_high_frame_rate_recordings() {
        let _runtime = Runtime::start().unwrap();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-media");
        for (name, green_only) in [
            ("09_short.mp4", true),
            ("10_long.mp4", false),
            ("11_fast.mp4", false),
        ] {
            let frames = crate::media::video::preview_frames(&dir.join(name)).unwrap();
            verify_strip(&frames, false, green_only);
        }
    }

    #[test]
    #[ignore = "Requires tools/test-media.ps1 and Windows media codecs"]
    fn cut_between_keyframes_preserves_phone_orientation() {
        let _runtime = Runtime::start().unwrap();
        let dir = Scratch::new();
        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-media/08_portrait.mp4");
        let output = dir.path("green.mp4");
        verify_strip(&sample(&input).unwrap(), true, false);
        let clip = Clip {
            item: Item::file(input),
            path: output.clone(),
            range: Range {
                start: 1.15,
                end: 1.85,
                duration: 3.,
            },
            audio: false,
        };
        clip.run(Progress::new(Wake::new(HWND::default()))).unwrap();
        verify_strip(&sample(&output).unwrap(), true, true);
    }

    #[test]
    #[ignore = "Requires tools/test-media.ps1 and Windows media codecs"]
    fn native_trim_exports_and_preview() {
        let _runtime = Runtime::start().unwrap();
        let dir = Scratch::new();
        for (name, w, h, audio) in [
            ("02_video.mp4", 1280, 720, true),
            ("04_vertical.mp4", 720, 1280, false),
            ("05_video.wmv", 960, 540, false),
        ] {
            let input = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/test-media")
                .join(name);
            let output = dir.path(&format!("tramo ñ {name}.mp4"));
            let started = std::time::Instant::now();
            let frames = sample(&input).unwrap();
            assert_eq!(frames.len(), SAMPLES);
            for picture in &frames {
                assert!(picture.size.area() > 0);
                assert_eq!(picture.size.w > picture.size.h, w > h);
            }
            eprintln!("{name} thumbnails took {:?}", started.elapsed());
            let job = Clip {
                item: Item::file(input),
                path: output.clone(),
                range: Range {
                    start: 0.73,
                    end: 2.98,
                    duration: 4.,
                },
                audio: name != "04_vertical.mp4",
            };
            let progress = Progress::new(Wake::new(HWND::default()));
            let started = std::time::Instant::now();
            job.run(progress.clone()).unwrap();
            eprintln!("{name} encoding took {:?}", started.elapsed());
            let clip = MediaClip::CreateFromFileAsync(&file(&output).unwrap())
                .unwrap()
                .join()
                .unwrap();
            let properties = clip.GetVideoEncodingProperties().unwrap();
            let duration = clip.OriginalDuration().unwrap().Duration as f64 / 1e7;
            eprintln!("{name} -> {duration}s, progress {}%", progress.percent());
            assert!((duration - 2.25).abs() < 0.12, "{name}: {duration}s");
            assert_eq!(
                (properties.Width().unwrap(), properties.Height().unwrap()),
                (w, h)
            );
            assert_eq!(
                clip.EmbeddedAudioTracks().unwrap().Size().unwrap() > 0,
                audio
            );
        }
    }
}
