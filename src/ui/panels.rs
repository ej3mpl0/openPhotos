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
            "Información",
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
            "Cerrar información   I",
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
        row("Archivo", &app.label());
        if let Some(size) = app.current_size() {
            row("Dimensiones", &format!("{} × {} px", size.w, size.h));
        }
        if file.bytes > 0 {
            row("Tamaño", &bytes(file.bytes));
        }
        if let Some(v) = &app.video {
            row("Duración", &time(v.duration()));
            row("Pista de audio", if v.has_audio() { "Sí" } else { "No" });
        }
        if let Some(parent) = file.path.parent() {
            row("Carpeta", &parent.display().to_string());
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
                "Ver en el Explorador",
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
    fn card(&self, r: Rect) {
        let c = self.c;
        for i in [8., 5., 2.] {
            c.block(
                rect(r.x - i, r.y - i + 4., r.w + 2. * i, r.h + 2. * i),
                12. + i,
                0x15000000,
            );
        }
        c.block(r, 12., PANEL);
        c.stroke(r.inset(0.5), 12., 1., 0x3c4148);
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
            "Cerrar   Esc",
            false,
        );
    }

    pub(super) fn panel(&mut self, popup: &Popup) {
        match popup {
            Popup::Menu(p) => self.menu(*p, false),
            Popup::Sort(p) => self.menu(*p, true),
            Popup::Help => self.help(),
            Popup::Settings => self.settings(),
            Popup::Rename => {
                let r = self.backdrop_panel(444., 192.);
                self.heading(r, "Cambiar nombre");
                let input = rect(r.x + 24., r.y + 65., r.w - 48., 38.);
                self.hit(input, Action::Edit, "");
                self.c.block(input, 7., BG);
                self.c.stroke(input, 7., 1.4, ACCENT);
                self.input_text(input.inset(9.), &self.app.rename, true);
                self.confirm_buttons(r, "Guardar");
            }
            Popup::Confirm(a) => {
                let (title, sub, label) = match a {
                    Action::Trash => (
                        "Enviar a la papelera",
                        "Podrás restaurarlo con Ctrl+Z.",
                        "Eliminar",
                    ),
                    Action::Wallpaper => (
                        "Cambiar el fondo de escritorio",
                        "Windows usará esta imagen como fondo.",
                        "Aplicar",
                    ),
                    Action::Save => (
                        "Guardar el giro",
                        "Se reemplazará el archivo original.",
                        "Guardar",
                    ),
                    Action::Defaults => (
                        "Registrar OpenPhotos en Windows",
                        "Podrás elegir los formatos en Configuración.",
                        "Registrar",
                    ),
                    _ => (
                        "Borrar el historial",
                        "Tus archivos y favoritos se conservarán.",
                        "Borrar historial",
                    ),
                };
                let r = self.backdrop_panel(446., if *a == Action::Forget { 182. } else { 209. });
                self.heading(r, title);
                if *a != Action::Forget {
                    let line = if *a == Action::Defaults {
                        "Añadir OpenPhotos a las aplicaciones disponibles.".into()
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
    fn confirm_buttons(&mut self, r: Rect, label: &str) {
        self.label_button(
            rect(r.right() - 264., r.bottom() - 58., 105., 36.),
            Action::Dismiss,
            None,
            "Cancelar",
            false,
            "Esc",
        );
        self.label_button(
            rect(r.right() - 148., r.bottom() - 58., 124., 36.),
            Action::Confirm,
            None,
            label,
            true,
            "Intro",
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
                    "Orden normal"
                } else {
                    "Invertir orden"
                },
                "",
            ));
        } else {
            use Action::*;
            entries.push((Open, Some(Icon::Photo), "Abrir archivo", "Ctrl+O"));
            entries.push((Folder, Some(Icon::Folder), "Abrir carpeta", "Ctrl+Mayús+O"));
            entries.push((Paste, Some(Icon::Paste), "Pegar", "Ctrl+V"));
            if !cat.collection {
                entries.push((
                    Favorites,
                    Some(Icon::Heart),
                    "Todos los favoritos",
                    "Ctrl+L",
                ));
            }
            if app.crop.is_some() {
                entries.push((Copy, Some(Icon::Copy), "Copiar recorte", "Ctrl+C"));
                entries.push((Export, Some(Icon::Export), "Guardar copia", "Intro"));
                entries.push((CancelCrop, Some(Icon::Close), "Cancelar recorte", "Esc"));
            } else if let Some(item) = cat.current() {
                let viewing = app.mode == Mode::View;
                if viewing && app.current_size().is_some() {
                    entries.push((
                        Copy,
                        Some(Icon::Copy),
                        if item.video {
                            "Copiar fotograma"
                        } else {
                            "Copiar imagen"
                        },
                        "Ctrl+C",
                    ));
                    entries.push((Export, Some(Icon::Export), "Guardar copia", "Ctrl+Mayús+S"));
                    if app.can_rotate_save() {
                        entries.push((Save, Some(Icon::Rotate), "Guardar giro", "Ctrl+S"));
                    }
                    if app.can_crop() {
                        entries.push((Crop, Some(Icon::Crop), "Recortar", "X"));
                    }
                    if app.can_compare() || app.compare.is_some() {
                        entries.push((
                            Compare,
                            Some(Icon::Compare),
                            if app.compare.is_some() {
                                "Dejar de comparar"
                            } else {
                                "Comparar fotos"
                            },
                            "C",
                        ));
                    }
                    entries.push((Backdrop, Some(Icon::Wallpaper), "Cambiar fondo", "B"));
                }
                if !item.virtual_image() {
                    entries.push((CopyPath, Some(Icon::Copy), "Copiar ruta", "Ctrl+Mayús+C"));
                    entries.push((Rename, Some(Icon::Edit), "Cambiar nombre", "F2"));
                    entries.push((Reveal, Some(Icon::Folder), "Ver en el Explorador", "E"));
                    entries.push((OpenWith, Some(Icon::OpenWith), "Abrir con…", ""));
                    if !item.video {
                        entries.push((
                            Wallpaper,
                            Some(Icon::Wallpaper),
                            "Fondo de escritorio",
                            "D",
                        ));
                    }
                    entries.push((Trash, Some(Icon::Delete), "Enviar a la papelera", "Supr"));
                    entries.push((
                        Slide,
                        Some(Icon::Slide),
                        if app.slideshow {
                            "Detener presentación"
                        } else {
                            "Presentación"
                        },
                        "F5",
                    ));
                }
            }
            if app.has_undo() {
                entries.push((Undo, Some(Icon::History), "Restaurar archivo", "Ctrl+Z"));
            }
            entries.push((Settings, Some(Icon::Settings), "Preferencias", ""));
            entries.push((Help, Some(Icon::Help), "Atajos de teclado", "F1"));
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
        let r = self.backdrop_panel(470., 465.);
        self.heading(r, "Preferencias");
        let p = &self.app.prefs;
        let x = r.x + 23.;
        let width = r.w - 46.;
        let row = ((r.h - 137.) / 6.).min(51.);
        let mut y = r.y + 59.;
        for (key, label, on) in [
            (Action::History, "Recordar archivos recientes", p.history),
            (Action::Strip, "Mostrar tira de miniaturas", p.strip),
            (
                Action::Wheel,
                "Usar la rueda para navegar",
                p.wheel_navigation,
            ),
            (Action::Loop, "Repetir vídeos", p.looping),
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
        let hot = self.hit(back, Action::Backdrop, "Cambiar fondo   B");
        self.c
            .text(back, "Lienzo del visor", 14., Regular, Left, INK);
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
            .text(interval, "Intervalo entre fotos", 14., Regular, Left, INK);
        self.btn(
            interval.right() - 123.,
            interval.cy(),
            Action::Interval(-1),
            Icon::Minus,
            "Reducir intervalo",
            false,
        );
        self.btn(
            interval.right() - 34.,
            interval.cy(),
            Action::Interval(1),
            Icon::Plus,
            "Aumentar intervalo",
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
        self.label_button(
            rect(x, r.bottom() - 58., width, 36.),
            Action::Defaults,
            Some(Icon::OpenWith),
            "Aplicaciones predeterminadas",
            false,
            "Elegir formatos en la configuración de Windows",
        );
    }

    fn help(&mut self) {
        let r = self.backdrop_panel(782., 558.);
        self.heading(r, "Atajos de teclado");
        let groups = [
            [
                ("Abrir archivo", "Ctrl+O"),
                ("Abrir carpeta", "Ctrl+Mayús+O"),
                ("Pegar", "Ctrl+V"),
                ("Anterior / siguiente", "←  →"),
                ("Primera / última", "Inicio  Fin"),
                ("Galería", "G"),
                ("Buscar", "Ctrl+F"),
                ("Miniaturas", "T"),
                ("Favorito", "A"),
                ("Comparar", "C"),
                ("Información", "I"),
                ("Presentación", "F5"),
                ("Pantalla completa", "F11"),
            ],
            [
                ("Zoom", "+  −"),
                ("Ajustar / real", "F  /  1"),
                ("Girar", "R  /  Mayús+R"),
                ("Recortar", "X"),
                ("Guardar copia", "Ctrl+Mayús+S"),
                ("Copiar imagen", "Ctrl+C"),
                ("Renombrar", "F2"),
                ("Papelera / restaurar", "Supr  /  Ctrl+Z"),
                ("Pausa o pase", "Espacio"),
                ("Saltar 5 s", "Ctrl+←  →"),
                ("Volumen", "Ctrl+↑  ↓"),
                ("Silenciar", "M"),
                ("Velocidad / bucle", "V  /  L"),
            ],
        ];
        let col = (r.w - 68.) / 2.;
        let row = (r.h - 82.) / 13.;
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
                self.keycap(rect(b.right() - w, b.cy() - 10., w, 20.), key);
            }
        }
    }
}
