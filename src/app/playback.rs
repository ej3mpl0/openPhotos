use super::*;
use crate::{
    media::{
        depot::Image,
        export::same_path,
        trim::{self, Clip, Edge, Range},
        video::Audio,
    },
    shell::Pick,
};

pub const RATES: [u16; 7] = [50, 75, 100, 125, 150, 175, 200];

pub struct Trimmer {
    pub range: Range,
    pub audio: bool,
    pub has_audio: bool,
    pub frames: Vec<Image>,
    pub(super) restore_position: Option<f64>,
    original_view: View,
    original_position: f64,
    original_speed: f64,
    resume: bool,
}

impl Trimmer {
    fn new(v: &Player, view: View) -> Self {
        let has_audio = v.has_audio();
        Self {
            range: Range::new(v.duration()),
            audio: has_audio,
            has_audio,
            frames: Vec::with_capacity(trim::SAMPLES),
            restore_position: None,
            original_view: view,
            original_position: v.position(),
            original_speed: v.speed(),
            resume: v.playing(),
        }
    }

    pub fn modified(&self) -> bool {
        self.range.start > 0.
            || self.range.end < self.range.duration
            || self.audio != self.has_audio
    }
}

impl App {
    pub(super) fn pause_when_hidden(&self) -> bool {
        // A trim preview must stop at its selection boundary.
        self.prefs.pause_on_minimize || self.trim.is_some()
    }

    pub(super) fn playback_audio(&self) -> Audio {
        // Don't change the user's mute/volume preferences for a temporary
        // pause. A stream can start making sound before its first frame.
        let mut audio = self.prefs.audio;
        audio.muted |= self.pause_on_ready
            || (self.minimized && self.pause_when_hidden())
            || self.trim.as_ref().is_some_and(|t| !t.audio);
        audio
    }

    pub(super) fn sync_audio(&self) {
        if let Some(v) = &self.video {
            v.audio(self.playback_audio());
        }
    }

    // Shared by the main loop and the native move/size loop. Defer file
    // navigation (including slideshow transitions) to the main loop.
    pub fn advance_video(&mut self, c: &Canvas, now: Instant) {
        let pause = self.minimized && self.pause_when_hidden();
        if let Some(v) = &mut self.video {
            match v.update(c, now) {
                Ok(changed) => self.dirty |= changed,
                Err(e) => {
                    trace(format_args!("video decode error {:?}", e.code()));
                    self.video_error();
                    return;
                }
            }
            if (self.pause_on_ready || pause)
                && v.frame().is_some()
                && v.playing()
                && v.toggle().is_ok()
            {
                if std::mem::take(&mut self.pause_on_ready) {
                    trace("paused at first frame");
                    if let Some(at) = self.trim.as_mut().and_then(|t| t.restore_position.take()) {
                        let _ = v.seek(at);
                    }
                    self.sync_audio();
                } else {
                    trace("video paused on minimize");
                    self.resume_video = true;
                }
                self.dirty = true;
            }
        }
        self.update_trim(c);
    }

    pub fn can_trim(&self) -> bool {
        self.mode == Mode::View
            && !self.in_editor()
            && self
                .video
                .as_ref()
                .is_some_and(|v| v.duration() > 0. && v.frame().is_some())
    }

    pub(super) fn start_trim(&mut self) {
        if !self.can_trim() || self.editing.is_some() {
            return;
        }
        let Some(v) = &mut self.video else {
            return;
        };
        let trim = Trimmer::new(v, self.view);
        if trim.resume && v.toggle().is_err() {
            self.toast("Couldn't pause this video");
            return;
        }
        v.set_loop(false);
        let _ = v.set_speed(1.);
        self.trim = Some(trim);
        self.request_previews();
        self.view = View::default();
        self.resume_video = false;
        self.slideshow = false;
        self.slide_timer();
        self.toast = None;
        self.hide_at = None;
        self.focus = None;
    }

    pub(super) fn leave_trim(&mut self) {
        if let Some(trim) = self.trim.take() {
            self.view = trim.original_view;
            if let Some(v) = &mut self.video {
                v.set_loop(self.prefs.looping);
                let _ = v.set_speed(trim.original_speed);
                let _ = v.seek(trim.original_position);
                if trim.resume != v.playing() {
                    let _ = v.toggle();
                }
            }
            self.sync_audio();
        }
        self.focus = None;
        self.activity();
    }

    pub(super) fn request_previews(&mut self) {
        if let Some(item) = self.catalog.current() {
            self.previews
                .get_or_insert_with(|| trim::previews(self.wake))
                .replace([item.clone()]);
        }
    }

