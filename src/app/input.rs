use super::*;
use crate::{
    clipboard,
    geometry::rect,
    media::trim::Edge,
    render::ink::Tool,
    window::{Event, Keys},
};
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

#[derive(Default)]
pub struct TextInput {
    pub caret: usize,
    pub selected: bool,
    high: Option<u16>,
}

impl TextInput {
    pub fn end(text: &str) -> Self {
        Self {
            caret: text.len(),
            ..Default::default()
        }
    }
    fn insert(&mut self, text: &mut String, value: &str) {
        if self.selected {
            text.clear();
            self.caret = 0;
            self.selected = false;
        }
        if !text.is_char_boundary(self.caret) {
            self.caret = text.len();
        }
        let fragment: String = value
            .chars()
            .filter(|v| !v.is_control())
            .take(255)
            .collect();
        if text.len() + fragment.len() > 1024 {
            return;
        }
        text.insert_str(self.caret, &fragment);
        self.caret += fragment.len();
    }
    fn character(&mut self, text: &mut String, ch: u16) {
        if ch < 32 || ch == 127 {
            return;
        }
        if (0xd800..=0xdbff).contains(&ch) {
            self.high = Some(ch);
            return;
        }
        let units = [self.high.take().unwrap_or(0), ch];
        let units = if units[0] == 0 {
            &units[1..]
        } else {
            &units[..]
        };
        if let Ok(value) = String::from_utf16(units) {
            self.insert(text, &value);
        }
    }
    fn key(&mut self, hwnd: HWND, text: &mut String, key: VIRTUAL_KEY, ctrl: bool) {
        if !text.is_char_boundary(self.caret) {
            self.caret = text.len();
        }
        let before = text[..self.caret]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0);
        let after = self.caret
            + text[self.caret..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(0);
        match key {
            VK_A if ctrl => {
                self.selected = true;
                self.caret = text.len();
                return;
            }
            VK_C | VK_X if ctrl && self.selected => {
                if clipboard::copy_text(hwnd, text).is_ok() && key == VK_X {
                    self.insert(text, "");
                }
                return;
            }
            VK_V if ctrl => {
                if let Ok(s) = clipboard::text(hwnd) {
                    self.insert(text, &s);
                }
                return;
            }
            VK_BACK | VK_DELETE if self.selected => self.insert(text, ""),
            VK_BACK => {
                text.drain(before..self.caret);
                self.caret = before;
            }
            VK_DELETE => {
                text.drain(self.caret..after);
            }
            VK_LEFT => self.caret = if self.selected || ctrl { 0 } else { before },
            VK_RIGHT => {
                self.caret = if self.selected || ctrl {
                    text.len()
                } else {
                    after
                }
            }
            VK_HOME => self.caret = 0,
            VK_END => self.caret = text.len(),
            _ => return,
        }
        self.selected = false;
    }
}

#[derive(Clone, Copy)]
pub(super) enum Drag {
    Pan {
        start: Point,
        last: Point,
        pinned: bool,
        moved: bool,
    },
    Selection {
        start: Point,
        initial: Rect,
        image: Rect,
        edges: u8,
    },
    Slider(Action, Rect),
    Ink(Rect),
    Trim {
        edge: Edge,
        track: Rect,
        offset: f32,
    },
}

const L: u8 = 1;
const T: u8 = 2;
const R: u8 = 4;
const B: u8 = 8;
const MOVE_SELECTION: u8 = 16;

fn crop_edges(p: Point, image: Rect, crop: Rect) -> u8 {
    let r = rect(
        image.x + crop.x * image.w,
        image.y + crop.y * image.h,
        crop.w * image.w,
        crop.h * image.h,
    );
    if !r.inset(-9.).contains(p) {
        return 0;
    }
    let x = if (p.x - r.x).abs() < 9. {
        L
    } else if (p.x - r.right()).abs() < 9. {
        R
    } else {
        0
    };
    let y = if (p.y - r.y).abs() < 9. {
        T
    } else if (p.y - r.bottom()).abs() < 9. {
        B
    } else {
        0
    };
    // Drag inside a full-frame selection to draw a new crop.
    if x == 0 && y == 0 && crop != rect(0., 0., 1., 1.) {
        MOVE_SELECTION
    } else {
        x | y
    }
}

