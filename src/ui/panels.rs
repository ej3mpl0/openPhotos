use super::*;

impl Ui<'_> {
    pub(super) fn keycap(&self, r: Rect, key: &str) {
        self.c.block(r, 4., RAISED);
        self.c.stroke(r.inset(0.5), 4., 1., 0x42464b);
        self.c.text(r, key, 11.5, Medium, Center, SOFT);
    }

    pub(super) fn sidebar(&mut self, r: Rect) {
        let c = self.c;
        let app = self.app;
        c.fill(r, BAR);
        c.fill(rect(r.x, r.y, 1., r.h), LINE);
        let x = r.x + 21.;
        let w = r.w - 42.;
        c.text(
            rect(x, r.y + 15., w - 30., 32.),
            "File info",
            18.,
            Display,
            Left,
            INK,
        );
        self.btn(
            r.right() - 45.,
            r.y + 31.,
            Action::Info,
            Icon::Close,
            "Close file info   I",
            false,
        );
        let Some(file) = app.catalog.current() else {
            return;
        };
        let area = rect(r.x, r.y + 56., r.w, r.h - 118.);
        c.clip(area);
        let mut y = area.y - app.info_scroll;
        let mut row = |label: &str, value: &str| {
            c.text(rect(x, y, w, 19.), label, 12., Regular, Left, MUTED);
            c.text(rect(x, y + 18., w, 24.), value, 13.5, Medium, Left, INK);
            y += 52.;
        };
        row("File", &app.label());
        if let Some(size) = app.current_size() {
            row("Dimensions", &format!("{} × {} px", size.w, size.h));
        }
        if file.bytes > 0 {
            row("Size", &bytes(file.bytes));
        }
        if let Some(v) = &app.video {
            row("Duration", &time(v.duration()));
            row("Audio track", if v.has_audio() { "Yes" } else { "No" });
        }
        if let Some(parent) = file.path.parent() {
            row("Folder", &parent.display().to_string());
        }
        for (key, value) in &app.metadata {
            row(key, value);
        }
        c.unclip();
        let height = y + app.info_scroll - area.y;
        self.frame.info_height = (height - area.h).max(0.);
        if height > area.h && area.h > 0. {
            let h = (area.h * area.h / height).max(24.);
            let y = area.y + (area.h - h) * app.info_scroll / (height - area.h);
            c.block(rect(r.right() - 7., y, 3., h), 1.5, 0x535961);
        }
        if !file.virtual_image() {
            self.label_button(
                rect(x, r.bottom() - 49., w, 35.),
                Action::Reveal,
                Some(Icon::Folder),
                "Show in File Explorer",
                false,
                "E",
            );
        }
    }

    pub(super) fn input_text(&self, r: Rect, text: &str, active: bool) {
        let c = self.c;
        let caret = if active {
            self.app.input.caret.min(text.len())
        } else {
            text.len()
        };
        let before = text.get(..caret).unwrap_or(text);
        let w = c.width(before, 13.5, Regular);
        let offset = (w - r.w + 4.).max(0.);
        c.clip(r);
        if active && self.app.input.selected {
            c.fill(
                rect(
                    r.x,
                    r.cy() - 10.,
                    c.width(text, 13.5, Regular).min(r.w),
                    21.,
                ),
                0x23615f,
            );
        }
        c.text(
            rect(r.x - offset, r.y, 32768., r.h),
            text,
            13.5,
            Regular,
            Left,
            INK,
        );
        if active && !self.app.input.selected {
            c.fill(
                rect((r.x - offset + w).round() + 1., r.cy() - 8., 1., 18.),
                ACCENT,
            );
        }
        c.unclip();
    }

    fn backdrop_panel(&mut self, w: f32, h: f32) -> Rect {
        let s = self.layout().screen;
        let w = w.min(s.w - 32.);
        let h = h.min(s.h - 28.);
        let r = rect((s.cx() - w / 2.).round(), (s.cy() - h / 2.).round(), w, h);
        self.c.fill(s, 0x9e05070b);
        self.modal(r);
        self.card(r);
        r
    }
    pub(super) fn card(&self, r: Rect) {
        self.floating_panel(r, 12., PANEL, 0x3c4148);
    }
    pub(super) fn floating_panel(&self, r: Rect, radius: f32, fill: Color, edge: Color) {
        let c = self.c;
        for i in [8., 5., 2.] {
            c.block(
                rect(r.x - i, r.y - i + 4., r.w + 2. * i, r.h + 2. * i),
                radius + i,
                0x15000000,
            );
        }
        c.block(r, radius, fill);
        c.stroke(r.inset(0.5), radius, 1., edge);
    }
    fn heading(&mut self, r: Rect, title: &str) {
        self.c.text(
            rect(r.x + 23., r.y + 15., r.w - 80., 34.),
            title,
            20.,
            Display,
            Left,
            INK,
        );
        self.btn(
            r.right() - 50.,
            r.y + 32.,
            Action::Dismiss,
            Icon::Close,
            "Close   Esc",
            false,
        );
    }

    pub(super) fn panel(&mut self, popup: &Popup) {
        match popup {
            Popup::Speed => self.speed_menu(),
            Popup::SavingPhoto { clipboard, .. } => {
                let r = self.backdrop_panel(290., 88.);
                let label = if *clipboard {
                    "Copying photo…"
                } else {
                    "Saving photo…"
                };
                self.c.text(r, label, 16., Medium, Center, INK);
            }
            Popup::SavingClip => {
                let r = self.backdrop_panel(406., 163.);
                let Some(progress) = &self.app.progress else {
                    return;
                };
                let pct = progress.percent();
                let label = if progress.cancelled() {
                    "Cancelling…"
                } else {
                    "Saving clip"
                };
                self.c.text(
                    rect(r.x + 23., r.y + 14., 240., 35.),
                    label,
                    18.,
                    Display,
                    Left,
                    INK,
                );
                self.c.text(
                    rect(r.right() - 115., r.y + 14., 90., 35.),
                    &format!("{pct}%"),
                    15.,
                    Mono,
                    Right,
                    SOFT,
                );
                let bar = rect(r.x + 24., r.y + 68., r.w - 48., 5.);
                self.c.block(bar, 2.5, HOVER);
                self.c.block(
                    rect(bar.x, bar.y, bar.w * pct as f32 / 100., 5.),
                    2.5,
                    ACCENT,
                );
                if !progress.cancelled() {
                    self.label_button(
                        rect(r.right() - 139., r.bottom() - 58., 116., 36.),
                        Action::StopExport,
                        None,
                        "Cancel",
                        false,
                        "Esc",
                    );
                }
            }
            Popup::Menu(p) => self.menu(*p, false),
            Popup::Sort(p) => self.menu(*p, true),
            Popup::Help => self.help(),
            Popup::Settings => self.settings(),
            Popup::Rename => {
                let r = self.backdrop_panel(444., 192.);
                self.heading(r, "Rename");
                let input = rect(r.x + 24., r.y + 65., r.w - 48., 38.);
                self.hit(input, Action::Edit, "");
                self.c.block(input, 7., BG);
                self.c.stroke(input, 7., 1.4, ACCENT);
                self.input_text(input.inset(9.), &self.app.rename, true);
                self.confirm_buttons(r, "Save");
            }
            Popup::Confirm(_) if self.app.leaving_photo() => self.photo_exit(),
            Popup::Confirm(a) => {
                let (title, sub, label) = match a {
                    Action::CancelEdit | Action::Close => (
                        "Discard changes?",
                        "Your edits will be lost. The original will stay intact.",
                        "Discard",
                    ),
                    Action::Trash => (
                        "Move to Recycle Bin",
                        "Press Ctrl+Z to restore it.",
                        "Delete",
                    ),
                    Action::Wallpaper => (
                        "Set as desktop background",
                        "Windows will use this image as your wallpaper.",
                        "Apply",
                    ),
                    Action::Save => (
                        "Save rotation",
                        "This will replace the original file.",
                        "Save",
                    ),
                    Action::Defaults => (
                        "Default apps",
                        "Choose which file types to open in Windows Settings.",
                        "Continue",
                    ),
                    _ => (
                        "Clear recent files",
                        "Your files and favorites will stay where they are.",
                        "Clear history",
                    ),
                };
                let r = self.backdrop_panel(446., if *a == Action::Forget { 182. } else { 209. });
                self.heading(r, title);
                if *a != Action::Forget {
                    let line = if *a == Action::Defaults {
                        "Make OpenPhotos available in Open with.".into()
                    } else {
                        self.app.label()
                    };
                    self.c.text(
                        rect(r.x + 24., r.y + 61., r.w - 48., 26.),
                        &line,
                        14.,
                        Medium,
                        Left,
                        INK,
                    );
                }
                self.c.text(
                    rect(r.x + 24., r.bottom() - 118., r.w - 48., 26.),
                    sub,
                    13.5,
                    Regular,
                    Left,
                    SOFT,
                );
                self.confirm_buttons(r, label);
            }
        }
    }
    fn photo_exit(&mut self) {
        let r = self.backdrop_panel(448., 234.);
        self.heading(r, "Keep your edits?");
        let x = r.x + 23.;
        let w = r.w - 46.;
        self.c.text(
            rect(x, r.y + 54., w, 24.),
            "The original photo will stay unchanged.",
            14.,
            Regular,
            Left,
            SOFT,
        );
        let half = (w - 10.) / 2.;
        self.label_button(
            rect(x, r.y + 96., half, 40.),
            Action::Export,
            Some(Icon::Export),
            "Save a copy",
            true,
            "Ctrl+S or Enter",
        );
        self.label_button(
            rect(x + half + 10., r.y + 96., half, 40.),
            Action::Copy,
            Some(Icon::Copy),
            "Copy to clipboard",
            false,
            "Ctrl+C",
        );
        self.c.fill(rect(x, r.y + 157., w, 1.), LINE);
        self.label_button(
            rect(x, r.bottom() - 57., 98., 34.),
            Action::Confirm,
            None,
            "Discard",
            false,
            "Discard these edits",
        );
        self.label_button(
            rect(x + w - 126., r.bottom() - 57., 126., 34.),
            Action::Dismiss,
            None,
            "Keep editing",
            false,
            "Esc",
        );
    }

    fn confirm_buttons(&mut self, r: Rect, label: &str) {
        self.label_button(
            rect(r.right() - 264., r.bottom() - 58., 105., 36.),
            Action::Dismiss,
            None,
            "Cancel",
            false,
            "Esc",
        );
        self.label_button(
            rect(r.right() - 148., r.bottom() - 58., 124., 36.),
            Action::Confirm,
            None,
            label,
            true,
            "Enter",
        );
    }

    fn menu(&mut self, p: Point, sort: bool) {
        let app = self.app;
        let cat = &app.catalog;
        let s = self.layout().screen;
        let mut entries = Vec::new();
        if sort {
            for order in [Order::Name, Order::New, Order::Size, Order::Kind] {
                entries.push((
                    Action::Order(order),
                    if order == cat.order {
                        Some(Icon::Check)
                    } else {
                        None
                    },
                    order.label(),
                    "",
                ));
            }
            entries.push((
                Action::Reverse,
                Some(Icon::Sort),
                if cat.reverse {
                    "Default order"
                } else {
                    "Reverse order"
                },
                "",
            ));
        } else {
            use Action::*;
            entries.push((Open, Some(Icon::Photo), "Open file", "Ctrl+O"));
            entries.push((Folder, Some(Icon::Folder), "Open folder", "Ctrl+Shift+O"));
            entries.push((Paste, Some(Icon::Paste), "Paste", "Ctrl+V"));
            if !cat.collection {
                entries.push((Favorites, Some(Icon::Heart), "All favorites", "Ctrl+L"));
            }
            if let Some(item) = cat.current() {
                let viewing = app.mode == Mode::View;
                if viewing && item.video && s.w < 735. {
                    entries.push((Grid, Some(Icon::Gallery), "Gallery", "G"));
                    if cat.len() > 1 && s.h >= 500. && !app.fullscreen {
                        entries.push((Strip, Some(Icon::Film), "Filmstrip", "T"));
                    }
                }
                if viewing && app.current_size().is_some() {
                    entries.push((
                        Copy,
                        Some(Icon::Copy),
                        if item.video {
                            "Copy frame"
                        } else {
                            "Copy image"
                        },
                        "Ctrl+C",
                    ));
                    entries.push((
                        Export,
                        Some(Icon::Export),
                        if item.video {
                            "Save frame"
                        } else {
                            "Save a copy"
                        },
                        "Ctrl+Shift+S",
                    ));
                    if app.can_trim() {
                        entries.push((Trim, Some(Icon::Trim), "Trim video", "Ctrl+E"));
                    }
                    if app.can_rotate_save() {
                        entries.push((Save, Some(Icon::Rotate), "Save rotation", "Ctrl+S"));
                    }
                    if app.can_crop() {
                        entries.push((PhotoEdit, Some(Icon::Edit), "Edit photo", "Ctrl+E"));
                        entries.push((Crop, Some(Icon::Crop), "Crop", "X"));
                    }
                    if app.can_compare() || app.compare.is_some() {
                        entries.push((
                            Compare,
                            Some(Icon::Compare),
                            if app.compare.is_some() {
                                "Exit comparison"
                            } else {
                                "Compare photos"
                            },
                            "C",
                        ));
                    }
                    entries.push((Backdrop, Some(Icon::Wallpaper), "Change background", "B"));
                }
                if !item.virtual_image() {
                    entries.push((CopyPath, Some(Icon::Copy), "Copy path", "Ctrl+Shift+C"));
                    entries.push((Rename, Some(Icon::Edit), "Rename", "F2"));
                    entries.push((Reveal, Some(Icon::Folder), "Show in File Explorer", "E"));
                    entries.push((OpenWith, Some(Icon::OpenWith), "Open with…", ""));
                    if !item.video {
                        entries.push((Wallpaper, Some(Icon::Wallpaper), "Set as wallpaper", "D"));
                    }
                    entries.push((Trash, Some(Icon::Delete), "Move to Recycle Bin", "Del"));
                    entries.push((
                        Slide,
                        Some(Icon::Slide),
                        if app.slideshow {
                            "Stop slideshow"
                        } else {
                            "Slideshow"
                        },
                        "F5",
                    ));
                }
            }
            if app.has_undo() {
                entries.push((Undo, Some(Icon::History), "Restore file", "Ctrl+Z"));
            }
            entries.push((Settings, Some(Icon::Settings), "Settings", ""));
            entries.push((Help, Some(Icon::Help), "Keyboard shortcuts", "F1"));
        }
        let row = 34.;
        let max_rows = ((s.h - 32.) / row).floor().max(1.) as usize;
        let cols = entries.len().div_ceil(max_rows);
        let rows = entries.len().div_ceil(cols);
        let w = if sort {
            198.
        } else {
            (cols as f32 * 302.).min(s.w - 20.)
        };
        let h = rows as f32 * row + 14.;
        let x = if p.x > s.cx() {
            p.x - w + 22.
        } else {
            p.x - 8.
        };
        let r = rect(
            x.clamp(9., (s.w - w - 9.).max(9.)),
            p.y.clamp(9., (s.h - h - 9.).max(9.)),
            w,
            h,
        );
        self.modal(r);
        self.card(r);
        let cw = (r.w - 12.) / cols as f32;
        for (i, (a, ic, text, key)) in entries.into_iter().enumerate() {
            let b = rect(
                r.x + 6. + (i / rows) as f32 * cw,
                r.y + 7. + (i % rows) as f32 * row,
                cw,
                row,
            );
            if self.hit(b, a, "") {
                self.c.block(b, 6., HOVER);
            }
            let color = if a == Action::Trash { RED } else { INK };
            if let Some(ic) = ic {
                draw(
                    self.c,
                    ic,
                    pt(b.x + 19., b.cy()),
                    16.5,
                    if ic == Icon::Check { ACCENT } else { color },
                );
            }
            let hotkey = if cw > 270. { key } else { "" };
            self.c.text(
                rect(
                    b.x + 38.,
                    b.y,
                    b.w - 54. - self.c.width(hotkey, 12., Regular),
                    b.h,
                ),
                text,
                13.,
                Regular,
                Left,
                color,
            );
            self.c.text(
                rect(b.x + 44., b.y, b.w - 56., b.h),
                hotkey,
                12.,
                Regular,
                Right,
                MUTED,
            );
        }
    }

    fn settings(&mut self) {
        let r = self.backdrop_panel(470., 500.);
        self.heading(r, "Settings");
        let p = &self.app.prefs;
        let x = r.x + 23.;
        let width = r.w - 46.;
        let row = ((r.h - 137.) / 7.).min(51.);
        let mut y = r.y + 59.;
        for (key, label, on) in [
            (Action::History, "Remember recent files", p.history),
            (Action::Strip, "Show filmstrip", p.strip),
            (
                Action::Wheel,
                "Browse files with the mouse wheel",
                p.wheel_navigation,
            ),
            (Action::Loop, "Loop videos", p.looping),
            (
                Action::PauseOnMinimize,
                "Pause videos when minimized",
                p.pause_on_minimize,
            ),
        ] {
            let b = rect(x, y, width, row);
            let hover = self.hit(b, key, "");
            self.c.text(
                b,
                label,
                14.,
                Regular,
                Left,
                if hover { ACCENT } else { INK },
            );
            let t = rect(b.right() - 39., b.cy() - 10., 39., 20.);
            self.c.block(t, 10., if on { ACCENT } else { 0x444951 });
            self.c.dot(
                pt(if on { t.right() - 10. } else { t.x + 10. }, t.cy()),
                7.,
                if on { ON_ACCENT } else { SOFT },
            );
            y += row;
        }
        let back = rect(x, y, width, row);
        let hot = self.hit(back, Action::Backdrop, "Change background   B");
        self.c
            .text(back, "Viewer background", 14., Regular, Left, INK);
        self.c.text(
            back,
            p.backdrop.label(),
            13.,
            Medium,
            Right,
            if hot { ACCENT } else { SOFT },
        );
        y += row;
        let interval = rect(x, y, width, row);
        self.c
            .text(interval, "Slideshow interval", 14., Regular, Left, INK);
        self.btn(
            interval.right() - 123.,
            interval.cy(),
            Action::Interval(-1),
            Icon::Minus,
            "Shorter interval",
            false,
        );
        self.btn(
            interval.right() - 34.,
            interval.cy(),
            Action::Interval(1),
            Icon::Plus,
            "Longer interval",
            false,
        );
        self.c.text(
            rect(interval.right() - 91., y, 59., row),
            &format!("{} s", p.interval),
            13.5,
            Medium,
            Center,
            ACCENT,
        );
        let half = (width - 10.) / 2.;
        self.label_button(
            rect(x, r.bottom() - 58., half, 36.),
            Action::Defaults,
            Some(Icon::OpenWith),
            "Default apps",
            false,
            "Choose file types in Windows Settings",
        );
        self.label_button(
            rect(x + half + 10., r.bottom() - 58., half, 36.),
            Action::Privacy,
            Some(Icon::Info),
            "Privacy policy",
            false,
            "Read the privacy policy on GitHub in your browser",
        );
    }

    fn help(&mut self) {
        if self.app.photo.is_some() {
            return self.shortcuts(
                "Edit photo",
                [
                    &[
                        ("Draw / crop", "D  /  X"),
                        ("Pen", "B"),
                        ("Highlighter", "M"),
                        ("Arrow", "A"),
                        ("Erase a stroke", "E"),
                        ("Pan", "H"),
                        ("Zoom", "+  −"),
                        ("Fit to window", "F"),
                        ("Rotate in Draw", "R  /  Shift+R"),
                    ],
                    &[
                        ("Crop ratios", "1 – 5"),
                        ("Swap ratio", "R"),
                        ("Reset crop", "0"),
                        ("Undo", "Ctrl+Z"),
                        ("Redo", "Ctrl+Y"),
                        ("Copy edited image", "Ctrl+C"),
                        ("Save a copy", "Ctrl+S"),
                        ("Move focus", "Tab"),
                        ("Leave editor", "Esc"),
                    ],
                ],
            );
        }
        if self.app.trim.is_some() {
            return self.shortcuts(
                "Trim video",
                [
                    &[
                        ("Preview / pause", "Space"),
                        ("Set start", "I"),
                        ("Set end", "O"),
                        ("Adjust by 0.1 s", "←  →"),
                        ("Skip 5 seconds", "Ctrl+←  →"),
                    ],
                    &[
                        ("Move focus", "Tab"),
                        ("Reset selection", "0"),
                        ("Save MP4 copy", "Ctrl+S"),
                        ("Cancel export", "Esc"),
                        ("Leave editor", "Esc"),
                    ],
                ],
            );
        }
        self.shortcuts(
            "Keyboard shortcuts",
            [
                &[
                    ("Open file", "Ctrl+O"),
                    ("Open folder", "Ctrl+Shift+O"),
                    ("Paste", "Ctrl+V"),
                    ("Previous / next", "←  →"),
                    ("First / last", "Home  End"),
                    ("Gallery", "G"),
                    ("Search", "Ctrl+F"),
                    ("Filmstrip", "T"),
                    ("Favorite", "A"),
                    ("All favorites", "Ctrl+L"),
                    ("Compare", "C"),
                    ("File info", "I"),
                    ("Slideshow", "F5"),
                    ("Full screen", "F11"),
                ],
                &[
                    ("Zoom", "+  −"),
                    ("Fit / actual size", "F  /  1"),
                    ("Rotate", "R  /  Shift+R"),
                    ("Edit photo / video", "Ctrl+E"),
                    ("Crop / trim", "X"),
                    ("Save a copy", "Ctrl+Shift+S"),
                    ("Copy image", "Ctrl+C"),
                    ("Rename", "F2"),
                    ("Delete / restore", "Del  /  Ctrl+Z"),
                    ("Play / pause", "Space"),
                    ("Skip 5 seconds", "Ctrl+←  →"),
                    ("Volume", "Ctrl+↑  ↓"),
                    ("Mute / loop", "M  /  L"),
                    ("Speed / reset", "V  /  Shift+V"),
                ],
            ],
        );
    }

    fn shortcuts(&mut self, heading: &str, groups: [&[(&str, &str)]; 2]) {
        let rows = groups[0].len().max(groups[1].len()) as f32;
        let r = self.backdrop_panel(782., 82. + rows * 34.);
        self.heading(r, heading);
        let col = (r.w - 68.) / 2.;
        let row = (r.h - 82.) / rows;
        for (j, group) in groups.iter().enumerate() {
            for (i, (label, key)) in group.iter().enumerate() {
                let b = rect(
                    r.x + 23. + j as f32 * (col + 22.),
                    r.y + 62. + i as f32 * row,
                    col,
                    row,
                );
                let w = self.c.width(key, 11.5, Medium) + 16.;
                self.c.text(
                    rect(b.x, b.y, col - w - 6., row),
                    label,
                    13.,
                    Regular,
                    Left,
                    SOFT,
                );
                let h = (row - 2.).min(20.);
                self.keycap(rect(b.right() - w, b.cy() - h / 2., w, h), key);
            }
        }
    }
}
