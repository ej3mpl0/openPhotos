use super::*;
use crate::{
    geometry::rect,
    render::ink::{Cache, Drawing, Stroke, Tool},
};
use std::collections::VecDeque;

const WHOLE: Rect = rect(0., 0., 1., 1.);
const HISTORY: usize = 80;
pub const PALETTE: [(u32, &str); 8] = [
    (0xff5d5d, "Red"),
    (0xff9b48, "Orange"),
    (0xffdc50, "Yellow"),
    (0x4bddab, "Green"),
    (0x479cff, "Blue"),
    (0xb187ff, "Purple"),
    (0xffffff, "White"),
    (0x121417, "Black"),
];

#[derive(Clone, PartialEq)]
pub struct State {
    pub drawing: Drawing,
    pub turns: u8,
    pub crop: Rect,
    pub aspect: Aspect,
    pub vertical: bool,
}

impl State {
    pub fn selection(&self) -> Option<Rect> {
        (self.crop != WHOLE).then_some(self.crop)
    }
    fn rotate(&mut self, clockwise: bool) {
        let size = self.drawing.size.turned(self.turns);
        let turn = if clockwise { 1 } else { 3 };
        self.crop = Region::fraction(self.crop, size)
            .rotate(size, turn)
            .relative(size.turned(turn));
        self.turns = (self.turns + turn) % 4;
        self.vertical = !self.vertical;
    }
}

pub struct PhotoEditor {
    pub state: State,
    pub cropping: bool,
    pub tool: Tool,
    pub swatch: usize,
    pub width: f32,
    pub active: Option<Stroke>,
    pub cache: Cache,
    original: View,
    undo: VecDeque<State>,
    redo: Vec<State>,
    before_drag: Option<State>,
}

impl PhotoEditor {
    fn new(size: Size, view: View, cropping: bool) -> Self {
        let oriented = size.turned(view.turns);
        Self {
            state: State {
                drawing: Drawing {
                    size,
                    marks: Vec::new(),
                },
                turns: view.turns,
                crop: WHOLE,
                aspect: Aspect::Free,
                vertical: oriented.h > oriented.w,
            },
            cropping,
            tool: Tool::Pen,
            swatch: 0,
            width: (size.edge() as f32 / 220.).round().clamp(2., 64.),
            active: None,
            cache: Cache::default(),
            original: view,
            undo: VecDeque::new(),
            redo: Vec::new(),
            before_drag: None,
        }
    }