fn crop_cursor(edges: u8) -> windows::core::PCWSTR {
    match edges {
        0 => IDC_CROSS,
        L | R => IDC_SIZEWE,
        T | B => IDC_SIZENS,
        MOVE_SELECTION => IDC_SIZEALL,
        e if e == (L | T) || e == (R | B) => IDC_SIZENWSE,
        _ => IDC_SIZENESW,
    }
}

fn crop_rect(start: Point, p: Point, initial: Rect, image: Rect, edges: u8) -> Rect {
    let relative = |pt0: Point| {
        pt(
            image.fraction(pt0.x),
            ((pt0.y - image.y) / image.h).clamp(0., 1.),
        )
    };
    let (a, b) = (relative(start), relative(p));
    let min_w = (5. / image.w).min(0.1);
    let min_h = (5. / image.h).min(0.1);
    if edges == MOVE_SELECTION {
        return rect(
            (initial.x + b.x - a.x).clamp(0., (1. - initial.w).max(0.)),
            (initial.y + b.y - a.y).clamp(0., (1. - initial.h).max(0.)),
            initial.w,
            initial.h,
        );
    }
    if edges == 0 {
        let w = (b.x - a.x).abs().max(min_w);
        let h = (b.y - a.y).abs().max(min_h);
        return rect(b.x.min(a.x).min(1. - w), b.y.min(a.y).min(1. - h), w, h);
    }
    let left = if edges & L != 0 {
        b.x.min(initial.right() - min_w).max(0.)
    } else {
        initial.x
    };
    let top = if edges & T != 0 {
        b.y.min(initial.bottom() - min_h).max(0.)
    } else {
        initial.y
    };
    let right = if edges & R != 0 {
        b.x.max(left + min_w).min(1.)
    } else {
        initial.right()
    };
    let bottom = if edges & B != 0 {
        b.y.max(top + min_h).min(1.)
    } else {
        initial.bottom()
    };
    rect(left, top, right - left, bottom - top)
}

