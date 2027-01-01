use super::*;
use crate::{
    clipboard::{self, Pasted},
    common::Apartment,
    files,
    media::{
        depot::Image,
        export::{Edit, Source, Target, same_path},
    },
    shell::Pick,
};
use std::sync::mpsc::{self, TryRecvError};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        System::Com::COINIT_MULTITHREADED,
    },
    core::Error,
};

impl App {
    pub(super) fn dismiss(&mut self) {
        self.popup = None;
        self.focus = None;
        self.input = TextInput::default();
        self.dirty = true;
    }
    pub(super) fn popup(&mut self, popup: Popup) {
        if let Some(editor) = &mut self.photo {
            editor.finish_drag();
        }
        self.popup = Some(popup);
        self.focus = None;
        self.search = false;
        self.drag = None;
        self.pressed = None;
        self.show_tip = false;
        self.toast = None;
        self.dirty = true;
    }
    fn pick(&mut self, kind: Pick) {
        match shell::picker(self.hwnd, kind) {
            Ok(Some(path)) => self.open(path),
            Ok(None) => {}
            Err(_) => self.toast("Couldn't open the file dialog"),
        }
    }
    fn paste(&mut self, c: &Canvas) {
        match clipboard::paste(self.hwnd) {
            Ok(Pasted::File(path)) => self.open(path),
            Ok(Pasted::Image(pic)) => {
                let Ok(image) = Image::upload(c, pic) else {
                    self.toast("Couldn't display the image");
                    return;
                };
                self.reset();
                let item = Item {
                    path: PathBuf::new(),
                    video: false,
                    bytes: 0,
                    changed: None,
                };
                self.catalog.items.push(item.clone());
                self.catalog.reselect(&self.prefs.stars, None);
                self.depot.clear();
                self.activate();
                self.depot.insert(item, image);
            }
            Err(_) => self.toast("Copy an image or file before pasting here"),
        }
    }

    fn source(&self, c: &Canvas, item: &Item) -> Result<Source> {
        let pixels = |b| {
            let (size, data) = c.read(b)?;
            Ok(Source::Pixels(size, data))
        };
        if let Some(video) = &self.video {
            return pixels(video.frame().ok_or_else(|| Error::from(E_FAIL))?);
        }
        if let Some(frame) = self.animation.as_ref().and_then(|a| a.image.as_ref()) {
            return pixels(frame);
        }
        let image = self
            .depot
            .photos
            .get(item)
            .ok_or_else(|| Error::from(E_FAIL))?;
        match &image.texture {
            Texture::Svg(doc) => pixels(&c.rasterize(doc, image.original)?),
            Texture::Bitmap(b)
                if item.virtual_image()
                    || image.animated
                    || item.ext() == "webp" && image.size == image.original =>
            {
                pixels(b)
            }
            _ => Ok(Source::File(item.clone())),
        }
    }
    fn edit(&mut self, c: &Canvas, action: Action) {
        if self.editing.is_some() {
            self.toast("Wait for the current operation to finish");
            return;
        }
        if self.mode != Mode::View {
            return;
        }
        let Some(item) = self.catalog.current().cloned() else {
            return;
        };
        let target = match action {
            Action::Save if self.can_rotate_save() => Target::Replace(item.clone()),
            Action::Copy => Target::Clipboard,
            Action::Export => {
                let name = item
                    .path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Image");
                let suggested = format!("{name} - copy.png");
                let path = match shell::picker(self.hwnd, Pick::Save(&suggested)) {
                    Ok(Some(path)) => path,
                    Ok(None) => return self.dismiss(),
                    Err(_) => {
                        self.dismiss();
                        self.toast("Couldn't open the file dialog");
                        return;
                    }
                };
                Target::Copy(path)
            }
            _ => return,
        };
        self.export_image(c, target);
    }

