use super::*;
use crate::{
    app::RATES,
    media::{trim::SAMPLES, video::Player},
};

pub fn trim_track(footer: Rect) -> Rect {
    rect(36., footer.y + 13., footer.w - 72., 44.)
}

fn precise(seconds: f64) -> String {
    let ticks = (seconds * 100.).round() as u64;
    format!("{}.{:02}", time((ticks / 100) as f64), ticks % 100)
}

fn rate_label(percent: u16) -> String {
    format!("{}×", percent as f32 / 100.)
}

impl Ui<'_> {
    fn transport(&mut self, center: Point, v: &Player, replay: bool) {
        let b = rect(center.x - 20., center.y - 20., 40., 40.);
        let (icon, label) = if v.playing() {
            (Icon::Pause, "Pause   Space")
        } else if replay {
            (Icon::Replay, "Replay   Space")
        } else {
            (Icon::Play, "Play   Space")
        };
        let hover = self.hit(b, Action::Play, label);
        let pressed = hover && self.app.pressed == Some(Action::Play);
        self.c.dot(
            center,
            if pressed { 19. } else { 20. },
            if pressed {
                0x54ccbb
            } else if hover {
                0x9bf2df
            } else {
                ACCENT
            },
        );
        draw(self.c, icon, center, 22., ON_ACCENT);
    }

    pub(super) fn video_controls(&mut self, r: Rect) {
        let app = self.app;
        let Some(v) = &app.video else { return };
        let c = self.c;
        let (cy, cx) = (r.cy() + 8., r.cx());
        let duration = v.duration();
        let pos = v.position();
        let seek = rect(r.x + 22., cy - 43., r.w - 44., 20.);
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
        self.seek_tip(seek, duration, r.y);

        // Files live together at the far left or in the filmstrip. Only
        // controls that change playback time flank the central play button.
        let mut left = r.x + 13.;
        if r.w >= 735. && !app.fullscreen {
            left = self.nav(rect(0., cy - 20., r.w, 40.)) + 6.;
            self.divider(left, cy, 19.);
            left += 11.;
        }
        let audio = app.prefs.audio;
        self.btn(
            left,
            cy,
            Action::Mute,
            if audio.muted || audio.volume == 0 {
                Icon::Muted
            } else {
                Icon::Speaker
            },
            if audio.muted {
                "Unmute   M"
            } else {
                "Mute   M"
            },
            false,
        );
        left += 40.;
        let label = format!("{} / {}", time(pos), time(duration));
        let space = cx - 88. - left;
        let width = c.width(&label, 13., Mono) + 5.;
        if space - width >= 77. {
            let slider = (space - width - 18.).min(88.);
            self.slider(
                rect(left, cy - 13., slider, 26.),
                if audio.muted {
                    0.
                } else {
                    audio.volume as f32 / 100.
                },
                Action::Volume,
                "Volume   Ctrl+↑  ↓",
            );
            left += slider + 18.;
        }
        let value = if width <= space { label } else { time(pos) };
        c.text(
            rect(left, cy - 14., cx - 82. - left, 28.),
            &value,
            13.,
            Mono,
            Left,
            SOFT,
        );

        for (delta, icon, tip) in [
            (-10, Icon::SkipBack, "Back 10 seconds"),
            (10, Icon::SkipAhead, "Forward 10 seconds"),
        ] {
            let a = Action::Skip(delta);
            let b = rect(cx + delta as f32 * 5.5 - 20., cy - 20., 40., 40.);
            let hover = self.hit(b, a, tip);
            let pressed = hover && app.pressed == Some(a);
            if hover {
                c.block(b, 9., if pressed { RAISED } else { HOVER });
            }
            draw(
                c,
                icon,
                b.center(),
                if pressed { 22. } else { 24. },
                if hover { INK } else { SOFT },
            );
        }
        self.transport(pt(cx, cy), v, v.ended);

        let full = r.right() - 49.;
        self.btn(
            full,
            cy,
            Action::Fullscreen,
            if app.fullscreen {
                Icon::ExitFull
            } else {
                Icon::Full
            },
            if app.fullscreen {
                "Exit full screen   Esc"
            } else {
                "Full screen   F11"
            },
            false,
        );
        if r.w < 440. {
            return;
        }
        let speed = rect(full - 87., cy - 16., 74., 32.);
        let hover = self.hit(
            speed,
            Action::Speed,
            "Playback speed   V     Reset   Shift+V",
        );
        let percent = (v.speed() * 100.).round() as u16;
        let accent = percent != 100 || app.popup == Some(Popup::Speed);
        c.block(
            speed,
            7.,
            if hover {
                HOVER
            } else if accent {
                SELECTED
            } else {
                RAISED
            },
        );
        let ink = if accent { ACCENT } else { INK };
        c.text(
            rect(speed.x + 2., speed.y, 52., speed.h),
            &rate_label(percent),
            13.5,
            Medium,
            Center,
            ink,
        );
        draw(c, Icon::Down, pt(speed.right() - 14., cy), 13., ink);
        if r.w >= 532. {
            self.btn(
                speed.x - 47.,
                cy,
                Action::Loop,
                Icon::Loop,
                "Loop video   L",
                app.prefs.looping,
            );
        }
    }

    fn seek_tip(&self, track: Rect, duration: f64, y: f32) {
        let app = self.app;
        if app.popup.is_some() {
            return;
        }
        let (x, t) = match (app.pressed, &app.trim) {
            (Some(Action::TrimEdge(edge)), Some(trim)) => {
                let t = trim.range.value(edge);
                (track.x + track.w * (t / duration) as f32, t)
            }
            (Some(Action::Seek), _) => (
                app.mouse.x.clamp(track.x, track.right()),
                track.fraction(app.mouse.x) as f64 * duration,
            ),
            (None, _)
                if self
                    .frame
                    .at(app.mouse)
                    .is_some_and(|h| h.action == Action::Seek) =>
            {
                (app.mouse.x, track.fraction(app.mouse.x) as f64 * duration)
            }
            _ => return,
        };
        let text = if app.trim.is_some() {
            precise(t)
        } else {
            time(t)
        };
        let half = (self.c.width(&text, 13., Mono) * 0.5 + 10.).max(40.);
        let x = x.clamp(half + 7., self.layout().screen.w - half - 7.);
        let tip = rect(x - half, y - 35., half * 2., 27.);
        self.c.block(tip, 6., PANEL);
        self.c.stroke(tip, 6., 1., LINE);
        self.c.text(tip, &text, 13., Mono, Center, INK);
    }

    pub(super) fn speed_menu(&mut self) {
        let Some(v) = self.app.video.as_ref() else {
            return;
        };
        let c = self.c;
        let bar = self.layout().footer;
        let row = 33.;
        let h = row * RATES.len() as f32 + 51.;
        let menu = rect(bar.right() - 254., (bar.y - h - 4.).max(8.), 196., h);
        self.modal(menu);
        self.card(menu);
        c.text(
            rect(menu.x + 16., menu.y + 6., menu.w - 24., 32.),
            "Playback speed",
            13.5,
            Medium,
            Left,
            INK,
        );
        let current = (v.speed() * 100.).round() as u16;
        for (i, rate) in RATES.iter().enumerate() {
            let b = rect(
                menu.x + 7.,
                menu.y + 43. + i as f32 * row,
                menu.w - 14.,
                row - 1.,
            );
            let selected = current == *rate;
            let hover = self.hit(b, Action::Rate(*rate), "");
            if hover || selected {
                c.block(b, 6., if hover { HOVER } else { SELECTED });
            }
            if selected {
                draw(c, Icon::Check, pt(b.x + 17., b.cy()), 16., ACCENT);
            }
            let color = if selected { ACCENT } else { INK };
            c.text(
                rect(b.x + 35., b.y, 58., b.h),
                &rate_label(*rate),
                13.5,
                Medium,
                Left,
                color,
            );
            if *rate == 100 {
                c.text(
                    rect(b.x + 92., b.y, b.w - 104., b.h),
                    "Normal",
                    13.,
                    Regular,
                    Right,
                    color,
                );
            }
        }
    }

    pub(super) fn trim_controls(&mut self, r: Rect) {
        let c = self.c;
        let app = self.app;
        let (Some(trim), Some(v)) = (&app.trim, &app.video) else {
            return;
        };
        let range = trim.range;
        let track = trim_track(r);
        let x = |t: f64| track.x + track.w * (t / range.duration).clamp(0., 1.) as f32;
        let (a, b) = (x(range.start), x(range.end));
        let pos = v.position();
        self.hit(track, Action::Seek, "");
        c.fill(track, RAISED);
        for i in 0..SAMPLES {
            let tw = track.w / SAMPLES as f32;
            let cell = rect(track.x + i as f32 * tw, track.y, tw, track.h);
            if let Some(frame) = trim.frames.get(i) {
                frame.thumbnail(c, cell);
            }
            self.divider(cell.x, cell.cy(), cell.h);
        }
        if trim.frames.is_empty() {
            c.text(track, "Drag the handles to trim", 13., Medium, Center, SOFT);
        }
        for (at, w) in [(track.x, a - track.x), (b, track.right() - b)] {
            c.fill(rect(at, track.y, w, track.h), 0xcf0a0d11);
        }
        for y in [track.y, track.bottom() - 2.] {
            c.fill(rect(a, y, b - a, 2.), ACCENT);
        }
        for (edge, hx, label) in [
            (Edge::Start, a - 18., "Drag to change the start"),
            (Edge::End, b, "Drag to change the end"),
        ] {
            let handle = rect(hx, track.y, 18., track.h);
            let action = Action::TrimEdge(edge);
            let hot = self.hit(handle, action, label) || app.pressed == Some(action);
            let color = if hot { 0xb5fff2 } else { ACCENT };
            c.block(handle, 5., color);
            c.fill(
                rect(
                    if edge == Edge::Start { a - 5. } else { b },
                    track.y,
                    5.,
                    track.h,
                ),
                color,
            );
            c.block(
                rect(handle.cx() - 1.5, handle.cy() - 8., 3., 16.),
                1.5,
                ON_ACCENT,
            );
        }
        let playhead = rect(x(pos) - 1.5, track.y - 5., 3., track.h + 10.);
        c.block(playhead.inset(-1.), 2., 0xa6081012);
        c.block(playhead, 1.5, INK);
        c.dot(pt(x(pos), playhead.y), 3.5, INK);
        self.seek_tip(track, range.duration, r.y);
        let cy = r.bottom() - 29.;
        let wide = r.w >= 760.;
        let w = if wide { 213. } else { 161. };
        for (edge, left, label, tip) in [
            (Edge::Start, 14., "Start", "Set start at playhead   I"),
            (Edge::End, r.w - 14. - w, "End", "Set end at playhead   O"),
        ] {
            self.btn(
                left,
                cy,
                Action::Nudge(edge, -1),
                Icon::Minus,
                "Earlier by 0.1 s",
                false,
            );
            self.btn(
                left + w - 34.,
                cy,
                Action::Nudge(edge, 1),
                Icon::Plus,
                "Later by 0.1 s",
                false,
            );
            let button = rect(left + 36., cy - 17., w - 72., 34.);
            let hover = self.hit(button, Action::MarkEdge(edge), tip);
            c.block(button, 7., if hover { HOVER } else { RAISED });
            let value = precise(range.value(edge));
            if wide {
                c.text(
                    rect(button.x + 11., button.y, 39., 34.),
                    label,
                    12.5,
                    Medium,
                    Left,
                    MUTED,
                );
                c.text(
                    rect(button.x + 45., button.y, button.w - 55., 34.),
                    &value,
                    13.,
                    Mono,
                    Right,
                    INK,
                );
            } else {
                c.text(button, &value, 12.5, Mono, Center, INK);
            }
        }
        self.transport(pt(r.cx() - 58., cy), v, pos >= range.end - 0.01);
        let t = rect(r.cx() - 27., cy - 21., 119., 21.);
        c.text(t, &precise(pos), 13.5, Mono, Left, INK);
        c.text(
            rect(t.x, cy, t.w, 20.),
            &format!("Clip  {}", precise(range.length())),
            12.5,
            Medium,
            Left,
            ACCENT,
        );
    }
}
