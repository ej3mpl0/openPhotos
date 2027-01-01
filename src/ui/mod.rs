mod gallery;
mod home;
mod icon;
mod panels;
mod photo;
mod playback;
mod viewer;
pub use home::artwork;
pub use playback::trim_track;

use crate::{
    app::{App, Aspect, Mode, Popup},
    catalog::{Filter, Item, Order},
    geometry::{Point, Rect, pt, rect},
    media::trim::Edge,
    render::{Align::*, Canvas, Color, Face::*, ink::Tool},
    window,
};
use icon::{Icon, draw};
use std::borrow::Cow;

pub const BG: Color = 0x101316;
const MAT: Color = 0x090b0d;
const BAR: Color = 0x171b1f;
const PANEL: Color = 0x1c2126;
const RAISED: Color = 0x282e34;
const HOVER: Color = 0x333b43;
const LINE: Color = 0x31383e;
const INK: Color = 0xf4f7f8;
const SOFT: Color = 0xc4cdd3;
const MUTED: Color = 0x99a5af;
const ACCENT: Color = 0x74e7d6;
const ON_ACCENT: Color = 0x092a28;
const SELECTED: Color = 0x1c3939;
const RED: Color = 0xff9287;
pub const TOP: f32 = 52.;
const PAD: f32 = 26.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Home,
    Open,
    Folder,
    Favorites,
    Paste,
    Recent(usize),
    Forget,
    History,
    Wheel,
    Defaults,
    Privacy,
    Grid,
    Strip,
    Info,
    Close,
    Minimize,
    Maximize,
    Fullscreen,
    Settings,
    Help,
    More,
    Filter(Filter),
    Sort,
    Order(Order),
    Reverse,
    Tile(i32),
    Search,
    ClearSearch,
    Star,
    Compare,
    Step(isize),
    Select(usize),
    ScrollBar,
    Zoom(i32),
    Actual,
    Fit,
    Turn,
    TurnLeft,
    PhotoEdit,
    Draw,
    Brush(Tool),
    Swatch(u8),
    InkWidth,
    UndoEdit,
    RedoEdit,
    ClearInk,
    Crop,
    Save,
    Copy,
    CopyPath,
    Export,
    Ratio(Aspect),
    SwapRatio,
    ResetCrop,
    Wallpaper,
    OpenWith,
    Reveal,
    Rename,
    Trash,
    Undo,
    Backdrop,
    Slide,
    Interval(i32),
    Play,
    Mute,
    Volume,
    Seek,
    Skip(i8),
    Loop,
    PauseOnMinimize,
    Speed,
    Rate(u16),
    Trim,
    TrimEdge(Edge),
    MarkEdge(Edge),
    Nudge(Edge, i8),
    KeepAudio,
    ResetTrim,
    CancelEdit,
    SaveClip,
    StopExport,
    Dismiss,
    Confirm,
    Edit,
}

pub struct Hit {
    pub rect: Rect,
    pub action: Action,
    pub tip: Cow<'static, str>,
}

#[derive(Default, Clone, Copy)]
pub struct Layout {
    pub screen: Rect,
    pub top: Rect,
    pub stage: Rect,
    pub image: Rect,
    pub pinned: Rect,
    pub footer: Rect,
    pub strip: Rect,
    pub side: Rect,
    pub grid: Grid,
}

#[derive(Clone, Copy, Default)]
pub struct Grid {
    pub area: Rect,
    pub cols: usize,
    pub row: f32,
    pub cell: f32,
    pub total: f32,
}

impl Grid {
    pub fn max_scroll(self) -> f32 {
        (self.total - self.area.h).max(0.)
    }
    pub fn item(self, i: usize, scroll: f32) -> Rect {
        let col = i % self.cols;
        let row = i / self.cols;
        rect(
            self.area.x + col as f32 * self.cell,
            self.area.y + row as f32 * self.row - scroll,
            self.cell - 12.,
            self.row - 12.,
        )
    }
    pub fn page(self) -> usize {
        self.cols * (self.area.h / self.row).floor().max(1.) as usize
    }
    pub fn reveal(self, i: usize, scroll: f32) -> f32 {
        let item = self.item(i, scroll);
        let y = if item.y < self.area.y {
            scroll + item.y - self.area.y
        } else if item.bottom() > self.area.bottom() {
            scroll + item.bottom() - self.area.bottom()
        } else {
            scroll
        };
        y.clamp(0., self.max_scroll())
    }
}