impl App {
    fn character(&mut self, c: &Canvas, ch: u16) {
        if self.search {
            self.input.character(&mut self.catalog.query, ch);
            self.filter(c);
        } else if self.popup == Some(Popup::Rename) {
            self.input.character(&mut self.rename, ch);
        } else if ch == b'?' as u16 && self.popup.is_none() {
            self.popup(Popup::Help);
        }
        self.dirty = true;
    }
    fn tab(&mut self, reverse: bool) {
        let hits = &self.frame.hits;
        if hits.is_empty() {
            return;
        }
        let n = hits.len();
        let pos = self
            .focus
            .and_then(|f| hits.iter().position(|h| h.action == f));
        let index = match (pos, reverse) {
            (Some(i), true) => (i + n - 1) % n,
            (Some(i), false) => (i + 1) % n,
            (None, true) => n - 1,
            _ => 0,
        };
        self.focus = Some(hits[index].action);
        self.dirty = true;
    }
    fn escape(&mut self, c: &Canvas) {
        if self.saving() {
            self.action(c, Action::StopExport);
        } else if self.popup.is_some() {
            self.dismiss();
        } else if self.search {
            self.search = false;
        } else if self.in_editor() {
            self.action(c, Action::CancelEdit);
        } else if self.compare.is_some() {
            self.action(c, Action::Compare);
        } else if self.slideshow {
            self.action(c, Action::Slide);
        } else if self.fullscreen {
            self.set_fullscreen(false);
        } else if self.mode == Mode::Grid {
            if self.catalog.len() > 0 {
                self.activate();
            } else {
                self.home();
            }
        } else if self.info {
            self.info = false;
        } else {
            self.close();
        }
    }
    fn key(&mut self, c: &Canvas, key: VIRTUAL_KEY, keys: Keys) {
        use Action::*;
        self.activity();
        if key == VK_ESCAPE {
            if !keys.repeat {
                self.escape(c);
            }
            return;
        }
        if key == VK_TAB {
            if self.fullscreen_video() && !self.controls && self.popup.is_none() {
                self.reveal_controls();
                self.focus = Some(if keys.shift { Fullscreen } else { Play });
            } else {
                self.tab(keys.shift);
            }
            return;
        }
        if key == VK_F1 {
            if self.popup == Some(Popup::Help) {
                self.dismiss();
            } else if self.popup.is_none() {
                self.popup(Popup::Help);
            }
            return;
        }
        if keys.ctrl && key == VK_W {
            self.close();
            return;
        }
        if let Some(action) = self.focus
            && matches!(key, VK_RETURN | VK_SPACE)
            && !self.search
        {
            if !keys.repeat {
                self.action(c, action);
            }
            return;
        }
        if let Some(popup) = self.popup {
            match popup {
                Popup::Confirm(_) if self.leaving_photo() => {
                    if !keys.repeat {
                        match key {
                            VK_C if keys.ctrl => self.action(c, Copy),
                            VK_S if keys.ctrl => self.action(c, Export),
                            VK_RETURN => self.action(c, Export),
                            _ => {}
                        }
                    }
                }
                Popup::Rename | Popup::Confirm(_) if key == VK_RETURN && !keys.repeat => {
                    self.confirm(c)
                }
                Popup::Rename => self.input.key(self.hwnd, &mut self.rename, key, keys.ctrl),
                Popup::Menu(_) | Popup::Sort(_) | Popup::Speed
                    if matches!(key, VK_UP | VK_DOWN) =>
                {
                    self.tab(key == VK_UP)
                }
                Popup::Speed if key == VK_V && keys.shift => self.action(c, Rate(100)),
                Popup::Speed if key == VK_V && !keys.repeat => self.dismiss(),
                Popup::Speed if matches!(key, VK_1 | VK_NUMPAD1) => self.action(c, Rate(100)),
                _ => {}
            }
            return;
        }
        if self.search {
            if key == VK_RETURN {
                self.search = false;
                if self.catalog.len() > 0 {
                    self.activate();
                }
            } else {
                self.input
                    .key(self.hwnd, &mut self.catalog.query, key, keys.ctrl);
                self.filter(c);
            }
            return;
        }
        if matches!(key, VK_CONTROL | VK_SHIFT | VK_MENU) {
            return;
        }
        if let Some(editor) = &self.photo {
            if self.drag.is_some() {
                return;
            }
            if self.focus == Some(InkWidth) && matches!(key, VK_LEFT | VK_RIGHT) {
                let e = self.photo.as_mut().unwrap();
                e.width =
                    (e.width + if key == VK_LEFT { -1. } else { 1. }).clamp(1., e.max_width());
                return;
            }
            let a = match key {
                VK_Z if keys.ctrl && keys.shift => RedoEdit,
                VK_Z if keys.ctrl => UndoEdit,
                VK_Y if keys.ctrl => RedoEdit,
                VK_C if keys.ctrl => Copy,
                VK_S if keys.ctrl => Export,
                _ if keys.ctrl => return,
                VK_RETURN => Export,
                VK_X => Crop,
                VK_D => Draw,
                VK_R if !keys.shift
                    && editor.cropping
                    && !matches!(editor.state.aspect, Aspect::Free | Aspect::Square) =>
                {
                    SwapRatio
                }
                VK_R if keys.shift => TurnLeft,
                VK_R => Turn,
                VK_0 | VK_NUMPAD0 if editor.cropping => ResetCrop,
                VK_1 | VK_NUMPAD1 if editor.cropping => Ratio(Aspect::Free),
                VK_2 | VK_NUMPAD2 if editor.cropping => Ratio(Aspect::Square),
                VK_3 | VK_NUMPAD3 if editor.cropping => Ratio(Aspect::Classic),
                VK_4 | VK_NUMPAD4 if editor.cropping => Ratio(Aspect::Print),
                VK_5 | VK_NUMPAD5 if editor.cropping => Ratio(Aspect::Wide),
                VK_B => Brush(Tool::Pen),
                VK_M => Brush(Tool::Marker),
                VK_E => Brush(Tool::Eraser),
                VK_A => Brush(Tool::Arrow),
                VK_H => Brush(Tool::Pan),
                VK_F | VK_0 | VK_NUMPAD0 => Fit,
                VK_OEM_PLUS | VK_ADD => Zoom(1),
                VK_OEM_MINUS | VK_SUBTRACT => Zoom(-1),
                _ => return,
            };
            if !keys.repeat || matches!(a, UndoEdit | RedoEdit | Zoom(_)) {
                self.focus = None;
                self.action(c, a);
            }
            return;
        }
        if self.trim.is_some() {
            let a = match key {
                VK_LEFT | VK_RIGHT => {
                    let delta = if key == VK_LEFT { -1 } else { 1 };
                    if let Some(TrimEdge(edge) | MarkEdge(edge)) = self.focus
                        && !keys.ctrl
                    {
                        Nudge(edge, delta)
                    } else {
                        self.seek_by(delta as f64 * if keys.ctrl { 5. } else { 0.1 });
                        return;
                    }
                }
                VK_SPACE => Play,
                VK_I => MarkEdge(Edge::Start),
                VK_O if !keys.ctrl => MarkEdge(Edge::End),
                VK_0 | VK_NUMPAD0 => ResetTrim,
                VK_RETURN | VK_S if key == VK_RETURN || keys.ctrl => SaveClip,
                _ => return,
            };
            if !keys.repeat || matches!(a, Nudge(_, _)) {
                self.action(c, a);
            }
            return;
        }
        if let Some(focus) = self.focus
            && matches!(key, VK_LEFT | VK_RIGHT)
        {
            let sign = if key == VK_LEFT { -1 } else { 1 };
            if focus == Seek {
                self.seek_by(5. * sign as f64);
                return;
            } else if focus == Volume {
                self.volume(self.prefs.audio.volume as i32 + 5 * sign);
                return;
            }
        }
        self.focus = None;
        if keys.ctrl {
            match key {
                VK_O => self.action(c, if keys.shift { Folder } else { Open }),
                VK_L => self.action(c, Favorites),
                VK_F => self.action(c, Search),
                VK_V => self.action(c, Paste),
                VK_Z if !keys.repeat => self.action(c, Undo),
                VK_C => self.action(
                    c,
                    if keys.shift || self.mode == Mode::Grid {
                        CopyPath
                    } else {
                        Copy
                    },
                ),
                VK_S => self.action(c, if keys.shift { Export } else { Save }),
                VK_E => self.action(
                    c,
                    if self.video.is_some() {
                        Trim
                    } else {
                        PhotoEdit
                    },
                ),
                VK_LEFT | VK_RIGHT if self.video.is_some() => {
                    self.seek_by(if key == VK_LEFT { -5. } else { 5. });
                }
                VK_UP | VK_DOWN if self.video.is_some() => {
                    self.volume(self.prefs.audio.volume as i32 + if key == VK_UP { 5 } else { -5 });
                    self.toast(format!("Volume  ·  {}%", self.prefs.audio.volume));
                }
                VK_OEM_PLUS | VK_ADD => self.action(c, Zoom(1)),
                VK_OEM_MINUS | VK_SUBTRACT => self.action(c, Zoom(-1)),
                _ => {}
            }
            return;
        }
        if self.mode == Mode::Home {
            if key == VK_RETURN || key == VK_O {
                self.action(c, Open);
            }
            return;
        }
        let grid = self.mode == Mode::Grid;
        let plus = matches!(key, VK_ADD | VK_OEM_PLUS);
        if plus || matches!(key, VK_SUBTRACT | VK_OEM_MINUS) {
            let d = if plus { 1 } else { -1 };
            self.action(
                c,
                if grid {
                    Tile(d)
                } else if self.slideshow {
                    Interval(d)
                } else {
                    Zoom(d)
                },
            );
            return;
        }
        if grid
            && matches!(
                key,
                VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END
            )
        {
            let layout = self.layout(c).grid;
            let cols = layout.cols as isize;
            let delta = match key {
                VK_LEFT => -1,
                VK_RIGHT => 1,
                VK_UP => -cols,
                VK_DOWN => cols,
                VK_PRIOR => -(layout.page() as isize),
                VK_NEXT => layout.page() as isize,
                VK_HOME => -(self.catalog.index as isize),
                _ => self.catalog.len() as isize,
            };
            self.catalog.index = self
                .catalog
                .index
                .saturating_add_signed(delta)
                .min(self.catalog.len().saturating_sub(1));
            self.reveal(c);
            return;
        }
        if keys.repeat
            && !matches!(
                key,
                VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_NEXT | VK_PRIOR
            )
        {
            return;
        }
        let a = match key {
            VK_G => Grid,
            VK_RETURN if grid => Grid,
            VK_SPACE if grid => Grid,
            VK_F5 => Slide,
            VK_F2 => Rename,
            VK_DELETE => Trash,
            VK_A => Star,
            VK_E => Reveal,
            VK_D => Wallpaper,
            _ if grid => return,
            VK_LEFT | VK_PRIOR => Step(-1),
            VK_RIGHT | VK_NEXT => Step(1),
            VK_HOME => Select(0),
            VK_END => Select(self.catalog.len().saturating_sub(1)),
            VK_UP => Zoom(1),
            VK_DOWN => Zoom(-1),
            VK_0 | VK_NUMPAD0 | VK_F => Fit,
            VK_1 | VK_NUMPAD1 => Actual,
            VK_I => Info,
            VK_B => Backdrop,
            VK_T => Strip,
            VK_C => Compare,
            VK_X if self.video.is_some() => Trim,
            VK_X => Crop,
            VK_R if keys.shift => TurnLeft,
            VK_R => Turn,
            VK_F11 | VK_RETURN => Fullscreen,
            VK_SPACE if self.video.is_some() || self.needs_player() => Play,
            VK_SPACE => Slide,
            VK_M if self.video.is_some() || self.needs_player() => Mute,
            VK_V if self.video.is_some() && keys.shift => Rate(100),
            VK_V if self.video.is_some() => Speed,
            VK_L if self.video.is_some() || self.needs_player() => Loop,
            VK_APPS => More,
            _ => return,
        };
        self.action(c, a);
    }

