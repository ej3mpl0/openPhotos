mod actions;
mod crop;
mod input;
mod photo;
mod playback;
pub use crop::Aspect;
pub use photo::{PALETTE, PhotoEditor};
pub use playback::{RATES, Trimmer};

use crate::{
    catalog::{self, Catalog, Item, Scan, Watch},
    common::{Wake, trace},
    files::Recycled,
    geometry::{Point, Rect, Size, View, pt},
    jobs::Queue,
    media::{
        animation::Animation,
        depot::{Depot, Texture},
        export::Output,
        image::{Quality, Region, Request},
        trim::{Previews, Progress},
        video::Player,
    },
    preferences::Preferences,
    render::{Bitmap, Canvas},
    shell::{self, Properties},
    ui::{self, Action, Frame, Layout},
    window,
};
use input::{Drag, TextInput};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};
use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::WINDOWPLACEMENT},
    core::Result,
};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    Home,
    Grid,
    View,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Popup {
    Menu(Point),
    Sort(Point),
    Speed,
    SavingClip,
    SavingPhoto { clipboard: bool, close: bool },
    Help,
    Settings,
    Confirm(Action),
    Rename,
}

struct Undo {
    item: Item,
    shell: Recycled,
    star: bool,
}
struct ZoomMotion {
    from: View,
    to: View,
    started: Instant,
    next: Instant,
}

pub struct App {
    pub hwnd: HWND,
    pub prefs: Preferences,
    pub mode: Mode,
    pub popup: Option<Popup>,
    pub catalog: Catalog,
    pub depot: Depot,
    pub recent: Vec<Item>,
    pub artwork: Option<[Bitmap; 2]>,
    pub video: Option<Player>,
    pub trim: Option<Trimmer>,
    previews: Option<Box<Previews>>,
    pub progress: Option<Arc<Progress>>,
    last_progress: u8,
    deferred_scan: bool,
    pause_on_ready: bool,
    resume_video: bool,
    minimized: bool,
    pub animation: Option<Animation>,
    pub view: View,
    zoom_motion: Option<ZoomMotion>,
    pub compare: Option<Item>,
    pub photo: Option<Box<PhotoEditor>>,
    pub info: bool,
    window_info: Option<bool>,
    pub info_scroll: f32,
    pub metadata: Properties,
    pub scroll: f32,
    pub fullscreen: bool,
    pub slideshow: bool,
    pub controls: bool,
    pub mouse: Point,
    pub focus: Option<Action>,
    pub pressed: Option<Action>,
    pub search: bool,
    pub input: TextInput,
    pub rename: String,
    pub toast: Option<(String, Instant)>,
    pub error: Option<String>,
    pub loading_hint: bool,
    pub show_tip: bool,
    pub scanning: bool,
    pub dirty: bool,
    pub exiting: bool,
    pub watcher: Option<Watch>,
    pub frame: Frame,
    undo: Option<Undo>,
    wake: Wake,
    placement: Option<WINDOWPLACEMENT>,
    scan: Queue<Scan, io::Result<Vec<Item>>>,
    details: Queue<Item, Properties>,
    editing: Option<Receiver<Result<Output>>>,
    generation: u64,
    direction: isize,
    drag: Option<Drag>,
    gesture: (Point, f32),
    wheel_remainder: f32,
    refresh_at: Option<Instant>,
    upgrade_at: Option<Instant>,
    slide_at: Option<Instant>,
    hint_at: Option<Instant>,
    hide_at: Option<Instant>,
    tip_at: Option<Instant>,
    save_at: Option<Instant>,
    awake: bool,
    trim_pending: bool,
    initial_scan: bool,
    ready_logged: bool,
}

fn after(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}

