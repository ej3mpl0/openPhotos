use super::*;
use crate::{
    media::image::{self, Content},
    render::Bitmap,
};

pub fn artwork(c: &Canvas) -> Option<[Bitmap; 2]> {
    let decode = |jpg: &[u8]| {
        let p = image::memory(jpg).ok()?;
        let Content::Pixels(data) = p.content else {
            return None;
        };
        c.upload(p.size, &data).ok()
    };
    Some([
        decode(include_bytes!("../../assets/monument.jpg"))?,
        decode(include_bytes!("../../assets/braies.jpg"))?,
    ])
}

impl Ui<'_> {
    pub(super) fn home(&mut self) {
        let c = self.c;
        let l = self.layout();
        let screen = l.screen;
        let w = screen.w;
        let history = !self.app.recent.is_empty();
        let compact = screen.h < 600.;
        let bottom = if history {
            (screen.h * 0.34)
                .clamp(170., 300.)
                .min(screen.h - TOP - 204.)
        } else if compact {
            56.
        } else {
            82.
        };
        let area = rect(0., TOP, w, (screen.h - TOP - bottom).max(190.));
        c.gradient(
            area,
            pt(0., 0.),
            pt(0., area.bottom()),
            &[(0., 0x13181d), (1., BG)],
        );
        if let Some(images) = &self.app.artwork {
            prints(c, area, images);
        }
        let x = (w * 0.075).clamp(34., 130.);
        let paste = area.h >= 230.;
        let y = area.cy()
            - if compact {
                if paste { 92. } else { 72. }
            } else if paste {
                114.
            } else {
                91.
            };
        // Keep the longer English title clear of the prints in narrow windows.
        let heading = if w < 980. || compact { 34. } else { 46. };
        c.text(
            rect(x - 2., y, w - x * 2., heading + 16.),
            "Photos and videos",
            heading,
            Display,
            Left,
            INK,
        );
        let caption = y + heading + if compact { 13. } else { 22. };
        c.text(
            rect(x, caption, w - x * 2., 26.),
            "Drop a file or folder here",
            if compact { 14. } else { 16. },
            Regular,
            Left,
            SOFT,
        );
        let actions = caption + if compact { 41. } else { 58. };
        let h = if compact { 38. } else { 44. };
        self.label_button(
            rect(x, actions, 154., h),
            Action::Open,
            Some(Icon::Photo),
            "Open file",
            true,
            "Ctrl+O",
        );
        self.label_button(
            rect(x + 165., actions, 157., h),
            Action::Folder,
            Some(Icon::Folder),
            "Open folder",
            false,
            "Ctrl+Shift+O",
        );
        if paste {
            self.paste_link(rect(x, actions + h + 16., 234., 32.));
        }
        let base = area.bottom();
        if history {
            let y = base + if compact { 0. } else { 14. };
            c.text(
                rect(x, y, 230., 30.),
                "Recent files",
                19.,
                Display,
                Left,
                INK,
            );
            let clear = rect(w - x - 128., y, 128., 30.);
            let hover = self.hit(clear, Action::Forget, "Clear recent files in OpenPhotos");
            c.text(
                clear,
                "Clear history",
                13.,
                Medium,
                Right,
                if hover { ACCENT } else { MUTED },
            );
            let cols = (((w - 2. * x + 16.) / 196.).floor() as usize).clamp(2, 8);
            let cell = (w - 2. * x + 16.) / cols as f32;
            let h = (screen.h - y - 96.).min((cell - 16.) * 0.62).max(38.);
            for (i, file) in self.app.recent.iter().take(cols).enumerate() {
                let r = rect(x + cell * i as f32, y + 43., cell - 16., h);
                let name = file.name();
                let hover = self.hit(
                    rect(r.x, r.y, r.w, r.h + 35.),
                    Action::Recent(i),
                    file.path.to_string_lossy().into_owned(),
                );
                self.thumb(file, r, 8.);
                if hover {
                    c.stroke(r.inset(-2.), 10., 1.5, ACCENT);
                }
                c.text(
                    rect(r.x, r.bottom() + 5., r.w, 24.),
                    &name,
                    13.5,
                    Medium,
                    Left,
                    if hover { ACCENT } else { SOFT },
                );
            }
        } else {
            let cy = base + bottom * 0.43;
            if !paste {
                self.paste_link(rect(x, cy - 16., 236., 32.));
            } else {
                let favorites = rect(x, cy - 16., 218., 32.);
                let hot = self.hit(favorites, Action::Favorites, "All favorites");
                let color = if hot { ACCENT } else { MUTED };
                draw(c, Icon::Heart, pt(x + 10., cy), 18., color);
                c.text(
                    rect(x + 28., cy - 14., 68., 28.),
                    "Favorites",
                    13.5,
                    Medium,
                    Left,
                    color,
                );
                self.keycap(rect(x + 102., cy - 11., 53., 22.), "Ctrl+L");
            }
            if w > 610. {
                let keys = rect(w - x - 134., cy - 16., 134., 32.);
                let hover = self.hit(keys, Action::Help, "Keyboard shortcuts");
                let color = if hover { ACCENT } else { MUTED };
                draw(c, Icon::Keyboard, pt(keys.x + 10., cy), 19., color);
                c.text(
                    rect(keys.x + 28., cy - 14., 110., 28.),
                    "Shortcuts",
                    13.5,
                    Medium,
                    Left,
                    color,
                );
                self.keycap(rect(w - x - 31., cy - 11., 31., 22.), "F1");
            }
        }
    }

    fn paste_link(&mut self, r: Rect) {
        let hot = self.hit(r, Action::Paste, "Paste a screenshot, image, or file");
        let color = if hot { ACCENT } else { SOFT };
        draw(self.c, Icon::Paste, pt(r.x + 9., r.cy()), 17., color);
        self.c.text(
            rect(r.x + 26., r.y, 151., r.h),
            "Paste from clipboard",
            13.,
            Medium,
            Left,
            color,
        );
        self.keycap(rect(r.x + 177., r.cy() - 11., 53., 22.), "Ctrl+V");
    }
}