    pub(crate) fn export_image(&mut self, c: &Canvas, target: Target) {
        let leaving = self.leaving_photo();
        let close = self.popup == Some(Popup::Confirm(Action::Close));
        if leaving {
            self.dismiss();
        }
        let Some(item) = self.catalog.current() else {
            return;
        };
        if matches!(&target, Target::Copy(path) if same_path(path, &item.path)) {
            self.toast("Choose a different name to keep the original");
            return;
        }
        let Ok(source) = self.source(c, item) else {
            self.toast("The image isn't ready yet");
            return;
        };
        let job = Edit {
            source,
            target,
            turns: self.view.turns,
            crop: self
                .photo
                .as_ref()
                .and_then(|editor| editor.state.selection()),
            drawing: self
                .photo
                .as_ref()
                .map(|editor| editor.state.drawing.clone())
                .unwrap_or_default(),
        };
        let clipboard = matches!(job.target, Target::Clipboard);
        if self.photo.is_some() && (leaving || !clipboard) {
            // Block further edits until the requested save or copy succeeds.
            // A regular Ctrl+C stays non-modal so the user can keep drawing.
            self.popup(Popup::SavingPhoto { clipboard, close });
        } else {
            self.toast(if clipboard { "Copying…" } else { "Saving…" });
        }
        self.start_export(move || {
            let _apartment = Apartment::init(COINIT_MULTITHREADED)?;
            job.run()
        });
    }

    pub(super) fn start_export(&mut self, work: impl FnOnce() -> Result<Output> + Send + 'static) {
        let wake = self.wake;
        let (send, recv) = mpsc::channel();
        self.editing = Some(recv);
        if std::thread::Builder::new()
            .name("export".into())
            .spawn(move || {
                let _ = send.send(work());
                wake.signal();
            })
            .is_err()
        {
            self.editing = None;
            self.progress = None;
            self.dismiss();
            self.toast("Couldn't start the export");
        }
    }