impl App {
    pub fn new(hwnd: HWND, prefs: Preferences) -> Self {
        let wake = Wake::new(hwnd);
        let mut app = Self {
            hwnd,
            prefs,
            mode: Mode::Home,
            popup: None,
            catalog: Catalog::default(),
            depot: Depot::new(wake),
            recent: Vec::new(),
            artwork: None,
            video: None,
            trim: None,
            previews: None,
            progress: None,
            last_progress: 0,
            deferred_scan: false,
            animation: None,
            view: View::default(),
            pause_on_ready: false,
            resume_video: false,
            minimized: false,
            compare: None,
            photo: None,
            zoom_motion: None,
            info: false,
            window_info: None,
            info_scroll: 0.,
            metadata: Vec::new(),
            scroll: 0.,
            fullscreen: false,
            slideshow: false,
            controls: true,
            mouse: pt(-100., -100.),
            focus: None,
            pressed: None,
            search: false,
            input: TextInput::default(),
            rename: String::new(),
            toast: None,
            error: None,
            loading_hint: false,
            show_tip: false,
            scanning: false,
            dirty: true,
            exiting: false,
            watcher: None,
            frame: Frame::default(),
            undo: None,
            wake,
            placement: None,
            scan: Queue::new("folder", 1, wake, catalog::scan),
            details: Queue::new("metadata", 1, wake, shell::properties),
            editing: None,
            generation: 0,
            direction: 1,
            drag: None,
            gesture: (Point::default(), 0.),
            wheel_remainder: 0.,
            refresh_at: None,
            upgrade_at: None,
            slide_at: None,
            hint_at: None,
            hide_at: None,
            tip_at: None,
            save_at: None,
            awake: false,
            trim_pending: false,
            initial_scan: false,
            ready_logged: false,
        };
        app.recent_items();
        if app.prefs.read_only() {
            app.toast("Couldn't read settings. Changes won't be saved.");
        }
        app
    }
    fn recent_items(&mut self) {
        self.recent = self
            .prefs
            .recent
            .iter()
            .map(|path| Item {
                path: path.clone(),
                bytes: 0,
                changed: None,
                video: catalog::VIDEO.contains(&catalog::extension(path).as_str()),
            })
            .collect();
    }
    pub fn has_undo(&self) -> bool {
        self.undo.is_some()
    }
    pub fn label(&self) -> String {
        match self.catalog.current() {
            Some(file) if file.virtual_image() => "Clipboard".into(),
            Some(file) => file.name(),
            None => "OpenPhotos".into(),
        }
    }
    pub fn size_of(&self, item: &Item) -> Option<Size> {
        if item.video {
            self.video.as_ref()?.size()
        } else {
            self.depot.image(item).map(|p| p.original)
        }
    }
    pub fn current_size(&self) -> Option<Size> {
        self.size_of(self.catalog.current()?)
    }
    pub fn in_editor(&self) -> bool {
        self.photo.is_some() || self.trim.is_some()
    }
    pub fn fullscreen_video(&self) -> bool {
        self.fullscreen
            && self.mode == Mode::View
            && !self.in_editor()
            && self.error.is_none()
            && self.catalog.current().is_some_and(|item| item.video)
    }
    pub fn saving(&self) -> bool {
        matches!(
            self.popup,
            Some(Popup::SavingClip | Popup::SavingPhoto { .. })
        )
    }