impl Layout {
    pub fn near_arrow(&self, p: Point) -> Option<isize> {
        [-1, 1]
            .into_iter()
            .find(|&side| self.arrow(side).inset(-45.).contains(p))
    }
    pub fn arrow(&self, side: isize) -> Rect {
        let x = if side < 0 {
            self.image.x + 12.
        } else {
            self.image.right() - 52.
        };
        rect(x, self.image.cy() - 22., 40., 44.)
    }
    pub fn new(app: &App, screen: Rect) -> Self {
        let (w, h) = (screen.w, screen.h);
        let immersive = app.fullscreen && app.mode == Mode::View;
        let editing = app.in_editor();
        let floating = app.fullscreen_video();
        let show = editing || !immersive || app.controls;
        let top_h = if show && !floating { TOP } else { 0. };
        let view = app.mode == Mode::View;
        let video = app.catalog.current().is_some_and(|item| item.video) && app.error.is_none();
        let strip_h = if view
            && app.prefs.strip
            && app.catalog.len() > 1
            && show
            && !editing
            && !immersive
            && h >= 500.
        {
            78.
        } else {
            0.
        };
        let bar_h = if !view || !show || (floating && app.video.is_none()) {
            0.
        } else if floating {
            88.
        } else if app.trim.is_some() {
            118.
        } else if app.photo.is_some() {
            if w < 1020. && !app.cropping() {
                103.
            } else {
                62.
            }
        } else if video {
            74.
        } else {
            54.
        };
        let panel_w = if app.info && view && !editing {
            (w * 0.32).clamp(244., 312.)
        } else {
            0.
        };
        let top = rect(0., 0., w, top_h);
        let footer = if floating && bar_h > 0. {
            let width = (w - 32.).min(940.);
            let bottom = (h * 0.04).round().clamp(16., 40.);
            rect(((w - width) / 2.).round(), h - bar_h - bottom, width, bar_h)
        } else {
            rect(0., h - bar_h, w, bar_h)
        };
        let strip = rect(0., footer.y - strip_h, w, strip_h);
        let stage = if immersive && !editing {
            rect(0., 0., w - panel_w, h)
        } else {
            rect(0., top_h, w - panel_w, (strip.y - top_h).max(1.))
        };
        let side = rect(w - panel_w, top_h, panel_w, strip.y - top_h);
        let (image, pinned) = if app.compare.is_some() && view {
            let half = ((stage.w - 1.) * 0.5).floor();
            (
                rect(stage.x + half + 1., stage.y, stage.w - half - 1., stage.h),
                rect(stage.x, stage.y, half, stage.h),
            )
        } else {
            (stage, Rect::default())
        };
        let grid_y = TOP + if w >= 860. { 110. } else { 145. };
        let area = rect(PAD, grid_y, w - 2. * PAD, (h - grid_y - 10.).max(1.));
        let cols = ((area.w + 12.) / (app.prefs.tile as f32 + 12.))
            .round()
            .max(1.) as usize;
        let cell = (area.w + 12.) / cols as f32;
        let row = (cell * 0.69).round() + 38.;
        let total = app.catalog.len().div_ceil(cols) as f32 * row;
        Self {
            screen,
            top,
            stage,
            image,
            pinned,
            footer,
            strip,
            side,
            grid: Grid {
                area,
                cols,
                row,
                cell,
                total,
            },
        }
    }
}

#[derive(Default)]
pub struct Frame {
    pub hits: Vec<Hit>,
    pub thumbs: Vec<Item>,
    pub layout: Layout,
    pub popup: Option<Rect>,
    pub info_height: f32,
}

impl Frame {
    pub fn at(&self, p: Point) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(p))
    }
    pub fn target(&self, action: Action) -> Option<Rect> {
        self.hits
            .iter()
            .find(|h| h.action == action)
            .map(|h| h.rect)
    }
}