    pub(super) fn update_trim(&mut self, canvas: &Canvas) {
        if let Some(progress) = &self.progress {
            let percent = progress.percent();
            self.dirty |= percent != self.last_progress;
            self.last_progress = percent;
        }
        if let Some((item, result)) = self.previews.as_ref().and_then(|queue| queue.take())
            && (self.trim.is_none() || Some(&item) == self.catalog.current())
        {
            self.previews = None;
            if let Some(trim) = &mut self.trim {
                match result {
                    Ok(frames) => {
                        trim.frames = frames
                            .into_iter()
                            .filter_map(|pic| Image::upload(canvas, pic).ok())
                            .collect();
                        self.dirty = true;
                    }
                    Err(err) => trace(format_args!("trim preview unavailable {:?}", err.code())),
                }
            }
        }
        let (Some(trim), Some(v)) = (&mut self.trim, &mut self.video) else {
            return;
        };
        if v.playing() && v.position() >= trim.range.end {
            let _ = v.toggle();
            let _ = v.seek(trim.range.end);
            self.dirty = true;
        }
    }

    pub(super) fn play(&mut self) {
        let Some(v) = &mut self.video else { return };
        if !v.playing()
            && let Some(trim) = &self.trim
        {
            let t = v.position();
            if v.ended || t < trim.range.start || t >= trim.range.end - 0.01 {
                let _ = v.seek(trim.range.start);
            }
        }
        if v.toggle().is_err() {
            self.toast("Couldn't change playback");
        } else {
            trace(format_args!(
                "playing={} position={:.2}",
                v.playing(),
                v.position()
            ));
        }
    }

    pub(super) fn seek_by(&mut self, seconds: f64) {
        if let Some(v) = &mut self.video {
            let time = (v.position() + seconds).clamp(0., v.duration());
            let _ = v.seek(time);
            trace(format_args!("seek {time:.2}"));
        }
    }

    pub(super) fn trim_to(&mut self, edge: Edge, time: f64) {
        if let (Some(trim), Some(v)) = (&mut self.trim, &mut self.video) {
            if v.playing() {
                let _ = v.toggle();
            }
            let target = trim.range.set(edge, time);
            let _ = v.seek(target);
        }
    }

    pub(super) fn trim_action(&mut self, action: Action) {
        let (Some(trim), Some(v)) = (&mut self.trim, &mut self.video) else {
            return;
        };
        match action {
            Action::MarkEdge(edge) => {
                let time = v.position();
                self.trim_to(edge, time);
            }
            Action::Nudge(edge, direction) => {
                let time = trim.range.value(edge) + direction as f64 * 0.1;
                self.trim_to(edge, time);
            }
            Action::ResetTrim => {
                trim.range = Range::new(v.duration());
                trim.audio = trim.has_audio;
                if v.playing() {
                    let _ = v.toggle();
                }
                let _ = v.seek(0.);
                self.sync_audio();
            }
            Action::KeepAudio if trim.has_audio => {
                trim.audio = !trim.audio;
                self.sync_audio();
            }
            _ => {}
        }
    }

    pub(super) fn save_clip(&mut self) {
        let (Some(trim), Some(v), Some(item)) =
            (&self.trim, &mut self.video, self.catalog.current())
        else {
            return;
        };
        if self.editing.is_some() {
            return;
        }
        if !trim.modified() {
            self.toast("Drag an end of the timeline to trim your clip");
            return;
        }
        if v.playing() {
            let _ = v.toggle();
        }
        let name = item.path.file_stem().unwrap_or_default().to_string_lossy();
        let suggested = format!("{name} - clip.mp4");
        let path = match shell::picker(self.hwnd, Pick::SaveVideo(&suggested)) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(_) => {
                self.toast("Couldn't open the file dialog");
                return;
            }
        };
        self.export_clip(path);
    }

    pub(crate) fn export_clip(&mut self, path: PathBuf) {
        let (Some(trim), Some(item)) = (&self.trim, self.catalog.current()) else {
            return;
        };
        if same_path(&path, &item.path) {
            self.toast("Choose a different name to keep the original");
            return;
        }
        let clip = Clip {
            item: item.clone(),
            path,
            range: trim.range,
            audio: trim.audio,
        };
        let progress = Progress::new(self.wake);
        self.progress = Some(progress.clone());
        self.last_progress = 0;
        self.popup(Popup::SavingClip);
        self.start_export(move || clip.run(progress));
    }
}