    pub(crate) fn finish_edit(&mut self, publish: impl FnOnce(HWND, &[u8], &[u8]) -> Result<()>) {
        let Some(job) = &self.editing else {
            return;
        };
        let result = match job.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err(E_FAIL.into()),
            Err(TryRecvError::Empty) => return,
        };
        self.editing = None;
        let progress = self.progress.take();
        let photo_save = matches!(self.popup, Some(Popup::SavingPhoto { .. }));
        let close = matches!(self.popup, Some(Popup::SavingPhoto { close: true, .. }));
        if self.saving() {
            self.dismiss();
        }
        match result {
            Ok(Output::Saved { path, .. }) if progress.is_some() => {
                self.trim = None;
                self.open(path);
                self.pause_on_ready = true;
                self.toast("Clip saved");
            }
            Ok(Output::Saved { path, .. }) if photo_save => {
                if close {
                    self.exiting = true;
                } else {
                    self.photo = None;
                    self.open(path);
                    self.toast("Edited copy saved");
                }
            }
            Ok(Output::Clipboard { png, dib }) => {
                if publish(self.hwnd, &png, &dib).is_ok() {
                    if close {
                        self.exiting = true;
                    } else {
                        if photo_save {
                            self.leave_editor();
                        }
                        self.toast("Image copied to clipboard");
                    }
                } else {
                    self.toast("The clipboard is busy");
                }
            }
            Ok(Output::Saved { path, replaced }) => {
                if replaced {
                    if self.catalog.current().is_some_and(|i| i.path == path) {
                        self.view = View::default();
                        self.open(path);
                    }
                    self.toast("Rotation saved");
                } else {
                    self.toast(format!("Copy saved  ·  {}", catalog::name(&path)));
                }
            }
            Err(err) => {
                trace(format_args!("export error {:?}", err.code()));
                self.toast(if progress.as_ref().is_some_and(|p| p.cancelled()) {
                    "Export cancelled"
                } else if progress.is_some() {
                    "Couldn't save the clip. Check the codec and free disk space."
                } else {
                    "Couldn't finish the operation. The original is unchanged."
                });
            }
        }
    }

    pub(super) fn confirm(&mut self, c: &Canvas) {
        let Some(popup) = self.popup else {
            return;
        };
        if let Popup::Confirm(Action::CancelEdit | Action::Close) = popup {
            self.dismiss();
            if popup == Popup::Confirm(Action::Close) {
                self.exiting = true;
            } else {
                self.leave_editor();
            }
            return;
        }
        if popup == Popup::Confirm(Action::Defaults) {
            self.dismiss();
            if crate::associations::default_apps(self.hwnd).is_err() {
                self.toast("Couldn't open Windows Settings");
            }
            return;
        }
        let Some(item) = self
            .catalog
            .current()
            .cloned()
            .filter(|i| !i.virtual_image())
        else {
            if popup == Popup::Confirm(Action::Forget) {
                self.clear_history();
            }
            self.dismiss();
            return;
        };
        if !matches!(popup, Popup::Rename | Popup::Confirm(_)) {
            return;
        }
        if Item::file(item.path.clone()) != item {
            self.dismiss();
            self.scan_folder();
            self.toast("The file has changed. Check your selection.");
            return;
        }
        match popup {
            Popup::Rename => {
                self.video = None;
                self.animation = None;
                match files::rename(&item.path, &self.rename) {
                    Ok(new) => {
                        self.dismiss();
                        self.prefs.renamed(&item.path, &new);
                        self.save_later();
                        let grid = self.mode == Mode::Grid;
                        self.open(new);
                        if grid {
                            self.grid(c);
                        }
                        self.toast("File renamed");
                    }
                    Err(e) => {
                        if self.mode == Mode::View {
                            self.activate();
                        }
                        self.toast(if e.code() == E_INVALIDARG {
                            "Invalid file name"
                        } else {
                            "That name is taken or the file is in use"
                        });
                    }
                }
            }
            Popup::Confirm(Action::Trash) => {
                self.dismiss();
                self.video = None;
                self.animation = None;
                match files::recycle(self.hwnd, &item.path) {
                    Ok(shell) => {
                        let star = self.prefs.stars.remove(&item.path);
                        self.prefs.recent.retain(|p| p != &item.path);
                        self.undo = Some(Undo {
                            item: item.clone(),
                            star,
                            shell,
                        });
                        self.catalog.items.retain(|i| i != &item);
                        self.catalog.reselect(&self.prefs.stars, None);
                        if self.compare.as_ref() == self.catalog.current() {
                            self.compare = None;
                        }
                        if self.mode == Mode::View && self.catalog.len() > 0 {
                            self.activate();
                        } else {
                            self.grid(c);
                        }
                        self.scan_folder();
                        self.save_later();
                        self.toast("Moved to the Recycle Bin    ·    Ctrl+Z to restore");
                    }
                    Err(e) => {
                        trace(format_args!("recycle error {:?}", e.code()));
                        if self.mode == Mode::View {
                            self.activate();
                        }
                        self.toast("Couldn't move this file to the Recycle Bin");
                    }
                }
            }
            Popup::Confirm(Action::Wallpaper) => {
                self.dismiss();
                self.toast(if shell::wallpaper(&item.path).is_ok() {
                    "Desktop background updated"
                } else {
                    "Couldn't set the desktop background"
                });
            }
            Popup::Confirm(Action::Save) => {
                self.dismiss();
                self.edit(c, Action::Save);
            }
            Popup::Confirm(Action::Forget) => {
                self.dismiss();
                self.clear_history();
            }
            _ => {}
        }
    }
    fn clear_history(&mut self) {
        self.prefs.recent.clear();
        self.recent.clear();
        self.save_later();
    }
    fn undo(&mut self) {
        let Some(undo) = self.undo.take() else {
            self.toast("No files to restore");
            return;
        };
        if let Err(e) = undo.shell.restore(self.hwnd, &undo.item.path) {
            trace(format_args!("restore error {:?}", e.code()));
            self.undo = Some(undo);
            self.toast("Couldn't restore the file. Check for a name conflict.");
            return;
        }
        if undo.star {
            self.prefs.stars.insert(undo.item.path.clone());
        }
        if undo.item.path.exists() {
            self.open(undo.item.path);
        } else {
            self.refresh_at = Some(after(300));
        }
        self.toast("File restored");
    }
    pub(super) fn zoom(&mut self, c: &Canvas, p: Point, factor: f32, smooth: bool) {
        if self.cropping() || self.trim.is_some() || self.mode != Mode::View {
            return;
        }
        let l = self.layout(c);
        let pin = l.pinned.contains(p);
        let area = if pin { l.pinned } else { l.image };
        let item = if pin {
            self.compare.as_ref()
        } else {
            self.catalog.current()
        };
        let Some(size) = item.and_then(|i| self.size_of(i)) else {
            return;
        };
        let size = self.photo.as_ref().map_or(size, |e| e.view_size());
        let mut to = self.zoom_motion.take().map_or(self.view, |m| m.to);
        let scale = to.scale(area, size, c.dpi);
        let p = if area.contains(p) { p } else { area.center() };
        to.zoom_at(
            area,
            size,
            c.dpi,
            p,
            if factor == 0. { 1. } else { scale * factor },
        );
        if smooth && window::motion_enabled() {
            let from = View {
                zoom: Some(self.view.scale(area, size, c.dpi)),
                ..self.view
            };
            let now = Instant::now();
            self.zoom_motion = Some(ZoomMotion {
                from,
                to,
                started: now,
                next: now,
            });
        } else {
            self.view = to;
        }
        self.upgrade_at = Some(after(130));
        self.dirty = true;
    }
    pub(super) fn volume(&mut self, vol: i32) {
        let audio = &mut self.prefs.audio;
        audio.volume = vol.clamp(0, 100) as u8;
        audio.muted = audio.volume == 0;
        self.sync_audio();
        self.dirty = true;
        self.save_later();
    }
    pub(super) fn filter(&mut self, c: &Canvas) {
        self.catalog.rebuild(&self.prefs.stars);
        self.scroll = 0.;
        if self.mode == Mode::Grid {
            self.reveal(c);
        }
    }
    fn slideshow(&mut self) {
        if self.mode == Mode::Home
            || self.catalog.len() == 0
            || self.catalog.current().is_some_and(Item::virtual_image)
        {
            return;
        }
        let start = !self.slideshow;
        if self.mode == Mode::Grid {
            self.activate();
        }
        self.slideshow = start;
        self.compare = None;
        if let Some(v) = &mut self.video {
            v.set_loop(!start && self.prefs.looping);
            if start && !v.playing() {
                let _ = v.toggle();
            }
        }
        self.slide_timer();
        let msg = if start {
            format!("Slideshow  ·  {} s between photos", self.prefs.interval)
        } else {
            "Slideshow stopped".into()
        };
        self.toast(msg);
    }

    pub(super) fn action(&mut self, c: &Canvas, a: Action) {
        use Action::*;
        self.activity();
        if !matches!(a, Zoom(_))
            && let Some(motion) = self.zoom_motion.take()
        {
            self.view = motion.to;
        }
        if matches!(
            self.popup,
            Some(Popup::Menu(_) | Popup::Sort(_) | Popup::Speed)
        ) {
            self.dismiss();
        }
        if a != Search {
            self.search = false;
        }
        let current = self.catalog.current().cloned();
        let local = current.as_ref().filter(|i| !i.virtual_image());
        match a {
            Dismiss => self.dismiss(),
            Confirm => self.confirm(c),
            CancelEdit if self.editing.is_some() => {
                self.toast("Wait for the current operation to finish");
            }
            CancelEdit => {
                if self.unsaved_edits() {
                    self.popup(Popup::Confirm(CancelEdit));
                } else {
                    self.leave_editor();
                }
            }
            StopExport => {
                if let Some(progress) = &self.progress {
                    progress.cancel();
                }
            }
            Close => self.close(),
            Minimize => window::minimize(self.hwnd),
            Maximize => window::maximize(self.hwnd),
            Home => self.home(),
            Favorites => self.favorites(c),
            Open => self.pick(Pick::File),
            Folder => self.pick(Pick::Folder),
            Recent(i) => {
                if let Some(file) = self.recent.get(i) {
                    self.open(file.path.clone());
                }
            }
            Paste => self.paste(c),
            More | Sort => {
                let b = self.frame.target(a).unwrap_or_default();
                let p = pt(b.cx(), b.bottom() + 6.);
                self.popup(if a == More {
                    Popup::Menu(p)
                } else {
                    Popup::Sort(p)
                });
            }
            Settings => self.popup(Popup::Settings),
            Privacy => {
                if shell::privacy_policy(self.hwnd).is_err() {
                    self.toast("Couldn't open the privacy policy in your browser");
                }
            }
            Defaults if crate::associations::packaged() => {
                self.dismiss();
                if crate::associations::default_apps(self.hwnd).is_err() {
                    self.toast("Couldn't open Windows Settings");
                }
            }
            Defaults => self.popup(Popup::Confirm(Defaults)),
            Help => self.popup(Popup::Help),
            History => {
                self.prefs.history = !self.prefs.history;
                if !self.prefs.history {
                    self.clear_history();
                }
                self.save_later();
            }
            Forget => self.popup(Popup::Confirm(Forget)),
            Wheel => {
                self.prefs.wheel_navigation = !self.prefs.wheel_navigation;
                self.save_later();
            }
            PauseOnMinimize => {
                self.prefs.pause_on_minimize = !self.prefs.pause_on_minimize;
                self.save_later();
            }
            Fullscreen if self.mode == Mode::View => self.set_fullscreen(!self.fullscreen),
            Grid => {
                if self.mode == Mode::Grid {
                    if current.is_some() {
                        self.activate();
                    }
                } else if self.mode == Mode::View {
                    self.grid(c);
                }
            }
            Select(i) => self.select(i),
            Step(delta) => self.step(c, delta),
            Strip => {
                self.prefs.strip = !self.prefs.strip;
                self.save_later();
                self.upgrade_at = Some(after(125));
            }
            Info if self.mode == Mode::View => {
                self.info = !self.info;
                self.metadata();
                self.upgrade_at = Some(after(125));
            }
            Filter(f) => {
                self.catalog.filter = f;
                self.filter(c);
            }
            Order(order) => {
                self.catalog.order = order;
                self.catalog.reverse = false;
                self.filter(c);
            }
            Reverse => {
                self.catalog.reverse = !self.catalog.reverse;
                self.filter(c);
            }
            Tile(delta) => {
                self.prefs.tile = (self.prefs.tile as i32 + delta * 32).clamp(138, 330) as u32;
                self.reveal(c);
                self.save_later();
            }
            Search if self.catalog.collection || !self.catalog.dir.as_os_str().is_empty() => {
                if self.mode != Mode::Grid {
                    self.grid(c);
                }
                self.search = true;
                self.input = TextInput::end(&self.catalog.query);
            }
            ClearSearch => {
                if self.catalog.len() == 0 {
                    self.catalog.clear_filter();
                } else {
                    self.catalog.query.clear();
                }
                self.input = TextInput::default();
                self.filter(c);
            }
            Star => {
                if let Some(item) = local {
                    let added = self.prefs.stars.insert(item.path.clone());
                    if !added {
                        self.prefs.stars.remove(&item.path);
                    }
                    if !added
                        && (self.catalog.collection
                            || self.catalog.filter == catalog::Filter::Stars)
                    {
                        if self.catalog.collection {
                            self.catalog.items.retain(|i| i.path != item.path);
                            self.catalog.reselect(&self.prefs.stars, None);
                        } else {
                            self.catalog.rebuild(&self.prefs.stars);
                        }
                        if self.mode == Mode::View && self.catalog.len() > 0 {
                            self.activate();
                        } else {
                            self.grid(c);
                        }
                    }
                    self.save_later();
                    self.toast(if added {
                        "Added to favorites"
                    } else {
                        "Removed from favorites"
                    });
                }
            }
            Compare => {
                if self.compare.is_some() {
                    self.compare = None;
                    self.schedule();
                    self.view.fit();
                    self.toast = None;
                } else if self.can_compare() {
                    self.compare = current;
                    self.info = false;
                    self.slideshow = false;
                    self.slide_timer();
                    self.view = View::default();
                    self.step(c, 1);
                    self.toast("Left photo pinned   ·   Use ← and → to browse on the right");
                }
            }
            Zoom(step) => self.zoom(c, self.layout(c).image.center(), 1.25f32.powi(step), true),
            Actual => self.zoom(c, self.layout(c).image.center(), 0., false),
            Fit => {
                self.view.fit();
                self.depot.request_details(Vec::new());
                self.upgrade_at = Some(after(120));
            }
            Draw | Crop | Brush(_) | Swatch(_) | ClearInk | Turn | TurnLeft | UndoEdit
            | RedoEdit | Ratio(_) | SwapRatio | ResetCrop
                if self.photo.is_some() =>
            {
                self.photo_action(a)
            }
            Turn | TurnLeft if self.mode == Mode::View => {
                self.view.rotate(a == Turn);
                self.depot.request_details(Vec::new());
                self.upgrade_at = Some(after(125));
            }
            PhotoEdit | Crop => self.start_photo_edit(a == Crop),
            Backdrop => {
                self.prefs.backdrop = self.prefs.backdrop.next();
                self.save_later();
                if self.popup.is_none() {
                    self.toast(self.prefs.backdrop.label());
                }
            }
            Copy | Export => self.edit(c, a),
            CopyPath => {
                if let Some(i) = local {
                    self.toast(
                        if clipboard::copy_text(self.hwnd, &i.path.to_string_lossy()).is_ok() {
                            "Path copied"
                        } else {
                            "Couldn't copy the path"
                        },
                    );
                }
            }
            Save if self.can_rotate_save() => self.popup(Popup::Confirm(Save)),
            Save if self.mode == Mode::View => self.edit(c, Export),
            Reveal => {
                if let Some(i) = local
                    && shell::reveal(&i.path).is_err()
                {
                    self.toast("Couldn't open File Explorer");
                }
            }
            OpenWith => {
                if let Some(i) = local {
                    let _ = shell::open_with(self.hwnd, &i.path);
                }
            }
            Rename => {
                if let Some(i) = local {
                    self.rename = i
                        .path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    self.input = TextInput::end(&self.rename);
                    self.input.selected = true;
                    self.popup(Popup::Rename);
                }
            }
            Edit => {
                self.input = TextInput::end(&self.rename);
            }
            Trash if local.is_some() => self.popup(Popup::Confirm(Trash)),
            Wallpaper if local.is_some_and(|i| !i.video) => self.popup(Popup::Confirm(Wallpaper)),
            Undo => self.undo(),
            Slide => self.slideshow(),
            Interval(delta) => {
                self.prefs.interval = (self.prefs.interval as i32 + delta).clamp(1, 60) as u32;
                if self.slideshow {
                    self.toast(format!("Interval  ·  {} s", self.prefs.interval));
                }
                self.slide_timer();
                self.save_later();
            }
            Play if self.needs_player()
                || self.video.as_ref().is_some_and(|v| v.frame().is_none()) =>
            {
                self.pause_on_ready = !self.pause_on_ready;
                self.sync_audio();
            }
            Play => self.play(),
            Skip(delta) => self.seek_by(delta as f64),
            Trim => self.start_trim(),
            ResetTrim | MarkEdge(_) | KeepAudio | Nudge(_, _) => self.trim_action(a),
            SaveClip => self.save_clip(),
            Mute => {
                let audio = &mut self.prefs.audio;
                audio.muted = !audio.muted;
                if !audio.muted && audio.volume == 0 {
                    audio.volume = 50;
                }
                self.sync_audio();
                self.save_later();
            }
            Loop => {
                self.prefs.looping = !self.prefs.looping;
                if let Some(v) = &self.video {
                    v.set_loop(self.prefs.looping && !self.slideshow);
                }
                self.save_later();
            }
            Speed => {
                if let Some(v) = &self.video {
                    let current = (v.speed() * 100.).round() as u16;
                    self.reveal_controls();
                    self.popup(Popup::Speed);
                    self.focus = Some(Rate(current));
                }
            }
            Rate(percent) if RATES.contains(&percent) => {
                if let Some(v) = &self.video
                    && v.set_speed(percent as f64 / 100.).is_err()
                {
                    self.toast("This playback speed isn't available");
                }
            }
            _ => {}
        }
    }
    fn unsaved_edits(&self) -> bool {
        self.photo.as_ref().is_some_and(|e| e.modified())
            || self.trim.as_ref().is_some_and(Trimmer::modified)
    }
    pub(super) fn close(&mut self) {
        if self.editing.is_some() {
            self.toast("Wait for the operation to finish before closing");
        } else if self.unsaved_edits() {
            self.popup(Popup::Confirm(Action::Close));
        } else {
            self.exiting = true;
        }
    }
}