struct Ui<'a> {
    c: &'a Canvas,
    app: &'a App,
    frame: Frame,
    enabled: bool,
}

impl Ui<'_> {
    fn layout(&self) -> Layout {
        self.frame.layout
    }
    fn hit(&mut self, r: Rect, action: Action, tip: impl Into<Cow<'static, str>>) -> bool {
        if !self.enabled || r.w <= 0. || r.h <= 0. {
            return false;
        }
        self.frame.hits.push(Hit {
            rect: r,
            action,
            tip: tip.into(),
        });
        let hover = r.contains(self.app.mouse);
        if self.app.focus == Some(action) {
            if matches!(action, Action::Star | Action::Favorites) {
                self.c.ring(r.center(), r.h / 2., 1.5, ACCENT);
            } else {
                self.c.stroke(r.inset(-1.5), 7., 1.5, ACCENT);
            }
        }
        hover
    }
    fn button(&mut self, r: Rect, action: Action, i: Icon, label: &'static str, selected: bool) {
        let hover = self.hit(r, action, label);
        let pressed = self.app.pressed == Some(action) && hover;
        let mut color = if selected {
            ACCENT
        } else if hover {
            INK
        } else {
            SOFT
        };
        let heart = matches!(i, Icon::Heart | Icon::HeartFull);
        if !heart && (pressed || hover || selected) {
            let bg = if action == Action::Close {
                color = 0xffffff;
                0xc53e3d
            } else if pressed {
                LINE
            } else if hover {
                HOVER
            } else {
                SELECTED
            };
            self.c.block(r, 7., bg);
        }
        draw(
            self.c,
            i,
            pt(r.cx(), r.cy() + if pressed { 1. } else { 0. }),
            if heart && hover && !pressed { 21. } else { 19. },
            color,
        );
    }
    fn btn(&mut self, x: f32, cy: f32, action: Action, icon: Icon, label: &'static str, on: bool) {
        self.button(rect(x, cy - 17., 34., 34.), action, icon, label, on);
    }
    fn label_button(
        &mut self,
        r: Rect,
        action: Action,
        icon: Option<Icon>,
        label: &str,
        primary: bool,
        tip: &'static str,
    ) {
        let hover = self.hit(r, action, tip);
        let pressed = self.app.pressed == Some(action) && hover;
        let color = if primary { ON_ACCENT } else { INK };
        let bg = match (primary, hover, pressed) {
            (true, _, true) => 0x52cdbf,
            (true, true, _) => 0x9bf2df,
            (true, _, _) => ACCENT,
            (_, _, true) => LINE,
            (_, true, _) => HOVER,
            _ => RAISED,
        };
        self.c.block(r, 8., bg);
        let cy = r.cy() + if pressed { 1. } else { 0. };
        if let Some(i) = icon {
            let w = (self.c.width(label, 13.5, Medium) + 27.).min(r.w - 12.);
            let x = r.cx() - w / 2.;
            draw(self.c, i, pt(x + 9., cy), 18., color);
            self.c.text(
                rect(x + 26., cy - 12., w - 24., 24.),
                label,
                13.5,
                Medium,
                Left,
                color,
            );
        } else {
            self.c.text(r, label, 13.5, Medium, Center, color);
        }
    }
    fn slider(&mut self, r: Rect, value: f32, action: Action, label: &'static str) {
        let hot = self.hit(r, action, label) || self.app.pressed == Some(action);
        let h = if hot { 5. } else { 3. };
        let pos = r.x + r.w * value.clamp(0., 1.);
        self.c
            .block(rect(r.x, r.cy() - h / 2., r.w, h), h / 2., 0x535961);
        if value > 0. {
            self.c
                .block(rect(r.x, r.cy() - h / 2., pos - r.x, h), h / 2., ACCENT);
        }
        self.c
            .dot(pt(pos, r.cy()), if hot { 6. } else { 4.5 }, ACCENT);
    }
    fn divider(&self, x: f32, y: f32, h: f32) {
        self.c.fill(rect(x, y - h / 2., 1., h), LINE);
    }
    fn modal(&mut self, r: Rect) {
        self.frame.hits.clear();
        self.frame.popup = Some(r);
        self.enabled = true;
    }
    fn edit_button(
        &mut self,
        x: f32,
        cy: f32,
        action: Action,
        icon: Icon,
        label: &'static str,
        tip: &'static str,
    ) {
        let b = rect(x, cy - 16., 82., 32.);
        let hover = self.hit(b, action, tip);
        let down = hover && self.app.pressed == Some(action);
        self.c.block(
            b,
            7.,
            if down {
                0x254341
            } else if hover {
                0x28504c
            } else {
                SELECTED
            },
        );
        let y = cy + if down { 1. } else { 0. };
        draw(self.c, icon, pt(x + 21., y), 17., ACCENT);
        self.c.text(
            rect(x + 37., y - 12., 42., 24.),
            label,
            13.5,
            Medium,
            Left,
            ACCENT,
        );
    }
    fn editor_header(&mut self, r: Rect, right: f32) {
        let cy = r.cy();
        let compact = r.w < 760.;
        let mut left = 14.;
        let width = if compact { 112. } else { 143. };
        let save = rect(right - width, cy - 17., width, 34.);
        let mut title_end = save.x;
        let clip = self.app.trim.is_some();
        self.label_button(
            rect(left, cy - 17., 77., 34.),
            Action::CancelEdit,
            None,
            "Cancel",
            false,
            "Cancel   Esc",
        );
        left += 87.;
        if let Some(trim) = &self.app.trim {
            self.btn(
                left,
                cy,
                Action::ResetTrim,
                Icon::Replay,
                "Reset trim   0",
                false,
            );
            left += 41.;
            if trim.has_audio {
                let b = rect(left, cy - 17., if compact { 90. } else { 122. }, 34.);
                let hot = self.hit(b, Action::KeepAudio, "Include audio in the saved clip");
                if hot {
                    self.c.block(b, 7., HOVER);
                }
                let check = rect(left + 8., cy - 7., 14., 14.);
                if trim.audio {
                    self.c.block(check, 3., ACCENT);
                    draw(self.c, Icon::Check, check.center(), 13., ON_ACCENT);
                } else {
                    self.c.stroke(check, 3., 1.4, SOFT);
                }
                self.c.text(
                    rect(left + 30., b.y, b.w - 32., b.h),
                    if compact { "Audio" } else { "Keep audio" },
                    13.,
                    Medium,
                    Left,
                    SOFT,
                );
                left = b.right();
            }
        } else if let Some(editor) = &self.app.photo {
            for (action, icon, tip, enabled) in [
                (
                    Action::UndoEdit,
                    Icon::Undo,
                    "Undo   Ctrl+Z",
                    editor.can_undo(),
                ),
                (
                    Action::RedoEdit,
                    Icon::Redo,
                    "Redo   Ctrl+Y",
                    editor.can_redo(),
                ),
            ] {
                if enabled {
                    self.btn(left, cy, action, icon, tip, false);
                } else {
                    draw(self.c, icon, pt(left + 17., cy), 19., 0x5c666e);
                }
                left += 39.;
            }
            let wide = save.x - left >= 192.;
            let width = if wide { 168. } else { 78. };
            let copy = rect(save.x - width - 9., save.y, width, save.h);
            self.label_button(
                copy,
                Action::Copy,
                Some(Icon::Copy),
                if wide { "Copy to clipboard" } else { "Copy" },
                false,
                "Copy edited image to clipboard   Ctrl+C",
            );
            title_end = copy.x;
        }
        if title_end - left > 110. {
            let title = self.app.label();
            let w = (title_end - left - 24.).min(self.c.width(&title, 14., Medium) + 10.);
            let start = (r.cx() - w / 2.).clamp(left + 12., (title_end - w - 12.).max(left + 12.));
            self.c
                .text(rect(start, r.y, w, r.h), &title, 14., Medium, Center, INK);
        }
        self.label_button(
            save,
            if clip {
                Action::SaveClip
            } else {
                Action::Export
            },
            (!compact).then_some(Icon::Export),
            "Save a copy",
            true,
            if clip {
                "Save as MP4   Enter"
            } else {
                "Save a copy   Ctrl+S or Enter"
            },
        );
    }
    fn top(&mut self) {
        let l = self.layout();
        let r = l.top;
        let app = self.app;
        if r.h == 0. {
            return;
        }
        let c = self.c;
        let cy = r.cy();
        c.fill(r, if app.fullscreen { 0xef181b1f } else { BAR });
        c.fill(rect(0., r.bottom() - 1., r.w, 1.), 0x292c30);
        let home = app.mode == Mode::Home;
        let view = app.mode == Mode::View;
        let compact = r.w < 820.;
        let mut left = 12.;
        if home {
            c.bitmap(&c.logo, rect(17., cy - 13., 26., 26.), 0, false);
            c.text(
                rect(53., 0., 112., r.h - 1.),
                "OpenPhotos",
                18.5,
                Bold,
                Left,
                INK,
            );
        } else if !app.in_editor() {
            self.btn(left, cy, Action::Home, Icon::Home, "Home", false);
            left += 39.;
            self.btn(
                left,
                cy,
                Action::Open,
                if view { Icon::Folder } else { Icon::Photo },
                "Open file   Ctrl+O",
                false,
            );
            left += 45.;
            if view && app.can_trim() {
                self.divider(left, cy, 18.);
                self.edit_button(
                    left + 13.,
                    cy,
                    Action::Trim,
                    Icon::Trim,
                    "Trim",
                    "Trim video   Ctrl+E",
                );
                left += 108.;
            } else if view && app.can_crop() {
                self.divider(left, cy, 18.);
                self.edit_button(
                    left + 13.,
                    cy,
                    Action::PhotoEdit,
                    Icon::Edit,
                    "Edit",
                    "Edit photo   Ctrl+E",
                );
                left += 108.;
            }
        }
        let mut x = r.w;
        let mut max_rect = Rect::default();
        if !app.fullscreen {
            let (maximize_icon, maximize_tip) = if window::zoomed(app.hwnd) {
                (Icon::Restore, "Restore down")
            } else {
                (Icon::Maximize, "Maximize")
            };
            for (a, i, tip) in [
                (Action::Close, Icon::Close, "Close"),
                (Action::Maximize, maximize_icon, maximize_tip),
                (Action::Minimize, Icon::Minimize, "Minimize"),
            ] {
                x -= 45.;
                let b = rect(x, 0., 45., r.h - 1.);
                if a == Action::Maximize {
                    max_rect = b;
                }
                let hover = self.hit(b, a, tip);
                if hover {
                    c.fill(b, if a == Action::Close { 0xc42b32 } else { HOVER });
                }
                draw(
                    c,
                    i,
                    b.center(),
                    if a == Action::Close { 17. } else { 14.5 },
                    if hover { INK } else { SOFT },
                );
            }
            x -= 8.;
            self.divider(x, cy, 19.);
        }
        x -= 10.;
        if app.in_editor() {
            self.editor_header(r, x);
        } else if home {
            x -= 38.;
            self.btn(x, cy, Action::Settings, Icon::Settings, "Settings", false);
            x -= 38.;
            self.btn(
                x,
                cy,
                Action::Help,
                Icon::Help,
                "Keyboard shortcuts   F1",
                false,
            );
            if !app.recent.is_empty() {
                x -= 38.;
                self.btn(
                    x,
                    cy,
                    Action::Favorites,
                    Icon::Heart,
                    "All favorites   Ctrl+L",
                    false,
                );
            }
        } else {
            x -= 38.;
            self.btn(x, cy, Action::More, Icon::More, "More options", false);
            if view {
                x -= 38.;
                self.btn(x, cy, Action::Info, Icon::Info, "File info   I", app.info);
                if let Some(item) = app.catalog.current()
                    && !item.virtual_image()
                {
                    let star = app.prefs.stars.contains(&item.path);
                    x -= 38.;
                    self.btn(
                        x,
                        cy,
                        Action::Star,
                        if star { Icon::HeartFull } else { Icon::Heart },
                        "Favorite   A",
                        star,
                    );
                    if !compact {
                        x -= 38.;
                        self.btn(
                            x,
                            cy,
                            Action::Trash,
                            Icon::Delete,
                            "Move to Recycle Bin   Del",
                            false,
                        );
                    }
                }
            } else {
                x -= 38.;
                self.btn(
                    x,
                    cy,
                    Action::Favorites,
                    Icon::Heart,
                    "All favorites   Ctrl+L",
                    app.catalog.collection,
                );
                x -= 38.;
                self.btn(
                    x,
                    cy,
                    Action::Folder,
                    Icon::Folder,
                    "Open another folder   Ctrl+Shift+O",
                    false,
                );
            }
            let title = if view { app.label() } else { "Gallery".into() };
            let span = (x - left - 18.).max(1.);
            let width = (c.width(&title, 14., Medium) + 8.).min(span);
            let start = (r.cx() - width / 2.).min(x - width - 8.).max(left);
            c.text(
                rect(start, 0., width, r.h),
                &title,
                14.,
                Medium,
                Center,
                INK,
            );
        }
        if app.popup.is_none() {
            window::chrome(
                if app.fullscreen { 0. } else { r.h },
                self.frame.hits.iter().map(|h| h.rect).collect(),
                max_rect,
            );
        } else {
            window::chrome(0., Vec::new(), Rect::default());
        }
    }
    fn toast(&self) {
        let l = self.layout();
        let (s, _) = match &self.app.toast {
            Some(x) => x,
            None => return,
        };
        let w = (self.c.width(s, 13., Medium) + 34.).min(l.screen.w - 40.);
        let y = if self.app.mode == Mode::View {
            l.strip.y
        } else {
            l.screen.h
        };
        let r = rect(l.screen.cx() - w / 2., y - 60., w, 38.);
        self.c.block(r, 9., 0xf22b3036);
        self.c.stroke(r, 9., 1., 0x464c53);
        self.c.text(r.inset(6.), s, 13., Medium, Center, INK);
    }
    fn tooltip(&self) {
        if self.app.pressed.is_some() {
            return;
        }
        let Some(hit) = self.frame.at(self.app.mouse) else {
            return;
        };
        if hit.tip.is_empty() || !self.app.show_tip {
            return;
        }
        let r = hit.rect;
        let c = self.c;
        let w = (c.width(&hit.tip, 12.5, Medium) + 22.).min(self.layout().screen.w - 16.);
        let x = (r.cx() - w * 0.5).clamp(8., (self.layout().screen.w - w - 8.).max(8.));
        let y = if r.y > 48. {
            r.y - 38.
        } else {
            r.bottom() + 9.
        };
        let tip = rect(x, y, w, 30.);
        c.block(tip, 6., 0xfb363a41);
        c.stroke(tip, 6., 1., 0x535760);
        c.text(tip.inset(4.), &hit.tip, 12.5, Medium, Center, INK);
    }
}

