use super::*;
use crate::app::PALETTE;

impl Ui<'_> {
    pub(super) fn rotate_button(&mut self, x: f32, cy: f32, labeled: bool) {
        let b = rect(x, cy - 17., if labeled { 86. } else { 34. }, 34.);
        let key_swaps_crop = self.app.photo.as_ref().is_some_and(|p| {
            p.cropping && !matches!(p.state.aspect, Aspect::Free | Aspect::Square)
        });
        let tip = if key_swaps_crop {
            "Rotate clockwise 90°"
        } else {
            "Rotate clockwise 90°   R"
        };
        let hover = self.hit(b, Action::Turn, tip);
        let down = hover && self.app.pressed == Some(Action::Turn);
        if hover {
            self.c.block(b, 7., if down { LINE } else { HOVER });
        }
        let color = if hover { INK } else { SOFT };
        let y = if down { cy + 1. } else { cy };
        draw(self.c, Icon::Rotate, pt(x + 17., y), 20.5, color);
        if labeled {
            self.c.text(
                rect(x + 33., y - 13., 49., 26.),
                "Rotate",
                13.,
                Medium,
                Left,
                color,
            );
        }
    }

    pub(super) fn editor_controls(&mut self, r: Rect) {
        let Some(editor) = &self.app.photo else {
            return;
        };
        let c = self.c;
        let split = r.h > 80.;
        let cy = if split { r.y + 25. } else { r.cy() };
        let narrow = r.w < 680.;
        let tab = if narrow { 64. } else { 80. };
        let mut x = 14.;
        for (action, label, icon, selected) in [
            (Action::Draw, "Draw", Icon::Pen, !editor.cropping),
            (Action::Crop, "Crop", Icon::Crop, editor.cropping),
        ] {
            let b = rect(x, cy - 17., tab - 3., 34.);
            let hot = self.hit(
                b,
                action,
                if action == Action::Draw {
                    "Draw   D"
                } else {
                    "Crop   X"
                },
            );
            if selected || hot {
                c.block(b, 7., if selected { SELECTED } else { HOVER });
            }
            let color = if selected { ACCENT } else { SOFT };
            let mut t = b;
            if !narrow {
                draw(c, icon, pt(x + 18., cy), 17., color);
                t.x += 21.;
                t.w -= 23.;
            }
            c.text(t, label, 13.5, Medium, Center, color);
            x += tab;
        }
        self.divider(x + 7., cy, 19.);
        x += 17.;
        let labeled = if editor.cropping || split {
            r.w >= 680.
        } else {
            r.w >= 1100.
        };
        self.rotate_button(x, cy, labeled);
        x += if labeled { 92. } else { 40. };
        if editor.cropping {
            let state = &editor.state;
            let unit = ((r.w - x - 112.) / 5.).clamp(43., 64.);
            let mut pos = x.max(r.cx() - 2.5 * unit);
            for (i, ratio) in Aspect::ALL.into_iter().enumerate() {
                let b = rect(pos, cy - 16., unit - 2., 32.);
                let hot = self.hit(
                    b,
                    Action::Ratio(ratio),
                    [
                        "Free   1",
                        "Square   2",
                        "Classic   3",
                        "Print   4",
                        "Widescreen   5",
                    ][i],
                );
                let selected = state.aspect == ratio;
                if selected || hot {
                    c.block(b, 7., if selected { SELECTED } else { HOVER });
                }
                c.text(
                    b,
                    ratio.label(state.vertical),
                    13.5,
                    Medium,
                    Center,
                    if selected { ACCENT } else { SOFT },
                );
                pos += unit;
            }
            if !matches!(state.aspect, Aspect::Free | Aspect::Square) {
                self.btn(
                    pos + 4.,
                    cy,
                    Action::SwapRatio,
                    Icon::Swap,
                    "Swap width and height   R",
                    false,
                );
            }
            self.btn(
                r.right() - 49.,
                cy,
                Action::ResetCrop,
                Icon::Replay,
                "Reset crop   0",
                false,
            );
            return;
        }
        let tools = [
            (Tool::Pen, Icon::Pen, "Pen   B"),
            (Tool::Marker, Icon::Marker, "Highlighter   M"),
            (Tool::Arrow, Icon::Arrow, "Arrow   A"),
            (Tool::Box, Icon::Box, "Rectangle"),
            (Tool::Oval, Icon::Oval, "Ellipse"),
            (Tool::Eraser, Icon::Eraser, "Erase a stroke   E"),
            (Tool::Pan, Icon::Pan, "Pan   H"),
        ];
        let spacing = if split { 40. } else { 38. };
        let group = tools.len() as f32 * spacing;
        let palette = 28. * PALETTE.len() as f32;
        let width = 151.;
        x = if split {
            r.right() - group - 13.
        } else {
            (x + 19.).max(r.cx() - (group + palette + width) / 2. + 48.)
        };
        for (tool, icon, tip) in tools {
            self.btn(x, cy, Action::Brush(tool), icon, tip, editor.tool == tool);
            x += spacing;
        }
        let cy = if split {
            x = 17.;
            r.bottom() - 27.
        } else {
            self.divider(x + 7., cy, 19.);
            x += 19.;
            cy
        };
        for (i, (color, name)) in PALETTE.iter().enumerate() {
            let b = rect(x, cy - 15., 28., 30.);
            let hot = self.hit(b, Action::Swatch(i as u8), *name);
            let selected = editor.swatch == i;
            let radius = if hot { 10. } else { 9. };
            c.dot(b.center(), radius, *color);
            if selected || *color == 0x121417 {
                c.ring(
                    b.center(),
                    if selected { 12. } else { radius },
                    if selected { 1.7 } else { 1. },
                    if selected { INK } else { MUTED },
                );
            }
            x += 28.;
        }
        self.divider(x + 10., cy, 19.);
        x += 29.;
        let slider = rect(
            x,
            cy - 13.,
            if split {
                (r.w - x - 160.).clamp(80., 146.)
            } else {
                91.
            },
            26.,
        );
        self.slider(
            slider,
            (editor.width - 1.) / (editor.max_width() - 1.),
            Action::InkWidth,
            "Stroke width",
        );
        c.text(
            rect(slider.right() + 13., cy - 12., 55., 24.),
            &format!("{:.0} px", editor.thickness()),
            12.5,
            Medium,
            Left,
            SOFT,
        );
        self.btn(
            r.right() - 88.,
            cy,
            Action::Fit,
            Icon::Fit,
            "Fit to window   F",
            false,
        );
        if editor.state.drawing.marks.is_empty() {
            draw(c, Icon::Delete, pt(r.right() - 32., cy), 19., 0x5c666e);
        } else {
            self.btn(
                r.right() - 49.,
                cy,
                Action::ClearInk,
                Icon::Delete,
                "Clear all strokes",
                false,
            );
        }
    }
}
