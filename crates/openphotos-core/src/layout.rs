//! Window layout in DIPs. Matches the Windows viewer measurements.
use crate::geometry::{Rect, rect};

pub const TOP: f32 = 52.;
const PAD: f32 = 26.;

#[derive(Clone, Copy, Debug)]
pub struct LayoutInput {
    pub width: f32,
    pub height: f32,
    pub fullscreen: bool,
    pub view: bool,
    pub editing: bool,
    pub controls: bool,
    pub video: bool,
    pub error: bool,
    pub strip: bool,
    pub catalog_len: usize,
    pub trim: bool,
    pub photo_edit: bool,
    pub cropping: bool,
    pub info: bool,
    pub compare: bool,
    pub tile: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Grid {
    pub area: Rect,
    pub cols: usize,
    pub row: f32,
    pub cell: f32,
    pub total: f32,
}

#[derive(Clone, Copy, Debug, Default)]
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

impl Layout {
    pub fn compute(input: LayoutInput) -> Self {
        let (w, h) = (input.width, input.height);
        let screen = rect(0., 0., w, h);
        let immersive = input.fullscreen && input.view;
        let show = input.editing || !immersive || input.controls;
        let top_h = if show { TOP } else { 0. };
        let strip_h = if input.view
            && input.strip
            && input.catalog_len > 1
            && show
            && !input.editing
            && !immersive
            && h >= 500.
        {
            78.
        } else {
            0.
        };
        let video = input.video && !input.error;
        let bar_h = if !input.view || !show {
            0.
        } else if input.trim {
            118.
        } else if input.photo_edit {
            if w < 1020. && !input.cropping {
                103.
            } else {
                62.
            }
        } else if video {
            74.
        } else {
            54.
        };
        let panel_w = if input.info && input.view && !input.editing {
            (w * 0.32).clamp(244., 312.)
        } else {
            0.
        };
        let top = rect(0., 0., w, top_h);
        let footer = rect(0., h - bar_h, w, bar_h);
        let strip = rect(0., footer.y - strip_h, w, strip_h);
        let stage = if immersive && !input.editing {
            rect(0., 0., w - panel_w, h)
        } else {
            rect(0., top_h, w - panel_w, (strip.y - top_h).max(1.))
        };
        let side = rect(w - panel_w, top_h, panel_w, strip.y - top_h);
        let (image, pinned) = if input.compare && input.view {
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
        let tile = input.tile.max(1) as f32;
        let cols = ((area.w + 12.) / (tile + 12.)).round().max(1.) as usize;
        let cell = (area.w + 12.) / cols as f32;
        let row = (cell * 0.69).round() + 38.;
        let total = input.catalog_len.div_ceil(cols) as f32 * row;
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

    pub fn arrow(self, side: isize) -> Rect {
        let x = if side < 0 {
            self.image.x + 12.
        } else {
            self.image.right() - 52.
        };
        rect(x, self.image.cy() - 22., 40., 44.)
    }
}

/// Photo footer zoom cluster, matching the Windows viewer.
pub fn photo_zoom_origin(footer: Rect, has_size: bool) -> Option<(f32, f32, bool, bool)> {
    if !has_size {
        return None;
    }
    let compact = footer.w < 780.;
    let label_rotate = footer.w >= 900.;
    let controls = if compact {
        232.
    } else if label_rotate {
        370.
    } else {
        318.
    };
    let x = (footer.cx() - controls / 2.).round();
    Some((x, footer.cy(), compact, label_rotate))
}

pub fn video_transport(footer: Rect) -> (Rect, Rect, Rect, Rect) {
    let cy = footer.y + 45.;
    let cx = footer.cx();
    let seek = rect(22., footer.y + 2., footer.w - 44., 20.);
    let back = rect(cx - 55. - 20., cy - 20., 40., 40.);
    let play = rect(cx - 20., cy - 20., 40., 40.);
    let ahead = rect(cx + 55. - 20., cy - 20., 40., 40.);
    (seek, back, play, ahead)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Size, View};

    fn viewer(scale_note: &str) -> LayoutInput {
        let _ = scale_note;
        LayoutInput {
            width: 1260.,
            height: 840.,
            fullscreen: false,
            view: true,
            editing: false,
            controls: true,
            video: false,
            error: false,
            strip: false,
            catalog_len: 1,
            trim: false,
            photo_edit: false,
            cropping: false,
            info: false,
            compare: false,
            tile: 180,
        }
    }

    #[test]
    fn square_photo_matches_reference_window() {
        let layout = Layout::compute(viewer("1x"));
        assert_eq!(layout.image.w, 1260.);
        assert_eq!(layout.image.h, 734.);
        assert_eq!(layout.image.y, 52.);
        let size = Size::new(1024, 1024);
        let view = View::default();
        let fit = view.bounds(layout.image, size, 1.);
        assert!((fit.w - 734.).abs() < 0.01);
        assert!((fit.h - 734.).abs() < 0.01);
        assert!((fit.x - 263.).abs() < 0.01);
        assert!((fit.y - 52.).abs() < 0.01);
        assert!((view.scale(layout.image, size, 1.) * 100. - 71.679).abs() < 0.1);

        let retina = view.bounds(layout.image, size, 2.);
        assert!((retina.w - 512.).abs() < 0.01);
        assert!((retina.h - 512.).abs() < 0.01);
        assert!((retina.x - 374.).abs() < 0.01);
        assert!((retina.y - 163.).abs() < 0.01);
        assert_eq!(view.scale(layout.image, size, 2.), 1.);
    }

    #[test]
    fn video_controls_match_reference_window() {
        let mut input = viewer("video");
        input.video = true;
        let layout = Layout::compute(input);
        assert_eq!(layout.footer.y, 766.);
        let (seek, back, play, ahead) = video_transport(layout.footer);
        assert_eq!((seek.x, seek.y, seek.w, seek.h), (22., 768., 1216., 20.));
        assert_eq!((back.cx(), back.cy()), (575., 811.));
        assert_eq!((play.cx(), play.cy()), (630., 811.));
        assert_eq!((ahead.cx(), ahead.cy()), (685., 811.));
    }
}
