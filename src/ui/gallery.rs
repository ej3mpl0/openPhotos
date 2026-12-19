use super::*;

impl Ui<'_> {
    pub(super) fn thumb(&mut self, item: &Item, area: Rect, radius: f32) {
        let c = self.c;
        let depot = &self.app.depot;
        c.block(area, radius, RAISED);
        if let Some(img) = depot.thumbs.get(item).or_else(|| depot.image(item)) {
            c.with_round_clip(area, radius, || img.thumbnail(c, area));
        } else if depot.thumbs.contains(item) {
            let video = item.video;
            let name = item.ext().to_uppercase();
            let y = if area.h > 80. {
                area.cy() - 10.
            } else {
                area.cy()
            };
            draw(
                c,
                if video { Icon::Movie } else { Icon::Photo },
                pt(area.cx(), y),
                22.,
                MUTED,
            );
            if area.h > 80. {
                c.text(
                    rect(area.x, y + 13., area.w, 22.),
                    &name,
                    11.5,
                    Medium,
                    Center,
                    MUTED,
                );
            }
        }
        if item.video {
            let small = area.h < 90.;
            let s = if small { 16. } else { 23. };
            let x = area.x + if small { 4. } else { 8. };
            let y = area.bottom() - s - if small { 4. } else { 8. };
            c.block(rect(x, y, s, s), s / 2., 0xd316181b);
            draw(c, Icon::Play, pt(x + s * 0.52, y + s / 2.), s * 0.63, INK);
        }
        self.frame.thumbs.push(item.clone());
    }

    pub(super) fn gallery(&mut self) {
        let app = self.app;
        let c = self.c;
        let l = self.layout();
        let grid = l.grid;
        let w = l.screen.w;
        let cat = &app.catalog;
        let small = w < 860.;
        let left = PAD;
        let end = w - PAD;
        let name = cat.title();
        let count = cat.len();
        let count_label = if count == 1 {
            "1 archivo".to_owned()
        } else {
            format!("{count} archivos")
        };
        let max_title = (w - if small { 213. } else { 456. }).max(100.);
        let tw = (c.width(&name, 25., Display) + 4.).min(max_title);
        let header = TOP + 15.;
        c.text(rect(left, header, tw, 34.), &name, 25., Display, Left, INK);
        c.text(
            rect(left + tw + 10., header + 4., 119., 30.),
            &count_label,
            13.,
            Regular,
            Left,
            MUTED,
        );
        let search = rect(
            end - if small { 175. } else { 243. },
            header,
            if small { 175. } else { 243. },
            35.,
        );
        self.hit(search, Action::Search, "Buscar en esta carpeta   Ctrl+F");
        c.block(search, 8., BAR);
        c.stroke(search, 8., 1., if app.search { ACCENT } else { LINE });
        draw(c, Icon::Search, pt(search.x + 18., search.cy()), 17., MUTED);
        let text = rect(search.x + 34., search.y, search.w - 64., search.h);
        if cat.query.is_empty() && !app.search {
            c.text(
                text,
                if small { "Buscar" } else { "Buscar por nombre" },
                13.,
                Regular,
                Left,
                MUTED,
            );
        } else {
            self.input_text(text, &cat.query, app.search);
        }
        if !cat.query.is_empty() {
            let b = rect(search.right() - 29., search.y + 5., 24., 25.);
            let hover = self.hit(b, Action::ClearSearch, "Borrar búsqueda");
            draw(
                c,
                Icon::Close,
                b.center(),
                15.,
                if hover { INK } else { MUTED },
            );
        }

        let filters = TOP + 74.;
        let mut x = PAD;
        for filter in [Filter::All, Filter::Photos, Filter::Videos, Filter::Stars] {
            if cat.collection && filter == Filter::Stars {
                continue;
            }
            let active = cat.filter == filter;
            let star = filter == Filter::Stars;
            let width =
                c.width(filter.label(), 13., Medium).ceil() + 26. + if star { 20. } else { 0. };
            let r = rect(x, filters - 15., width, 31.);
            let hover = self.hit(r, Action::Filter(filter), "");
            if active || hover {
                c.block(r, 7., if active { SELECTED } else { RAISED });
            }
            let color = if active {
                ACCENT
            } else if hover {
                INK
            } else {
                SOFT
            };
            if star {
                draw(c, Icon::Heart, pt(x + 19., filters), 15., color);
            }
            c.text(
                rect(
                    x + if star { 23. } else { 0. },
                    r.y,
                    width - if star { 23. } else { 0. },
                    r.h,
                ),
                filter.label(),
                13.,
                Medium,
                Center,
                color,
            );
            x += width + 3.;
        }
        let cy = filters + if small { 37. } else { 0. };
        self.btn(
            end - 34.,
            cy,
            Action::Tile(1),
            Icon::Plus,
            "Miniaturas más grandes   +",
            false,
        );
        self.btn(
            end - 70.,
            cy,
            Action::Tile(-1),
            Icon::Minus,
            "Miniaturas más pequeñas   −",
            false,
        );
        self.divider(end - 80., cy, 17.);
        let sort = rect(end - 215., cy - 16., 126., 32.);
        let hover = self.hit(sort, Action::Sort, "Ordenar");
        if hover {
            c.block(sort, 7., RAISED);
        }
        draw(c, Icon::Sort, pt(sort.x + 17., cy), 18., SOFT);
        c.text(
            rect(sort.x + 34., sort.y, 70., 32.),
            cat.order.label(),
            13.,
            Medium,
            Left,
            SOFT,
        );
        draw(c, Icon::Down, pt(sort.right() - 14., cy), 14., MUTED);
        if count == 0 {
            let empty = cat.items.is_empty();
            let title = if app.scanning {
                "Cargando…"
            } else if empty && cat.collection {
                "Aún no hay favoritos"
            } else if empty {
                "No hay fotos ni vídeos"
            } else if cat.filter == Filter::Stars && cat.query.is_empty() {
                "Aún no hay favoritos"
            } else {
                "Sin coincidencias"
            };
            let sub = if empty && cat.collection {
                "Pulsa A en el visor para añadir una foto o un vídeo."
            } else if empty {
                "Prueba con otra carpeta."
            } else if cat.filter == Filter::Stars && cat.query.is_empty() {
                "Pulsa A sobre una foto o un vídeo para marcarlo."
            } else {
                "Prueba con otro nombre o quita los filtros."
            };
            let y = grid.area.cy();
            draw(
                c,
                if empty { Icon::Folder } else { Icon::Search },
                pt(grid.area.cx(), y - 52.),
                28.,
                ACCENT,
            );
            c.text(
                rect(PAD, y - 27., grid.area.w, 32.),
                title,
                21.,
                Display,
                Center,
                INK,
            );
            if !app.scanning {
                c.text(
                    rect(PAD, y + 9., grid.area.w, 26.),
                    sub,
                    14.,
                    Regular,
                    Center,
                    MUTED,
                );
                self.label_button(
                    rect(grid.area.cx() - 80., y + 53., 160., 38.),
                    if empty {
                        Action::Folder
                    } else {
                        Action::ClearSearch
                    },
                    None,
                    if empty {
                        "Abrir carpeta"
                    } else {
                        "Quitar filtros"
                    },
                    false,
                    "",
                );
            }
            return;
        }
        let scroll = app.scroll.clamp(0., grid.max_scroll());
        let first = (scroll / grid.row).floor() as usize * grid.cols;
        let last = (first + (2 + (grid.area.h / grid.row).floor() as usize) * grid.cols).min(count);
        let clip = rect(0., grid.area.y - 4., w, grid.area.h + 5.);
        c.clip(clip);
        for i in first..last {
            let Some(item) = cat.at(i) else {
                continue;
            };
            let r = grid.item(i, scroll);
            if r.y > clip.bottom() || r.bottom() < clip.y {
                continue;
            }
            let area = rect(r.x, r.y, r.w, r.h - 30.);
            let selected = i == cat.index;
            let name = item.name();
            let hover = self.hit(r.intersect(clip), Action::Select(i), name.clone());
            self.thumb(item, area, 7.);
            if hover || selected {
                c.stroke(
                    area.inset(-2.),
                    9.,
                    if selected { 2. } else { 1. },
                    if selected { ACCENT } else { SOFT },
                );
            }
            if app.prefs.stars.contains(&item.path) {
                let center = pt(area.right() - 19., area.y + 19.);
                c.dot(center, 12., 0xcd181b1f);
                draw(c, Icon::HeartFull, center, 14., ACCENT);
            }
            let y = area.bottom() + 6.;
            c.text(
                rect(r.x + 1., y, r.w - 2., 22.),
                &name,
                13.,
                if selected { Medium } else { Regular },
                Left,
                if selected {
                    ACCENT
                } else if hover {
                    INK
                } else {
                    SOFT
                },
            );
        }
        c.unclip();
        if grid.max_scroll() > 0. {
            let r = rect(w - 17., grid.area.y, 16., grid.area.h);
            let hover = self.hit(r, Action::ScrollBar, "");
            let h = (r.h * r.h / grid.total).max(28.);
            let y = r.y + scroll / grid.max_scroll() * (r.h - h);
            c.block(
                rect(r.cx() - 2.5, y, 5., h),
                2.5,
                if hover { MUTED } else { 0x44484e },
            );
        }
    }
}