    pub fn leaving_photo(&self) -> bool {
        self.photo.is_some()
            && matches!(
                self.popup,
                Some(Popup::Confirm(Action::CancelEdit | Action::Close))
            )
    }
    pub fn can_crop(&self) -> bool {
        self.mode == Mode::View
            && !self.in_editor()
            && self.compare.is_none()
            && self.catalog.current().is_some_and(|i| {
                !i.video
                    && self
                        .depot
                        .photos
                        .get(i)
                        .is_some_and(|photo| !photo.animated)
            })
            && self.animation.is_none()
    }
    pub fn can_rotate_save(&self) -> bool {
        self.view.turns != 0
            && self.mode == Mode::View
            && !self.in_editor()
            && self.catalog.current().is_some_and(|i| {
                matches!(
                    i.ext().as_str(),
                    "jpeg" | "jpg" | "jpe" | "png" | "tif" | "tiff" | "bmp"
                )
            })
    }
    pub fn can_compare(&self) -> bool {
        self.mode == Mode::View
            && !self.in_editor()
            && self.catalog.current().is_some_and(|i| !i.video)
            && (0..self.catalog.len())
                .any(|n| n != self.catalog.index && self.catalog.at(n).is_some_and(|i| !i.video))
    }
    fn layout(&self, c: &Canvas) -> Layout {
        Layout::new(self, c.area())
    }
    fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), after(2300)));
        self.dirty = true;
    }
    fn save_later(&mut self) {
        self.save_at = Some(after(700));
    }
    fn save(&mut self) {
        self.save_at = None;
        self.prefs.place = if self.fullscreen {
            self.placement
        } else {
            window::placement(self.hwnd)
        };
        if self.prefs.save().is_err() {
            self.toast("Couldn't save settings");
        }
    }
    fn reveal_controls(&mut self) {
        self.dirty |= !self.controls || self.show_tip;
        self.controls = true;
        self.hide_at = if self.mode == Mode::View && self.fullscreen && !self.in_editor() {
            Some(after(2100))
        } else {
            None
        };
        self.tip_at = self
            .frame
            .at(self.mouse)
            .is_some_and(|h| !h.tip.is_empty())
            .then(|| after(570));
        self.show_tip = false;
    }
    fn hide_controls(&mut self) {
        self.controls = false;
        self.hide_at = None;
        self.show_tip = false;
        self.tip_at = None;
        self.dirty = true;
    }
    fn activity(&mut self) {
        // Keyboard shortcuts and playback events shouldn't wake a hidden video overlay.
        if self.controls || !self.fullscreen_video() {
            self.reveal_controls();
        }
        self.dirty = true;
    }
    fn reset_controls(&mut self) {
        if self.fullscreen_video() {
            self.focus = None;
            self.window_info
                .get_or_insert(std::mem::take(&mut self.info));
            self.toast = None;
            self.hide_controls();
        } else {
            if let Some(info) = self.window_info.take() {
                self.focus = None;
                self.info = info;
                self.metadata();
            }
            self.activity();
        }
    }
    pub fn shutdown(&mut self) {
        self.video = None;
        self.animation = None;
        self.save();
        if self.awake {
            window::power(false);
        }
    }
    pub fn changed(&mut self) {
        if self.watcher.as_ref().is_some_and(|w| !w.reset()) {
            self.watcher = None;
        }
        if self.in_editor() {
            // The encoder writes a staging file in the same folder. Coalesce
            // those notifications while the current item must stay pinned.
            self.deferred_scan = true;
        } else {
            self.refresh_at = Some(after(160));
        }
    }
    fn scan_folder(&mut self) {
        self.refresh_at = None;
        if self.catalog.dir.as_os_str().is_empty() && !self.catalog.collection {
            return;
        }
        self.generation += 1;
        self.scanning = true;
        let collection = self
            .catalog
            .collection
            .then(|| self.prefs.stars.iter().cloned().collect());
        self.scan.replace([Scan {
            dir: self.catalog.dir.clone(),
            id: self.generation,
            collection,
        }]);
    }
    fn title(&self) {
        let title = match self.mode {
            Mode::Home => "OpenPhotos".into(),
            Mode::View => format!("{}  —  OpenPhotos", self.label()),
            Mode::Grid => format!("{}  —  Gallery  —  OpenPhotos", self.catalog.title()),
        };
        window::title(self.hwnd, &title);
    }
    fn reset(&mut self) {
        self.trim = None;
        self.deferred_scan = false;
        self.zoom_motion = None;
        self.artwork = None;
        self.video = None;
        self.animation = None;
        self.error = None;
        self.info_scroll = 0.;
        self.metadata.clear();
        self.view = View::default();
        self.photo = None;
        self.compare = None;
        self.catalog = Catalog::default();
        self.watcher = None;
        self.generation += 1;
        self.initial_scan = false;
        self.scanning = false;
        self.scroll = 0.;
        self.search = false;
        self.popup = None;
        self.slideshow = false;
        self.slide_at = None;
        self.toast = None;
        self.hint_at = None;
        self.refresh_at = None;
        self.upgrade_at = None;
        self.focus = None;
        self.pressed = None;
        self.drag = None;
        self.depot.select(Vec::new(), Vec::new(), 1920);
        self.dirty = true;
    }
    fn home(&mut self) {
        self.reset();
        self.depot.clear();
        self.trim_pending = true;
        self.mode = Mode::Home;
        if self.fullscreen {
            self.set_fullscreen(false);
        }
        self.recent_items();
        self.title();
        self.activity();
    }
    fn favorites(&mut self, c: &Canvas) {
        self.reset();
        self.depot.clear();
        self.catalog.collection = true;
        self.grid(c);
        self.scan_folder();
    }
    pub fn open(&mut self, path: PathBuf) {
        if self.in_editor() {
            self.toast("Save or cancel your edits before opening another file");
            return;
        }
        let path = std::path::absolute(&path).unwrap_or(path);
        if !path.exists() {
            self.toast("This file or folder is no longer available");
            return;
        }
        let folder = path.is_dir();
        let different = if folder {
            path != self.catalog.dir
        } else {
            path.parent() != Some(&self.catalog.dir)
        };
        self.reset();
        if different {
            self.depot.clear();
        }
        self.initial_scan = true;
        self.catalog.dir = if folder {
            path.clone()
        } else {
            path.parent().unwrap_or(&path).into()
        };
        self.watcher = Watch::open(&self.catalog.dir);
        self.scan_folder();
        if folder {
            self.mode = Mode::Grid;
            if self.fullscreen {
                self.set_fullscreen(false);
            }
            self.title();
        } else {
            self.mode = Mode::View;
            self.catalog.items.push(Item::file(path));
            self.catalog.reselect(&self.prefs.stars, None);
            self.activate();
        }
        self.activity();
    }
    fn apply_scan(&mut self, c: &Canvas, items: Vec<Item>) {
        let old = self.catalog.current().cloned();
        let initial = std::mem::take(&mut self.initial_scan);
        self.catalog.items = items;
        let mut select = old.as_ref().map(|i| i.path.clone());
        if let Some(path) = &select
            && !self.catalog.items.iter().any(|i| &i.path == path)
        {
            if let Some(i) = self
                .catalog
                .items
                .iter()
                .find(|f| f.path.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
            {
                select = Some(i.path.clone());
            } else if initial
                && let Some(file) = old.clone()
                && path.exists()
            {
                self.catalog.items.insert(0, file);
            }
        }
        self.catalog.reselect(&self.prefs.stars, select.as_deref());
        if self
            .compare
            .as_ref()
            .is_some_and(|a| !self.catalog.items.contains(a) || Some(a) == self.catalog.current())
        {
            self.compare = None;
        }
        let changed = old.as_ref() != self.catalog.current();
        if changed && !initial && matches!(self.popup, Some(Popup::Confirm(_) | Popup::Rename)) {
            self.popup = None;
            self.toast("The selection has changed");
        }
        if self.mode == Mode::View {
            if self.catalog.len() == 0 {
                self.grid(c);
            } else if changed {
                self.activate();
            } else {
                self.schedule();
            }
        } else {
            self.scroll = self.scroll.min(self.layout(c).grid.max_scroll());
        }
        self.dirty = true;
    }
    fn schedule(&mut self) {
        let mut focus = Vec::new();
        let mut neighbors = Vec::new();
        if self.mode == Mode::View {
            if let Some(i) = self.catalog.current() {
                focus.push(i.clone());
            }
            if let Some(i) = &self.compare {
                focus.push(i.clone());
            }
            for offset in [self.direction, -self.direction, 2 * self.direction] {
                if let Some(i) = self.catalog.at(self.catalog.step(offset))
                    && !i.video
                    && !focus.contains(i)
                    && !neighbors.contains(i)
                {
                    neighbors.push(i.clone());
                }
            }
        }
        let edge = ((window::size(self.hwnd).edge() as f32 * 1.12) as u32).max(1440);
        self.depot.select(focus, neighbors, edge);
    }
    fn metadata(&mut self) {
        self.info_scroll = 0.;
        self.metadata.clear();
        self.details.replace(
            self.catalog
                .current()
                .filter(|_| self.info && self.mode == Mode::View)
                .cloned(),
        );
    }
    fn activate(&mut self) {
        self.zoom_motion = None;
        self.video = None;
        self.pause_on_ready = false;
        self.resume_video = false;
        self.animation = None;
        self.error = None;
        self.loading_hint = false;
        self.hint_at = Some(after(190));
        self.upgrade_at = None;
        self.ready_logged = false;
        self.mode = Mode::View;
        self.search = false;
        self.photo = None;
        if self.compare.is_none() {
            self.view = View::default();
        }
        self.title();
        self.schedule();
        self.metadata();
        let Some(file) = self.catalog.current() else {
            return;
        };
        if file.video {
            self.view.upscale = true;
            self.loading_hint = true;
        }
        self.slide_timer();
        self.reset_controls();
    }
    pub fn needs_player(&self) -> bool {
        self.mode == Mode::View
            && self.video.is_none()
            && self.error.is_none()
            && self.catalog.current().is_some_and(|item| item.video)
    }
    pub fn start_player(&mut self, c: &Canvas) {
        let Some(file) = self.catalog.current() else {
            return;
        };
        match Player::open(
            &file.path,
            c,
            self.wake,
            self.playback_audio(),
            self.prefs.looping && !self.slideshow && self.trim.is_none(),
        ) {
            Ok(v) => self.video = Some(v),
            Err(e) => {
                trace(format_args!("video open error {:?}", e.code()));
                self.video_error();
            }
        }
        self.dirty = true;
    }
    fn video_error(&mut self) {
        self.trim = None;
        if self.popup == Some(Popup::Speed) {
            self.dismiss();
        }
        self.video = None;
        self.error = Some("The file may be damaged or Windows may need a codec.".into());
        self.slide_timer();
        self.reset_controls();
    }
    fn slide_timer(&mut self) {
        self.slide_at =
            if !self.minimized && self.slideshow && self.video.is_none() && !self.needs_player() {
                Some(Instant::now() + Duration::from_secs(self.prefs.interval as u64))
            } else {
                None
            };
    }
    // A video's manual scale and offset belong to the previous viewport.
    // Discard any queued wheel animation too, including on an immediate Esc.
    fn viewport_changed(&mut self) {
        let motion = self.zoom_motion.take();
        if self.catalog.current().is_some_and(|item| item.video) {
            self.view.fit();
        } else if let Some(motion) = motion {
            self.view = motion.to;
        }
    }
    fn set_fullscreen(&mut self, value: bool) {
        if value == self.fullscreen {
            return;
        }
        self.viewport_changed();
        self.fullscreen = value;
        window::fullscreen(self.hwnd, value, &mut self.placement);
        // Changing the client origin sends WM_MOUSEMOVE even for a stationary mouse.
        if self.fullscreen_video()
            && let Some(p) = window::pointer(self.hwnd)
        {
            self.mouse = p;
        }
        self.reset_controls();
    }
    fn grid(&mut self, c: &Canvas) {
        if self.catalog.dir.as_os_str().is_empty() && !self.catalog.collection {
            return;
        }
        self.zoom_motion = None;
        self.mode = Mode::Grid;
        self.set_fullscreen(false);
        self.slideshow = false;
        self.slide_at = None;
        self.video = None;
        self.animation = None;
        self.compare = None;
        self.error = None;
        self.photo = None;
        self.popup = None;
        self.hint_at = None;
        self.upgrade_at = None;
        self.schedule();
        self.title();
        self.reveal(c);
        self.activity();
    }
    fn reveal(&mut self, c: &Canvas) {
        self.scroll = self.layout(c).grid.reveal(self.catalog.index, self.scroll);
        self.dirty = true;
    }
    fn select(&mut self, index: usize) {
        if index >= self.catalog.len() {
            return;
        }
        if self.compare.is_some()
            && self
                .catalog
                .at(index)
                .is_some_and(|i| i.video || Some(i) == self.compare.as_ref())
        {
            self.compare = None;
        }
        if self.mode == Mode::View && self.catalog.index == index {
            return;
        }
        self.toast = None;
        self.direction = if index >= self.catalog.index { 1 } else { -1 };
        self.catalog.index = index;
        self.activate();
    }
    fn step(&mut self, c: &Canvas, delta: isize) {
        let n = self.catalog.len();
        if n < 2 {
            if self.slideshow
                && let Some(v) = &mut self.video
                && v.ended
            {
                let _ = v.toggle();
            }
            return;
        }
        for i in 1..=n {
            let at = self.catalog.step(i as isize * delta);
            if let Some(pin) = &self.compare
                && self.catalog.at(at).is_some_and(|f| f.video || f == pin)
            {
                continue;
            }
            if self.mode == Mode::Grid {
                self.catalog.index = at;
                self.reveal(c);
            } else {
                self.select(at);
            }
            return;
        }
    }
    fn request_detail(&mut self, c: &Canvas) {
        self.upgrade_at = None;
        if self.mode != Mode::View {
            return;
        }
        let layout = self.layout(c);
        let mut requests = Vec::new();
        for (file, area) in [
            (self.catalog.current(), layout.image),
            (self.compare.as_ref(), layout.pinned),
        ] {
            let Some(item) = file else {
                continue;
            };
            let Some(image) = self.depot.photos.get(item) else {
                continue;
            };
            if image.animated
                || image.size == image.original
                || !matches!(image.texture, Texture::Bitmap(_))
                || item.virtual_image()
            {
                continue;
            }
            let (dest, selection) = self.placement(area, image.original, c.dpi);
            let scale = dest.w * c.dpi / image.original.turned(self.view.turns).w as f32;
            if scale * image.original.edge() as f32 > image.size.edge() as f32 * 1.035 {
                let region = Region::visible(
                    area.intersect(selection),
                    dest,
                    image.original,
                    self.view.turns,
                );
                let edge = ((region.size.edge() as f32 * scale * 1.12).ceil() as u32)
                    .min(region.size.edge());
                requests.push(Request {
                    item: item.clone(),
                    quality: Quality::Detail(region, edge),
                });
            }
        }
        self.depot.request_details(requests);
    }
    pub fn minimized(&mut self, c: &Canvas, minimized: bool) {
        if self.minimized == minimized {
            return;
        }
        self.minimized = minimized;
        let background = minimized && !self.pause_when_hidden();
        self.sync_audio();
        if let Some(v) = &mut self.video {
            v.set_background(background);
            trace(format_args!(
                "video minimized={minimized} background={background} position={:.3}",
                v.position()
            ));
        }
        if minimized {
            self.viewport_changed();
            if self.fullscreen_video() && self.popup.is_none() {
                self.focus = None;
                self.hide_controls();
            }
            self.depot.suspend();
            self.upgrade_at = None;
            c.trim();
        } else {
            if std::mem::take(&mut self.resume_video)
                && let Some(v) = &mut self.video
                && !v.playing()
                && !v.ended
                && v.toggle().is_ok()
            {
                trace("video resumed on restore");
            }
            self.schedule();
            self.dirty = true;
        }
        self.slide_timer();
    }
    pub fn resized(&mut self, c: &Canvas) {
        // Windows also sends a final resize event after a move-only drag.
        if self.frame.layout.screen != c.area() {
            self.viewport_changed();
        }
        if self.mode == Mode::Grid {
            self.scroll = self.scroll.min(self.layout(c).grid.max_scroll());
        }
        if self.mode == Mode::View {
            self.upgrade_at = Some(after(130));
        }
        self.dirty = true;
    }
    pub fn device_lost(&mut self) {
        self.artwork = None;
        self.pressed = None;
        self.drag = None;
        if let Some(editor) = &mut self.photo {
            editor.finish_drag();
            editor.cache = Default::default();
        }
        if let Some(trim) = &mut self.trim {
            trim.frames.clear();
            if let Some(v) = &self.video {
                trim.restore_position = Some(v.position());
            }
        }
        self.video = None;
        self.animation = None;
        self.depot.clear();
    }
    pub fn restore(&mut self) {
        if self.mode == Mode::View && self.catalog.current().is_some_and(Item::virtual_image) {
            self.home();
            self.toast("Paste the image from the clipboard again");
        } else if self.in_editor() {
            // Only textures belong to the lost device. Keep strokes, history,
            // crop, selection and the original view until the user finishes.
            self.schedule();
            self.upgrade_at = Some(after(110));
            if self.trim.is_some() {
                self.pause_on_ready = true;
                self.request_previews();
            }
        } else if self.mode == Mode::View {
            let pause = self.pause_on_ready;
            self.activate();
            self.pause_on_ready = pause;
        }
        self.dirty = true;
    }
    pub fn draw(&mut self, c: &Canvas) -> Result<()> {
        self.dirty = false;
        if self.mode == Mode::Home && self.artwork.is_none() && c.area().w >= 670. {
            self.artwork = ui::artwork(c);
        }
        c.begin(ui::BG);
        self.frame = ui::paint(c, self);
        c.finish()?;
        window::hide_cursor(
            self.hwnd,
            self.fullscreen_video() && !self.controls && !self.info && self.popup.is_none(),
        );
        if std::mem::take(&mut self.trim_pending) {
            c.trim();
        }
        self.depot
            .request_thumbs(std::mem::take(&mut self.frame.thumbs));
        if self.info_scroll > self.frame.info_height {
            self.info_scroll = self.frame.info_height;
            self.dirty = true;
        }
        if self.mode == Mode::View
            && !self.ready_logged
            && let Some(item) = self.catalog.current()
            && (self.video.as_ref().and_then(Player::frame).is_some()
                || self.depot.photos.get(item).is_some())
        {
            self.ready_logged = true;
            self.hint_at = None;
            self.prefs.remember(&item.path);
            self.save_later();
            trace("presented");
        }
        Ok(())
    }

    pub fn update(&mut self, c: &Canvas, now: Instant) {
        let due = |t: Option<Instant>| t.is_some_and(|at| at <= now);
        if let Some(motion) = &mut self.zoom_motion
            && motion.next <= now
        {
            let elapsed = now.saturating_duration_since(motion.started).as_secs_f32();
            let t = ((elapsed + 0.009) / 0.101).min(1.);
            self.view = motion.from.between(motion.to, 1. - (1. - t).powi(3));
            self.dirty = true;
            if t >= 1. {
                self.zoom_motion = None;
            } else {
                motion.next = now + Duration::from_millis(12);
            }
        }
        if !self.in_editor() && std::mem::take(&mut self.deferred_scan) {
            self.refresh_at = Some(now);
        }
        if due(self.refresh_at) {
            self.scan_folder();
        }
        if let Some((job, result)) = self.scan.take()
            && self.generation == job.id
        {
            self.scanning = false;
            match result {
                _ if self.in_editor() => self.deferred_scan = true,
                Ok(items) => self.apply_scan(c, items),
                Err(_) => self.toast("Couldn't read this folder"),
            }
        }
        if let Some((item, rows)) = self.details.take()
            && Some(&item) == self.catalog.current()
        {
            self.metadata = rows;
            self.dirty = true;
        }
        if self.depot.update(c) {
            self.dirty = true;
        }
        if std::mem::take(&mut self.depot.needs_detail) && self.upgrade_at.is_none() {
            self.upgrade_at = Some(after(100));
        }
        if self.mode == Mode::View
            && self.animation.is_none()
            && let Some(i) = self.catalog.current()
            && self.depot.photos.get(i).is_some_and(|img| img.animated)
        {
            self.animation = Animation::start(i.path.clone(), self.wake);
        }
        if !self.minimized
            && let Some(animation) = &mut self.animation
        {
            self.dirty |= animation.update(c, now);
        }
        self.advance_video(c, now);
        if self.slideshow
            && self.popup.is_none()
            && !self.minimized
            && self.video.as_ref().is_some_and(|v| v.ended)
        {
            self.step(c, 1);
        }
        let awake =
            !self.minimized && (self.slideshow || self.video.as_ref().is_some_and(Player::playing));
        if self.awake != awake {
            window::power(awake);
            self.awake = awake;
        }
        if due(self.upgrade_at) {
            self.request_detail(c);
        }
        if due(self.hint_at) {
            self.hint_at = None;
            self.loading_hint = true;
            self.dirty = true;
        }
        if due(self.slide_at) {
            self.slide_timer();
            if self.popup.is_none() {
                self.step(c, 1);
            }
        }
        if due(self.hide_at) {
            self.hide_at = None;
            let l = self.layout(c);
            if self.popup.is_none()
                && self.pressed.is_none()
                && self.focus.is_none()
                && self.drag.is_none()
                && !l.top.contains(self.mouse)
                && (self.fullscreen_video() || !l.footer.contains(self.mouse))
                && !l.side.contains(self.mouse)
            {
                self.hide_controls();
            }
        }
        if due(self.tip_at) {
            self.tip_at = None;
            self.show_tip = true;
            if self.frame.at(self.mouse).is_some_and(|h| !h.tip.is_empty()) {
                self.dirty = true;
            }
        }
        if self.toast.as_ref().is_some_and(|(_, t)| *t <= now) {
            self.toast = None;
            self.dirty = true;
        }
        if due(self.save_at) {
            self.save();
        }
        self.finish_edit(crate::clipboard::copy_image);
    }

    pub fn deadline(&self) -> Option<Instant> {
        if self.dirty && !self.minimized {
            return Some(Instant::now());
        }
        [
            self.slide_at,
            self.hide_at,
            self.hint_at,
            self.refresh_at,
            self.upgrade_at,
            self.tip_at,
            self.save_at,
            self.zoom_motion.as_ref().map(|m| m.next),
            self.toast.as_ref().map(|(_, at)| *at),
            self.video.as_ref().and_then(Player::deadline),
            self.animation
                .as_ref()
                .filter(|_| !self.minimized)
                .and_then(|a| a.deadline),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}