    pub fn modified(&self) -> bool {
        self.state.turns != self.original.turns
            || self.state.crop != WHOLE
            || !self.state.drawing.marks.is_empty()
            || self.active.is_some()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn max_width(&self) -> f32 {
        (self.state.drawing.size.edge() as f32 / 22.)
            .round()
            .clamp(24., 256.)
    }
    pub fn thickness(&self) -> f32 {
        self.width * if self.tool == Tool::Marker { 3. } else { 1. }
    }

    fn record(&mut self, previous: State) {
        if self.state != previous {
            if self.undo.len() == HISTORY {
                self.undo.pop_front();
            }
            self.undo.push_back(previous);
            self.redo.clear();
        }
    }

    fn restore(&mut self, undo: bool) {
        if undo {
            if let Some(previous) = self.undo.pop_back() {
                self.redo.push(std::mem::replace(&mut self.state, previous));
            }
        } else if let Some(next) = self.redo.pop() {
            self.undo
                .push_back(std::mem::replace(&mut self.state, next));
        }
    }

    // Work in unrotated original pixels. Pan, crop, rotate and DPI changes only
    // alter the mapping into the window, never the saved points or brush size.
    fn image_point(&self, image: Rect, at: Point) -> Point {
        let (x, y) = (
            image.fraction(at.x),
            ((at.y - image.y) / image.h).clamp(0., 1.),
        );
        let p = match self.state.turns {
            1 => pt(y, 1. - x),
            2 => pt(1. - x, 1. - y),
            3 => pt(1. - y, x),
            _ => pt(x, y),
        };
        let size = self.state.drawing.size;
        pt(p.x * size.w as f32, p.y * size.h as f32)
    }

    fn region(&self) -> Region {
        let size = self.state.drawing.size.turned(self.state.turns);
        Region::fraction(
            if self.cropping {
                WHOLE
            } else {
                self.state.crop
            },
            size,
        )
    }

    /// View::bounds applies the turn, so give it the selection before rotation.
    pub fn view_size(&self) -> Size {
        self.region().size.turned(self.state.turns)
    }

    pub fn placement(&self, view: View, area: Rect, dpi: f32) -> (Rect, Rect) {
        let area = if self.cropping && area.w.min(area.h) > 40. {
            area.inset(13.)
        } else {
            area
        };
        let visible = view.bounds(area, self.view_size(), dpi);
        let region = self.region();
        let size = self.state.drawing.size.turned(view.turns);
        let scale = visible.w / region.size.w as f32;
        let full = rect(
            visible.x - region.x as f32 * scale,
            visible.y - region.y as f32 * scale,
            size.w as f32 * scale,
            size.h as f32 * scale,
        );
        (full, visible)
    }

    pub(super) fn begin_drag(&mut self) {
        self.before_drag = Some(self.state.clone());
    }

    pub(super) fn mark(&mut self, c: &Canvas, image: Rect, at: Point) {
        let p = self.image_point(image, at);
        if self.tool == Tool::Eraser {
            let radius = 7. * self.state.drawing.size.turned(self.state.turns).w as f32 / image.w;
            if let Some(i) = self.cache.hit(c, &self.state.drawing, p, radius) {
                self.state.drawing.marks.remove(i);
            }
        } else if let Some(stroke) = &mut self.active {
            stroke.push(p);
        } else {
            self.active = Some(Stroke {
                tool: self.tool,
                color: PALETTE[self.swatch].0,
                width: self.thickness(),
                points: vec![p],
            });
        }
    }

    pub(super) fn finish_drag(&mut self) {
        if let Some(stroke) = self.active.take() {
            self.state.drawing.marks.push(Arc::new(stroke));
        }
        if let Some(previous) = self.before_drag.take() {
            self.record(previous);
        }
    }

    fn change_crop(&mut self, action: Action) -> bool {
        use Action::*;
        let s = &mut self.state;
        let size = s.drawing.size.turned(s.turns);
        let vertical = s.vertical ^ (action == SwapRatio);
        let aspect = match action {
            Ratio(aspect) => aspect,
            ResetCrop => Aspect::Free,
            _ => s.aspect,
        };
        if !aspect.available(size, vertical) {
            return false;
        }
        if action == ResetCrop {
            s.crop = WHOLE;
        } else if aspect != Aspect::Free {
            s.crop = aspect.centered(size, vertical);
        }
        s.aspect = aspect;
        s.vertical = vertical;
        true
    }
}

impl App {
    pub(super) fn start_photo_edit(&mut self, cropping: bool) {
        if !self.can_crop() || self.editing.is_some() {
            return;
        }
        let Some(size) = self.current_size() else {
            return;
        };
        self.photo = Some(Box::new(PhotoEditor::new(size, self.view, cropping)));
        self.view.fit();
        self.slideshow = false;
        self.slide_timer();
        self.focus = None;
        self.toast = None;
        self.controls = true;
        self.hide_at = None;
        self.depot.request_details(Vec::new());
        self.upgrade_at = Some(after(110));
    }

    pub(super) fn leave_editor(&mut self) {
        if let Some(editor) = self.photo.take() {
            self.view = editor.original;
            self.upgrade_at = Some(after(110));
            self.focus = None;
            self.activity();
        } else {
            self.leave_trim();
        }
    }

    pub(super) fn photo_action(&mut self, action: Action) {
        use Action::*;
        let Some(editor) = &mut self.photo else {
            return;
        };
        editor.finish_drag();
        let previous = matches!(
            action,
            ClearInk | Turn | TurnLeft | Ratio(_) | SwapRatio | ResetCrop
        )
        .then(|| editor.state.clone());
        let mut fit = false;
        match action {
            Crop | Draw => {
                editor.cropping = action == Crop;
                fit = true;
            }
            Brush(tool) => {
                editor.tool = tool;
                fit = editor.cropping;
                editor.cropping = false;
            }
            Swatch(n) if (n as usize) < PALETTE.len() => {
                editor.swatch = n as usize;
                if matches!(editor.tool, Tool::Eraser | Tool::Pan) {
                    editor.tool = Tool::Pen;
                }
            }
            ClearInk => editor.state.drawing.marks.clear(),
            Turn | TurnLeft => {
                editor.state.rotate(action == Turn);
                fit = true;
            }
            UndoEdit | RedoEdit => {
                let (crop, turns) = (editor.state.crop, editor.state.turns);
                editor.restore(action == UndoEdit);
                fit = crop != editor.state.crop || turns != editor.state.turns;
            }
            Ratio(_) | SwapRatio | ResetCrop if editor.cropping => {
                if !editor.change_crop(action) {
                    self.toast("The image is too small for this aspect ratio");
                    return;
                }
            }
            _ => return,
        }
        if let Some(previous) = previous {
            editor.record(previous);
        }
        if fit {
            self.view.turns = editor.state.turns;
            self.view.fit();
            self.depot.request_details(Vec::new());
            self.upgrade_at = Some(after(110));
        }
    }

    pub fn placement(&self, area: Rect, size: Size, dpi: f32) -> (Rect, Rect) {
        if let Some(editor) = &self.photo {
            return editor.placement(self.view, area, dpi);
        }
        let bounds = self.view.bounds(area, size, dpi);
        (bounds, bounds)
    }

    pub fn cropping(&self) -> bool {
        self.photo.as_ref().is_some_and(|p| p.cropping)
    }
}
