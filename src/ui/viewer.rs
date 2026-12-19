use super::*;
use crate::{geometry::Size, media::image::Region, preferences::Backdrop};

impl Ui<'_> {
    pub(super) fn viewer(&mut self) {
        let c = self.c;
        let app = self.app;
        let l = self.layout();
        c.fill(
            l.stage,
            match app.prefs.backdrop {
                Backdrop::White => 0xffffff,
                _ => MAT,
            },
        );
        if let Some(item) = &app.compare {
            self.media(item, l.pinned, true);
            c.fill(rect(l.pinned.right(), l.stage.y, 1., l.stage.h), LINE);
        }
        if let Some(item) = app.catalog.current() {
            self.media(item, l.image, false);
        }
        if l.side.w > 0. {
            self.sidebar(l.side);
        }
        if l.footer.h == 0. {
            return;
        }
        if l.strip.h > 0. {
            self.strip(l.strip);
        }
        let r = l.footer;
        c.fill(r, if app.fullscreen { 0xf115181b } else { BAR });
        if app.video.is_some() {
            self.video_controls(r);
        } else if app.crop.is_some() {
            let cy = r.cy();
            let mut x = 18.;
            if r.w >= 750. {
                for (i, aspect) in Aspect::ALL.into_iter().enumerate() {
                    let b = rect(x, cy - 16., 54., 32.);
                    let active = app.aspect == aspect;
                    let hot = self.hit(
                        b,
                        Action::Ratio(aspect),
                        [
                            "Libre   1",
                            "Cuadrado   2",
                            "Clásico   3",
                            "Fotografía   4",
                            "Panorámico   5",
                        ][i],
                    );
                    if active || hot {
                        c.block(b, 7., if active { SELECTED } else { HOVER });
                    }
                    c.text(
                        b,
                        aspect.label(app.vertical),
                        13.5,
                        Medium,
                        Center,
                        if active { ACCENT } else { SOFT },
                    );
                    x += 56.;
                }
            } else {
                self.label_button(
                    rect(x, cy - 17., 102., 34.),
                    Action::Ratio(app.aspect.next()),
                    Some(Icon::Crop),
                    app.aspect.label(app.vertical),
                    false,
                    "Cambiar proporción   1–5",
                );
                x += 108.;
            }
            if !matches!(app.aspect, Aspect::Square | Aspect::Free) {
                self.btn(
                    x,
                    cy,
                    Action::SwapRatio,
                    Icon::Rotate,
                    "Intercambiar ancho y alto   R",
                    false,
                );
            }
            self.btn(
                x + 40.,
                cy,
                Action::ResetCrop,
                Icon::Replay,
                "Restablecer recorte   0",
                false,
            );
            if r.w >= 990. {
                c.text(
                    rect(x + 99., r.y, r.w - x - 420., r.h),
                    "Arrastra para recortar",
                    13.,
                    Regular,
                    Left,
                    MUTED,
                );
            }
            self.label_button(
                rect(r.right() - 314., cy - 18., 115., 36.),
                Action::CancelCrop,
                None,
                "Cancelar",
                false,
                "Esc",
            );
            self.label_button(
                rect(r.right() - 186., cy - 18., 168., 36.),
                Action::Export,
                Some(Icon::Export),
                "Guardar copia",
                true,
                "Intro",
            );
        } else {
            self.photo_controls(r);
        }
        if app.catalog.len() > 1
            && app.crop.is_none()
            && app.controls
            && r.w > 650.
            && app.compare.is_none()
        {
            for (side, i, tip) in [
                (-1, Icon::Prev, "Anterior   ←"),
                (1, Icon::Next, "Siguiente   →"),
            ] {
                let a = Action::Step(side);
                let b = l.arrow(side);
                if l.near_arrow(app.mouse) == Some(side) || app.focus == Some(a) {
                    let hover = self.hit(b, a, tip);
                    c.block(b, 12., if hover { 0xe52c3036 } else { 0x9e17191c });
                    draw(c, i, b.center(), 24., INK);
                }
            }
        }
    }

    fn media(&self, item: &Item, area: Rect, pinned: bool) {
        let c = self.c;
        let app = self.app;
        c.clip(area);
        let source = app.depot.image(item);
        let video = app.video.as_ref().filter(|_| item.video && !pinned);
        let size = app.size_of(item);
        let dest = size.map(|s| app.view.bounds(area, s, c.dpi));
        let on_white = app.prefs.backdrop == Backdrop::White;
        let text = if on_white { BG } else { INK };
        if let (Some(size), Some(dest)) = (size, dest) {
            if app.prefs.backdrop == Backdrop::Checks && !item.video {
                self.checker(dest.intersect(area));
            }
            let z = app.view.scale(area, size, c.dpi);
            let turns = app.view.turns;
            if let Some(frame) = video.and_then(|v| v.frame()) {
                c.bitmap(frame, dest, turns, false);
            } else if !pinned
                && let Some(bitmap) = app.animation.as_ref().and_then(|a| a.image.as_ref())
            {
                c.bitmap(bitmap, dest, turns, z > 1.35);
            } else if let Some(image) = source {
                // Paint the viewport exactly once, including translucent pixels.
                // During a long pan the preview bridges the gap until the new tile arrives.
                let visible = dest.intersect(area);
                let tile = app.depot.detail(item).and_then(|(region, detail)| {
                    let r = region.on_screen(image.original, turns, dest);
                    let cover = r.inset(-0.02);
                    (cover.x <= visible.x
                        && cover.y <= visible.y
                        && cover.right() >= visible.right()
                        && cover.bottom() >= visible.bottom())
                    .then_some((r, region, detail))
                });
                if let Some((r, region, detail)) = tile {
                    detail.draw(c, r, turns, z > 1.35 && detail.size == region.size);
                } else {
                    image.draw(c, dest, turns, z > 1.35 && image.size == image.original);
                }
            }
            if let Some(crop) = app.crop {
                let full = size.turned(turns);
                let r = Region::fraction(crop, full);
                self.crop_overlay(area, dest, r.on_screen(full, 0, dest), r.size);
            }
        }
        if !pinned && app.error.is_some()
            || !item.video && app.depot.photos.contains(item) && source.is_none()
        {
            let title = if item.video {
                "No se pudo reproducir el vídeo"
            } else {
                "No se pudo abrir la imagen"
            };
            let why = app
                .error
                .as_deref()
                .unwrap_or("Comprueba el archivo o el códec instalado.");
            let y = area.cy();
            draw(
                c,
                Icon::Alert,
                pt(area.cx(), y - 49.),
                31.,
                if on_white { ON_ACCENT } else { ACCENT },
            );
            c.text(
                rect(area.x + 14., y - 23., area.w - 28., 32.),
                title,
                21.,
                Display,
                Center,
                text,
            );
            c.text(
                rect(area.x + 14., y + 13., area.w - 28., 26.),
                why,
                14.,
                Regular,
                Center,
                if on_white { LINE } else { SOFT },
            );
        } else if (size.is_none() || item.video && video.and_then(|v| v.frame()).is_none())
            && app.loading_hint
        {
            c.text(
                rect(area.x, area.cy() - 17., area.w, 34.),
                "Abriendo…",
                15.,
                Medium,
                Center,
                if on_white { BG } else { MUTED },
            );
        }
        if app.compare.is_some() {
            let name = item.name();
            let w = (c.width(&name, 12.5, Medium) + 53.).min(area.w - 24.);
            let r = rect(area.x + 12., area.y + 12., w, 30.);
            c.block(r, 7., 0xe2191c20);
            if pinned {
                draw(c, Icon::Pin, pt(r.x + 16., r.cy()), 15., ACCENT);
            } else {
                c.dot(pt(r.x + 16., r.cy()), 3.5, ACCENT);
            }
            c.text(
                rect(r.x + 33., r.y, r.w - 40., r.h),
                &name,
                12.5,
                Medium,
                Left,
                INK,
            );
        }
        if app.slideshow && !pinned && app.controls {
            let r = rect(area.x + 16., area.y + 14., 145., 32.);
            c.block(r, 8., 0xdd181b1f);
            draw(c, Icon::Slide, pt(r.x + 17., r.cy()), 17., ACCENT);
            c.text(
                rect(r.x + 33., r.y, 108., r.h),
                &format!("Pase  ·  {} s", app.prefs.interval),
                13.,
                Medium,
                Left,
                INK,
            );
        }
        c.unclip();
    }

    fn checker(&self, r: Rect) {
        let c = self.c;
        c.fill(r, 0x35383c);
        c.clip(r);
        let size = 16.;
        for y in 0..(r.h / size).ceil() as i32 {
            for x in (y % 2..(r.w / size).ceil() as i32).step_by(2) {
                c.fill(
                    rect(r.x + x as f32 * size, r.y + y as f32 * size, size, size),
                    0x484c52,
                );
            }
        }
        c.unclip();
    }

    fn crop_overlay(&self, area: Rect, dest: Rect, r: Rect, size: Size) {
        let c = self.c;
        for mask in [
            rect(dest.x, dest.y, dest.w, r.y - dest.y),
            rect(dest.x, r.bottom(), dest.w, dest.bottom() - r.bottom()),
            rect(dest.x, r.y, r.x - dest.x, r.h),
            rect(r.right(), r.y, dest.right() - r.right(), r.h),
        ] {
            c.fill(mask, 0xb307090d);
        }
        c.stroke(r, 0., 1.4, INK);
        for f in [1. / 3., 2. / 3.] {
            c.fill(rect(r.x + r.w * f, r.y, 1., r.h), 0x87ffffff);
            c.fill(rect(r.x, r.y + r.h * f, r.w, 1.), 0x87ffffff);
        }
        for (x, sx) in [(r.x, 1.), (r.right(), -1.)] {
            for (y, sy) in [(r.y, 1.), (r.bottom(), -1.)] {
                c.line(pt(x, y), pt(x + 14. * sx, y), 3., ACCENT);
                c.line(pt(x, y), pt(x, y + 14. * sy), 3., ACCENT);
            }
        }
        let dimensions = format!("{} × {} px", size.w, size.h);
        let w = c.width(&dimensions, 13., Medium) + 24.;
        let label = rect(
            r.cx() - w / 2.,
            (r.bottom() + 9.).min(area.bottom() - 36.),
            w,
            27.,
        );
        c.block(label, 6., 0xed17191c);
        c.text(label, &dimensions, 13., Medium, Center, INK);
    }

    fn strip(&mut self, r: Rect) {
        let cat = &self.app.catalog;
        let c = self.c;
        c.fill(r, 0x141619);
        c.fill(rect(0., r.y, r.w, 1.), 0x24272b);
        let step = 75.;
        let cap = (((r.w - 130.) / step) as usize).max(1);
        let count = cat.len().min(cap);
        let start = cat.index.saturating_sub(count / 2).min(cat.len() - count);
        let x = r.cx() - count as f32 * step * 0.5;
        self.btn(
            x - 46.,
            r.cy(),
            Action::Step(-1),
            Icon::Prev,
            "Anterior   ←",
            false,
        );
        self.btn(
            x + count as f32 * step + 12.,
            r.cy(),
            Action::Step(1),
            Icon::Next,
            "Siguiente   →",
            false,
        );
        for i in start..start + count {
            let Some(item) = cat.at(i) else {
                continue;
            };
            let t = rect(
                (x + (i - start) as f32 * step + 5.).floor(),
                r.cy() - 25.,
                65.,
                50.,
            );
            let selected = i == cat.index;
            let hover = self.hit(t.inset(-3.), Action::Select(i), item.name());
            self.thumb(item, t, 5.);
            if selected || hover {
                c.stroke(
                    t.inset(-2.),
                    7.,
                    if selected { 2. } else { 1. },
                    if selected { ACCENT } else { SOFT },
                );
            } else {
                c.block(t, 5., 0x38101215);
            }
            if self.app.prefs.stars.contains(&item.path) {
                draw(
                    c,
                    Icon::HeartFull,
                    pt(t.right() - 10., t.y + 10.),
                    12.,
                    ACCENT,
                );
            }
        }
    }

    fn nav(&mut self, r: Rect) -> f32 {
        let cy = r.cy();
        let cat = &self.app.catalog;
        if cat.current().is_some_and(Item::virtual_image) {
            self.btn(
                14.,
                cy,
                Action::Export,
                Icon::Export,
                "Guardar copia   Ctrl+Mayús+S",
                false,
            );
            return 60.;
        }
        self.btn(14., cy, Action::Grid, Icon::Gallery, "Galería   G", false);
        let mut x = 54.;
        if cat.len() > 1 {
            if self.layout().screen.h >= 500. && !self.app.fullscreen {
                self.btn(
                    x,
                    cy,
                    Action::Strip,
                    Icon::Film,
                    "Tira de miniaturas   T",
                    self.app.prefs.strip,
                );
                x += 43.;
            }
            if r.w > 765. {
                self.divider(x, cy, 18.);
                let count = format!("{}  /  {}", cat.index + 1, cat.len());
                self.c.text(
                    rect(x + 16., r.y, 114., r.h),
                    &count,
                    13.,
                    Medium,
                    Left,
                    SOFT,
                );
                x += 22. + self.c.width(&count, 13., Medium);
            }
        }
        x
    }

    fn photo_controls(&mut self, r: Rect) {
        let c = self.c;
        let app = self.app;
        let cy = r.cy();
        self.nav(r);
        let compact = r.w < 780.;
        let size = app.current_size();
        let controls = if compact { 232. } else { 318. };
        let mut x = (r.cx() - controls / 2.).round();
        if let Some(s) = size {
            self.btn(x, cy, Action::Zoom(-1), Icon::Minus, "Alejar   −", false);
            let zoom = app.view.scale(self.layout().image, s, c.dpi) * 100.;
            let label = if zoom < 10. {
                format!("{zoom:.1} %").replace('.', ",")
            } else {
                format!("{zoom:.0} %")
            };
            let b = rect(x + 35., cy - 16., 69., 32.);
            let hover = self.hit(b, Action::Actual, "Tamaño real   1");
            if hover {
                c.block(b, 7., HOVER);
            }
            c.text(b, &label, 13., Medium, Center, INK);
            self.btn(
                x + 105.,
                cy,
                Action::Zoom(1),
                Icon::Plus,
                "Acercar   +",
                false,
            );
            x += 146.;
            self.btn(x, cy, Action::Fit, Icon::Fit, "Ajustar   F", false);
            self.divider(x + 43., cy, 18.);
            self.btn(x + 53., cy, Action::Turn, Icon::Rotate, "Girar   R", false);
            if !compact {
                if app.can_crop() {
                    self.btn(x + 93., cy, Action::Crop, Icon::Crop, "Recortar   X", false);
                }
                if app.can_compare() || app.compare.is_some() {
                    self.btn(
                        x + 133.,
                        cy,
                        Action::Compare,
                        Icon::Compare,
                        "Comparar fotos   C",
                        app.compare.is_some(),
                    );
                }
            }
            if r.w >= 980. {
                let s = s.turned(app.view.turns);
                let dims = format!("{} × {}", s.w, s.h);
                c.text(
                    rect(r.w - 250., r.y, 144., r.h),
                    &dims,
                    12.5,
                    Regular,
                    Right,
                    MUTED,
                );
            }
        } else if app.error.is_some() {
            self.label_button(
                rect(r.cx() - 76., cy - 17., 152., 34.),
                Action::OpenWith,
                Some(Icon::OpenWith),
                "Abrir con…",
                false,
                "",
            );
        }
        if !app.catalog.current().is_some_and(Item::virtual_image) {
            self.btn(
                r.w - 90.,
                cy,
                Action::Slide,
                if app.slideshow {
                    Icon::Pause
                } else {
                    Icon::Slide
                },
                "Presentación   F5",
                app.slideshow,
            );
        }
        self.btn(
            r.w - 49.,
            cy,
            Action::Fullscreen,
            if app.fullscreen {
                Icon::ExitFull
            } else {
                Icon::Full
            },
            "Pantalla completa   F11",
            false,
        );
    }

    fn video_controls(&mut self, r: Rect) {
        let app = self.app;
        let Some(v) = &app.video else {
            return;
        };
        let c = self.c;
        let cy = r.cy() + 6.;
        let duration = v.duration();
        let pos = v.position();
        let seek = rect(23., r.y + 1., r.w - 46., 18.);
        self.slider(
            seek,
            if duration > 0. {
                (pos / duration) as f32
            } else {
                0.
            },
            Action::Seek,
            "",
        );
        if seek.contains(app.mouse) || app.pressed == Some(Action::Seek) {
            let x = app.mouse.x.clamp(43., r.w - 43.);
            let t = time(seek.fraction(app.mouse.x) as f64 * duration);
            let tip = rect(x - 34., r.y - 35., 68., 27.);
            c.block(tip, 6., PANEL);
            c.text(tip, &t, 13., Mono, Center, INK);
        }
        let left = self.nav(rect(0., cy - 20., r.w, 40.));
        let compact = r.w < 800.;
        let mut x = left + if compact { 0. } else { 11. };
        if !compact {
            self.divider(x, cy, 18.);
            x += 14.;
        }
        self.btn(x, cy, Action::Step(-1), Icon::Prev, "Anterior   ←", false);
        let b = rect(x + 40., cy - 18., 36., 36.);
        let hover = self.hit(b, Action::Play, "Reproducir o pausar   Espacio");
        c.dot(b.center(), 18., if hover { 0x9bf2df } else { ACCENT });
        draw(
            c,
            if v.ended {
                Icon::Replay
            } else if v.playing() {
                Icon::Pause
            } else {
                Icon::Play
            },
            b.center(),
            20.,
            ON_ACCENT,
        );
        self.btn(
            x + 82.,
            cy,
            Action::Step(1),
            Icon::Next,
            "Siguiente   →",
            false,
        );
        x += 130.;
        let text = format!("{}  /  {}", time(pos), time(duration));
        c.text(rect(x, cy - 14., 155., 28.), &text, 13., Mono, Left, INK);
        let mut right = r.w - 49.;
        self.btn(
            right,
            cy,
            Action::Fullscreen,
            if app.fullscreen {
                Icon::ExitFull
            } else {
                Icon::Full
            },
            "Pantalla completa   F11",
            false,
        );
        right -= 42.;
        if r.w >= 655. {
            self.btn(
                right,
                cy,
                Action::Loop,
                Icon::Loop,
                "Repetir vídeo   L",
                app.prefs.looping,
            );
            right -= 65.;
        } else {
            right -= 24.;
        }
        let b = rect(right, cy - 16., 57., 32.);
        if self.hit(b, Action::Speed, "Velocidad de reproducción   V") {
            c.block(b, 7., HOVER);
        }
        let speed = format!("{}×", v.speed()).replace('.', ",");
        c.text(b, &speed, 13.5, Medium, Center, SOFT);
        let audio = app.prefs.audio;
        if r.w >= 745. {
            right -= 102.;
            self.slider(
                rect(right, cy - 12., 86., 24.),
                if audio.muted {
                    0.
                } else {
                    audio.volume as f32 / 100.
                },
                Action::Volume,
                "Volumen",
            );
        }
        right -= 39.;
        self.btn(
            right,
            cy,
            Action::Mute,
            if audio.muted || audio.volume == 0 {
                Icon::Muted
            } else {
                Icon::Speaker
            },
            "Silenciar   M",
            false,
        );
    }
}