    fn slider(&mut self, a: Action, r: Rect, p: Point) {
        let f = r.fraction(p.x);
        match a {
            Action::Seek => {
                if let Some(v) = &mut self.video {
                    if self.trim.is_some() && v.playing() {
                        let _ = v.toggle();
                    }
                    let _ = v.seek(f as f64 * v.duration());
                }
            }
            Action::Volume => self.volume((f * 100.).round() as i32),
            Action::InkWidth => {
                if let Some(editor) = &mut self.photo {
                    editor.width = (1. + f * (editor.max_width() - 1.)).round();
                }
            }
            Action::ScrollBar => {
                let g = self.frame.layout.grid;
                let h = (r.h * r.h / g.total).max(28.);
                self.scroll =
                    ((p.y - r.y - h / 2.) / (r.h - h).max(1.)).clamp(0., 1.) * g.max_scroll();
            }
            _ => {}
        }
        self.dirty = true;
    }
    fn down(&mut self, c: &Canvas, p: Point) {
        self.activity();
        self.mouse = p;
        self.focus = None;
        if self.popup.is_some() && self.frame.popup.is_none_or(|r| !r.contains(p)) {
            if !self.saving() {
                self.dismiss();
            }
            return;
        }
        let hit = self.frame.at(p);
        if self.search && hit.is_none_or(|h| h.action != Action::Search) {
            self.search = false;
        }
        if let Some(hit) = hit {
            let a = hit.action;
            self.pressed = Some(a);
            if let Action::TrimEdge(edge) = a
                && let Some(trim) = &self.trim
            {
                let track = ui::trim_track(self.frame.layout.footer);
                let at = track.x + track.w * (trim.range.value(edge) / trim.range.duration) as f32;
                let time = trim.range.value(edge);
                self.drag = Some(Drag::Trim {
                    edge,
                    track,
                    offset: p.x - at,
                });
                self.trim_to(edge, time);
            } else if matches!(
                a,
                Action::Seek | Action::Volume | Action::ScrollBar | Action::InkWidth
            ) {
                let r = hit.rect;
                self.drag = Some(Drag::Slider(a, r));
                self.slider(a, r, p);
            }
            window::capture(self.hwnd, true);
            return;
        }
        if self.popup.is_some() || self.mode != Mode::View {
            return;
        }
        let l = self.layout(c);
        if !l.stage.contains(p) || l.footer.contains(p) || l.top.contains(p) {
            return;
        }
        if self.photo.is_some() {
            self.zoom_motion = None;
        }
        if let Some(editor) = &mut self.photo
            && editor.cropping
        {
            let initial = editor.state.crop;
            let (image, _) = editor.placement(self.view, l.image, c.dpi);
            let edges = crop_edges(p, image, initial);
            if edges == 0 && !image.contains(p) {
                return;
            }
            editor.begin_drag();
            self.drag = Some(Drag::Selection {
                start: p,
                initial,
                image,
                edges,
            });
        } else if let Some(editor) = &mut self.photo
            && editor.tool != Tool::Pan
        {
            let (image, visible) = editor.placement(self.view, l.image, c.dpi);
            if !visible.contains(p) {
                return;
            }
            editor.begin_drag();
            editor.mark(c, image, p);
            self.drag = Some(Drag::Ink(image));
        } else {
            self.drag = Some(Drag::Pan {
                start: p,
                last: p,
                pinned: l.pinned.contains(p),
                moved: false,
            });
        }
        window::capture(self.hwnd, true);
    }
    fn move_mouse(&mut self, c: &Canvas, p: Point) {
        if p == self.mouse {
            return;
        }
        let l = self.frame.layout;
        let hover = |pos| self.frame.at(pos).map(|h| h.action);
        let new = hover(p);
        self.dirty |= self.focus.is_some()
            || hover(self.mouse) != new
            || new == Some(Action::Seek)
            || l.near_arrow(p) != l.near_arrow(self.mouse);
        self.mouse = p;
        self.focus = None;
        self.reveal_controls();
        match self.drag {
            Some(Drag::Slider(a, r)) => self.slider(a, r, p),
            Some(Drag::Ink(image)) => {
                if let Some(editor) = &mut self.photo {
                    editor.mark(c, image, p);
                    self.dirty = true;
                }
            }
            Some(Drag::Trim {
                edge,
                track,
                offset,
            }) => {
                if let Some(trim) = &self.trim {
                    self.trim_to(
                        edge,
                        track.fraction(p.x - offset) as f64 * trim.range.duration,
                    );
                    self.dirty = true;
                }
            }
            Some(Drag::Pan {
                start,
                last,
                pinned,
                moved,
            }) => {
                let moved = moved || (p.x - start.x).hypot(p.y - start.y) > 3.;
                if moved {
                    self.pan(c, pinned, pt(p.x - last.x, p.y - last.y));
                }
                self.drag = Some(Drag::Pan {
                    start,
                    last: p,
                    pinned,
                    moved,
                });
            }
            Some(Drag::Selection {
                start,
                initial,
                image,
                edges,
            }) => {
                let r = crop_rect(start, p, initial, image, edges);
                let axis = |a, b, negative, positive| {
                    if edges == 0 {
                        if b < a { 1. } else { 0. }
                    } else if edges & negative != 0 {
                        1.
                    } else if edges & positive != 0 {
                        0.
                    } else {
                        0.5
                    }
                };
                let pivot = pt(axis(start.x, p.x, L, R), axis(start.y, p.y, T, B));
                if let Some(editor) = &mut self.photo {
                    let state = &mut editor.state;
                    state.crop = state.aspect.constrain(
                        r,
                        pivot,
                        state.drawing.size.turned(state.turns),
                        state.vertical,
                    );
                }
                self.dirty = true;
            }
            _ => {}
        }
        let cursor = if matches!(self.drag, Some(Drag::Trim { .. }))
            || matches!(new, Some(Action::TrimEdge(_)))
        {
            IDC_SIZEWE
        } else if matches!(self.drag, Some(Drag::Ink(_))) {
            IDC_CROSS
        } else if let Some(Drag::Selection { edges, .. }) = self.drag {
            crop_cursor(edges)
        } else if self.drag.is_some() && self.pressed.is_none() {
            IDC_SIZEALL
        } else if self
            .frame
            .at(p)
            .is_some_and(|h| matches!(h.action, Action::Search | Action::Edit))
        {
            IDC_IBEAM
        } else if self.frame.at(p).is_some() {
            IDC_HAND
        } else if let Some(editor) = &self.photo
            && self.frame.layout.image.contains(p)
            && self.popup.is_none()
        {
            let (image, visible) = editor.placement(self.view, l.image, c.dpi);
            if editor.cropping {
                let edges = crop_edges(p, image, editor.state.crop);
                if edges == 0 && !image.contains(p) {
                    IDC_ARROW
                } else {
                    crop_cursor(edges)
                }
            } else if editor.tool == Tool::Pan {
                IDC_SIZEALL
            } else if visible.contains(p) {
                IDC_CROSS
            } else {
                IDC_ARROW
            }
        } else {
            IDC_ARROW
        };
        window::cursor(cursor);
    }
    fn pan(&mut self, c: &Canvas, pinned: bool, delta: Point) {
        if self.trim.is_some() || self.cropping() {
            return;
        }
        self.zoom_motion = None;
        let layout = self.layout(c);
        let area = if pinned { layout.pinned } else { layout.image };
        let item = if pinned {
            self.compare.as_ref()
        } else {
            self.catalog.current()
        };
        if let Some(size) = item.and_then(|i| self.size_of(i)) {
            let size = self.photo.as_ref().map_or(size, |e| e.view_size());
            let image = self.view.bounds(area, size, c.dpi);
            self.view.drag(area, image, delta);
            self.upgrade_at = Some(after(100));
            self.dirty = true;
        }
    }
    fn up(&mut self, c: &Canvas, p: Point) {
        if self.mouse != p && self.drag.is_some() {
            self.move_mouse(c, p);
        }
        if let Some(editor) = &mut self.photo {
            editor.finish_drag();
        }
        let drag = self.drag.take();
        let pressed = self.pressed.take();
        self.mouse = p;
        self.dirty = true;
        // A long slider drag can outlast the original hide deadline.
        if self.fullscreen && self.controls {
            self.reveal_controls();
        }
        window::capture(self.hwnd, false);
        if let Some(Drag::Pan {
            moved: false,
            start,
            ..
        }) = drag
            && (self.video.is_some() || self.needs_player())
            && (p.x - start.x).hypot(p.y - start.y) < 4.
        {
            self.action(c, Action::Play);
        }
        if let Some(a) = pressed
            && self.frame.at(p).is_some_and(|hit| hit.action == a)
        {
            self.action(c, a);
        }
    }
    fn scroll(&mut self, c: &Canvas, p: Point, delta: f32, ctrl: bool) {
        if self.photo.is_some() && self.popup.is_none() && self.drag.is_none() {
            if self.frame.layout.image.contains(p) {
                self.zoom(c, p, 1.22f32.powf(delta), true);
            }
            return;
        }
        if self.popup.is_some() || self.in_editor() {
            return;
        }
        self.activity();
        let l = self.layout(c);
        if self.mode == Mode::Grid {
            if ctrl {
                self.action(c, Action::Tile(delta.signum() as i32));
            } else {
                self.scroll = (self.scroll - delta * 114.).clamp(0., l.grid.max_scroll());
            }
        } else if self.mode == Mode::View {
            if l.side.contains(p) {
                self.info_scroll =
                    (self.info_scroll - delta * 62.).clamp(0., self.frame.info_height);
            } else if l.footer.contains(p) && self.video.is_some() {
                self.volume(self.prefs.audio.volume as i32 + (delta * 5.).round() as i32);
            } else if l.strip.contains(p) || (self.prefs.wheel_navigation && !ctrl) {
                self.wheel_remainder -= delta;
                let steps = self.wheel_remainder.trunc() as isize;
                self.wheel_remainder -= steps as f32;
                if steps != 0 {
                    self.step(c, steps);
                }
            } else {
                self.zoom(c, p, 1.22f32.powf(delta), true);
            }
        }
    }
    pub fn event(&mut self, c: &Canvas, e: Event) {
        match e {
            Event::Close => self.close(),
            Event::Resize => self.resized(c),
            Event::Paint | Event::Activate => self.dirty = true,
            Event::LostFocus => {
                if let Some(editor) = &mut self.photo {
                    editor.finish_drag();
                }
                self.pressed = None;
                self.drag = None;
                self.focus = None;
                if matches!(
                    self.popup,
                    Some(Popup::Menu(_) | Popup::Sort(_) | Popup::Speed)
                ) {
                    self.dismiss();
                }
                if self.fullscreen_video() && self.popup.is_none() {
                    self.hide_controls();
                }
                self.dirty = true;
            }
            Event::Open(path) => self.open(path),
            Event::Down(p) => self.down(c, p),
            Event::Up(p) => self.up(c, p),
            Event::Move(p) => self.move_mouse(c, p),
            Event::CancelDrag => {
                if let Some(editor) = &mut self.photo {
                    editor.finish_drag();
                }
                self.pressed = None;
                self.drag = None;
                self.activity();
            }
            Event::Leave => {
                // Captured drags keep receiving coordinates outside the client.
                // Don't replace the seek position with the off-screen hover marker.
                if self.drag.is_none() {
                    self.mouse = pt(-100., -100.);
                }
                if self.controls {
                    self.activity();
                }
            }
            Event::Scroll(p, delta, ctrl) => self.scroll(c, p, delta, ctrl),
            Event::Step(n) => {
                if self.popup.is_none() && !self.in_editor() {
                    self.step(c, n);
                }
            }
            Event::Double(p) => {
                // Windows replaces the second button-down with a double-click.
                // On video the following button-up must still toggle playback.
                if self.mode == Mode::View
                    && self.popup.is_none()
                    && !self.in_editor()
                    && self.catalog.current().is_some_and(|item| !item.video)
                    && self.frame.at(p).is_none()
                    && self.frame.layout.stage.contains(p)
                {
                    self.action(c, Action::Fullscreen);
                } else {
                    self.down(c, p);
                }
            }
            Event::Context(_) if self.saving() || self.in_editor() => {}
            Event::Context(p) => {
                if self.popup.is_some() {
                    self.dismiss();
                } else if self.mode != Mode::Home {
                    if self.mode == Mode::Grid
                        && let Some(Action::Select(i)) = self.frame.at(p).map(|h| h.action)
                    {
                        self.catalog.index = i;
                    }
                    self.popup(Popup::Menu(p));
                }
            }
            Event::Middle => {
                if self.popup.is_none() && !self.in_editor() {
                    self.action(
                        c,
                        if self.view.zoom.is_none() {
                            Action::Actual
                        } else {
                            Action::Fit
                        },
                    );
                }
            }
            Event::Key(v, keys) => self.key(c, VIRTUAL_KEY(v), keys),
            Event::Character(ch) => self.character(c, ch),
            Event::Gesture(p, d, first) => {
                let (last, old) = self.gesture;
                if !first && self.mode == Mode::View && self.popup.is_none() && !self.in_editor() {
                    if d > 0. && old > 0. {
                        self.zoom(c, p, d / old, false);
                    } else {
                        self.pan(c, false, pt(p.x - last.x, p.y - last.y));
                    }
                }
                self.gesture = (p, d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_edits_and_surrogate_pair() {
        let mut s = String::from("año");
        let mut input = TextInput::end(&s);
        for u in "📷".encode_utf16() {
            input.character(&mut s, u);
        }
        assert_eq!(s, "año📷");
        input.key(HWND::default(), &mut s, VK_BACK, false);
        input.key(HWND::default(), &mut s, VK_LEFT, false);
        input.key(HWND::default(), &mut s, VK_BACK, false);
        assert_eq!(s, "ao");
    }
    #[test]
    fn drag_is_bounded_even_outside_image() {
        let image = rect(50., 50., 500., 500.);
        let initial = rect(0.1, 0.2, 0.4, 0.5);
        assert_eq!(crop_edges(pt(200., 200.), image, rect(0., 0., 1., 1.)), 0);
        assert_eq!(crop_edges(pt(100., 150.), image, initial), L | T);
        assert_eq!(crop_edges(pt(300., 200.), image, initial), R);
        let motion = crop_edges(pt(200., 200.), image, initial);
        assert_eq!(motion, MOVE_SELECTION);
        let moved = crop_rect(pt(200., 200.), pt(2000., 1000.), initial, image, motion);
        assert_eq!(moved, rect(0.6, 0.5, 0.4, 0.5));
        let created = crop_rect(pt(300., 300.), pt(-20., -100.), initial, image, 0);
        assert_eq!(created, rect(0., 0., 0.5, 0.5));
    }
}