/// Two prints, drawn directly from the embedded JPEGs at the window's DPI.
fn prints(c: &Canvas, area: Rect, images: &[Bitmap; 2]) {
    let margin = (area.w * 0.075).clamp(34., 130.);
    let avail = area.w - (margin + 350.).max(area.w * 0.46) - margin * 0.7;
    let scale = (avail / 568.).min(area.h / 465.).min(1.42);
    if scale < 0.44 {
        return;
    }
    let center = pt(area.right() - margin - avail * 0.5, area.cy() - 3.);
    let paper = |bitmap: &Bitmap, dx: f32, dy: f32, w: f32, degrees: f32| {
        let w = w * scale;
        let size = pt(w, 0.75 * w);
        let r = rect(
            center.x + dx * scale - size.x / 2.,
            center.y + dy * scale - size.y / 2.,
            size.x,
            size.y,
        );
        let radius = 13. * scale;
        c.rotated(r.center(), degrees, || {
            for i in (0..12).rev() {
                let d = (i as f32) * 1.9 * scale;
                let down = rect(r.x, r.y + 14. * scale, r.w, r.h);
                c.block(down.inset(-d), radius + d, 0x0b000000);
            }
            c.block(r, radius, 0xf5f6f1);
            let inside = r.inset(6. * scale);
            c.with_round_clip(inside, radius * 0.62, || c.thumb(bitmap, inside));
        });
    };
    c.clip(area);
    c.glow(center, 470. * scale, 310. * scale, 0x382e9795);
    c.glow(
        pt(center.x + 120. * scale, center.y - 70. * scale),
        345. * scale,
        238. * scale,
        0x223281be,
    );
    paper(&images[0], 92., -44., 335., 10.);
    paper(&images[1], -64., 40., 392., -6.);
    c.unclip();
}