pub fn paint(c: &Canvas, app: &App) -> Frame {
    let layout = Layout::new(app, c.area());
    let mut ui = Ui {
        c,
        app,
        frame: Frame {
            layout,
            ..Default::default()
        },
        enabled: app.popup.is_none(),
    };
    if layout.top.h == 0. {
        window::chrome(0., Vec::new(), Rect::default());
    }
    match app.mode {
        Mode::Home => ui.home(),
        Mode::Grid => ui.gallery(),
        Mode::View => ui.viewer(),
    }
    ui.top();
    if let Some(popup) = &app.popup {
        ui.panel(popup);
    }
    ui.toast();
    ui.tooltip();
    ui.frame
}

pub fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut size = n as f64;
    let mut unit = "KB";
    for u in ["KB", "MB", "GB", "TB"] {
        size /= 1024.;
        unit = u;
        if size < 1024. {
            break;
        }
    }
    if size < 100. {
        format!("{size:.1} {unit}")
    } else {
        format!("{size:.0} {unit}")
    }
}

pub fn time(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_labels_and_file_sizes() {
        assert_eq!(Filter::All.label(), "All");
        assert_eq!(Filter::Stars.label(), "Favorites");
        assert_eq!(Order::Name.label(), "Name");
        assert_eq!(Aspect::Free.label(false), "Free");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(2_621_440), "2.5 MB");
    }
}
