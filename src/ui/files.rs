use super::*;

fn columns(r: Rect) -> [Rect; 4] {
    let wide = r.width() > 760.;
    let size = if wide { 108. } else { 90. };
    let kind = if wide { 135. } else { 91. };
    let date = if wide { 187. } else { 156. };
    let pos = [
        r.left() + 12.,
        r.right() - date - kind - size,
        r.right() - kind - size,
        r.right() - size,
        r.right() - 12.,
    ];
    std::array::from_fn(|i| rect(pos[i], r.top(), (pos[i + 1] - pos[i]).max(1.), r.height()))
}

impl Explorer {
    pub(super) fn commands(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let y = r.center().y;
        let tab = self.tab();
        let search = tab.search.active();
        let count = tab.snapshot.rows.len();
        let selected = tab.selected.len();
        let grid = tab.state.grid;
        let path = tab.state.path.clone();
        let name = if selected > 0 {
            format!("{selected} selected")
        } else if search {
            "Search results".into()
        } else {
            title(&path)
        };
        let width = (r.width() - if selected > 0 { 337. } else { 309. }).max(85.);
        let measured = p
            .layout_no_wrap(name.clone(), font(24., true), TEXT)
            .size()
            .x;
        clipped(
            &p,
            rect(r.left() + 3., r.top(), width, r.height()),
            &name,
            24.,
            TEXT,
            true,
        );
        let right = r.right();
        if selected == 0 {
            let x = r.left() + measured.min(width) + 15.;
            let count_str = format!("{} {}", count, if count == 1 { "item" } else { "items" });
            let limit = right - if r.width() > 680. { 310. } else { 245. };
            if x + 76. < limit {
                label(&p, x, y + 2., &count_str, 13., MUTED, false);
            }
            let w = if r.width() > 680. { 122. } else { 36. };
            let btn = rect(right - 162. - w, y - 17., w, 34.);
            let a = ui
                .interact(btn, ui.id().with("create"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("New folder  ·  Ctrl+Shift+N");
            p.rect_filled(
                btn,
                8,
                if a.hovered() {
                    Color32::from_rgb(91, 47, 31)
                } else {
                    EMBER
                },
            );
            glyph(&p, pos2(btn.left() + 18., y), PLUS, 14., ORANGE);
            if w > 50. {
                label(&p, btn.left() + 35., y, "New folder", 14., WARM, true);
            }
            if a.clicked() {
                self.action = Some(Create);
            }
        } else {
            let actions = [
                ("\u{e8c6}", "Cut  ·  Ctrl+X", Copy(true)),
                ("\u{e8c8}", "Copy  ·  Ctrl+C", Copy(false)),
                ("\u{e8ac}", "Rename  ·  F2", Rename),
                ("\u{e74d}", "Recycle  ·  Delete", Delete),
                ("\u{e946}", "Properties  ·  Alt+Enter", Properties),
                (CLOSE, "Clear selection", Cancel),
            ];
            for (i, (g, hint, action)) in actions.into_iter().enumerate() {
                if i == 2 && selected != 1 {
                    continue;
                }
                if tool(
                    ui,
                    rect(right - 327. + i as f32 * 35., y - 16., 32., 32.),
                    g,
                    hint,
                    false,
                )
                .clicked()
                {
                    if i == 5 {
                        self.tab_mut().clear_selection();
                    } else {
                        self.action = Some(action);
                    }
                }
            }
        }
        if selected == 0 {
            let mut sort = child(ui, rect(right - 155., y - 17., 44., 34.), "sort");
            sort.centered_and_justified(|u| {
                let text = RichText::new("\u{e8cb}")
                    .font(FontId::new(16., FontFamily::Name("symbols".into())))
                    .color(SUB);
                u.menu_button(text, |u| {
                    for (s, c) in [
                        ("Name", Column::Name),
                        ("Date modified", Column::Modified),
                        ("Type", Column::Kind),
                        ("Size", Column::Size),
                    ] {
                        if menu(u, s) {
                            self.action = Some(Sort(c));
                        }
                    }
                    if search && menu(u, "Relevance") {
                        self.tab_mut().search.ordered = false;
                        self.action = Some(Refilter);
                    }
                })
                .response
                .on_hover_text("Sort by");
            });
        }
        let switch = rect(right - 102., y - 18., 72., 36.);
        p.rect_filled(switch, 8, FIELD);
        if tool(
            ui,
            rect(switch.left() + 2., y - 16., 34., 32.),
            LIST,
            "Details  ·  Ctrl+1",
            !grid,
        )
        .clicked()
        {
            self.action = Some(Action::Grid(false));
        }
        if tool(
            ui,
            rect(switch.left() + 36., y - 16., 34., 32.),
            GRID,
            "Grid  ·  Ctrl+2",
            grid,
        )
        .clicked()
        {
            self.action = Some(Action::Grid(true));
        }
        let mut more = child(ui, rect(right - 27., y - 17., 30., 34.), "more");
        more.spacing_mut().button_padding.x = 4.;
        more.centered_and_justified(|u| {
            u.menu_button("•••", |ui| self.folder_options(ui))
                .response
                .on_hover_text("More actions");
        });
    }

    fn folder_options(&mut self, ui: &mut Ui) {
        if menu(ui, "New folder") {
            self.action = Some(Create);
        }
        if menu(ui, "Paste") {
            self.action = Some(Paste);
        }
        if menu(ui, "Refresh") {
            self.action = Some(Refresh);
        }
        ui.separator();
        if menu(ui, "Add to favorites") {
            self.action = Some(Add(self.tab().state.path.clone()));
        }
        if menu(ui, "Copy folder path") {
            ui.ctx()
                .copy_text(self.tab().state.path.display().to_string());
        }
        if menu(ui, "Folder properties") {
            self.tab_mut().clear_selection();
            self.action = Some(Properties);
        }
        if menu(ui, "Settings") {
            self.action = Some(Settings);
        }
    }

    fn headers(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(r, 7, FIELD);
        let sort = self.tab().state.sort;
        let ranked = self.tab().search.active()
            && !self.tab().search.ordered
            && !self.tab().search.text.is_empty();
        for (cell, (txt, by)) in columns(r).into_iter().zip([
            ("Name", Column::Name),
            ("Date modified", Column::Modified),
            ("Type", Column::Kind),
            ("Size", Column::Size),
        ]) {
            let a = ui
                .interact(cell, ui.id().with(("sort", txt)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let active = sort.by == by && !ranked;
            let x = if by == Column::Size {
                cell.right() - 42.
            } else {
                cell.left() + 3.
            };
            label(
                &p,
                x,
                cell.center().y,
                txt,
                13.,
                if a.hovered() { TEXT } else { SUB },
                true,
            );
            if active {
                let w = p.layout_no_wrap(txt.into(), font(13., true), TEXT).size().x;
                glyph(
                    &p,
                    pos2(x + w + 12., cell.center().y),
                    if sort.desc { "\u{e70d}" } else { "\u{e70e}" },
                    10.,
                    ORANGE,
                );
            }
            if a.clicked() {
                self.action = Some(Sort(by));
            }
        }
    }

    pub(super) fn files(&mut self, ui: &mut Ui, mut area: Rect) {
        let grid = self.tab().state.grid;
        let cols = if grid {
            (area.width() / 133.).floor().max(1.) as usize
        } else {
            1
        };
        let height = if grid { 116. } else { 42. };
        let tab = self.tab_mut();
        tab.columns = cols;
        let id = tab.id;
        let len = tab.snapshot.rows.len();
        let scroll = tab.scroll.take();
        if !grid {
            self.headers(ui, rect(area.left(), area.top(), area.width() - 8., 34.));
            area.min.y += 38.;
        }
        let body = ui.interact(area, ui.id().with("folder body"), Sense::click());
        if body.clicked() {
            self.tab_mut().clear_selection();
        }
        body.context_menu(|ui| self.folder_options(ui));
        if len == 0 {
            let t = self.tab();
            let (g, msg) = if let Some(error) = &t.snapshot.error {
                ("\u{e7ba}", error.as_str())
            } else if t.cancelled {
                (REFRESH, "Scan stopped. Press F5 to restart.")
            } else if !t.snapshot.done {
                (SEARCH, "Looking for files…")
            } else if t.search.active() {
                (SEARCH, "No matches found")
            } else {
                (FOLDER, "This folder is empty")
            };
            let p = ui.painter();
            glyph(p, area.center() - vec2(0., 25.), g, 32., ORANGE);
            let text = p.layout(msg.into(), font(15., false), SUB, area.width() - 60.);
            p.galley(
                pos2(area.center().x - text.size().x * 0.5, area.center().y + 5.),
                text,
                SUB,
            );
            return;
        }
        let mut u = child(ui, area, ("files", id));
        u.spacing_mut().item_spacing = Vec2::ZERO;
        let mut list = ScrollArea::vertical()
            .id_salt(("list", id))
            .auto_shrink([false, false])
            .drag_to_scroll(false);
        if let Some(top) = scroll {
            list = list.vertical_scroll_offset(top);
        }
        list.show_rows(&mut u, height, len.div_ceil(cols), |u, range| {
            let first = range.start * cols;
            let width = (area.width() - 8.) / cols as f32;
            for i in range {
                let (row, _) =
                    u.allocate_exact_size(vec2(area.width() - 8., height), Sense::hover());
                for j in 0..cols {
                    let index = i * cols + j;
                    let Some(e) = self.tab().snapshot.rows.get(index).cloned() else {
                        break;
                    };
                    let r = rect(row.left() + j as f32 * width, row.top(), width, height);
                    let lag = (index - first).min(17) as f32 * 0.014;
                    let elapsed = (self.now - self.tab().animate) as f32;
                    let drift = if self.prefs.motion {
                        (1. - (elapsed - lag) / 0.25).clamp(0., 1.).powi(3)
                    } else {
                        0.
                    };
                    self.row(u, r, index, &e, drift, grid);
                }
            }
        });
    }

    fn row(&mut self, u: &mut Ui, r: Rect, index: usize, e: &Arc<Entry>, drift: f32, grid: bool) {
        let id = u.id().with((self.tab().id, &e.path));
        let a = u.interact(r, id, Sense::click_and_drag());
        let selected = self.tab().selected.contains(&e.path);
        if a.clicked() {
            let m = u.input(|i| i.modifiers);
            self.tab_mut().select(index, m.ctrl, m.shift);
        }
        if a.secondary_clicked() && !selected {
            self.tab_mut().select(index, false, false);
        }
        if a.double_clicked() {
            self.tab_mut().select(index, false, false);
            self.action = Some(if e.dir { Go(e.path.clone()) } else { Open });
        }
        if a.middle_clicked() && e.dir {
            self.action = Some(NewTab(e.path.clone()));
        }
        if a.drag_started() {
            if !selected {
                self.tab_mut().select(index, false, false);
            }
            if u.input(|i| i.modifiers.alt) {
                self.action = Some(DragOut);
            } else {
                a.dnd_set_drag_payload(Payload::Files(
                    self.tab().selected.iter().cloned().collect(),
                ));
            }
        }
        let mut p = u.painter().clone();
        if drift > 0. {
            p.set_opacity(1. - drift * 0.86);
        }
        let cell = r.translate(vec2(drift * 9., drift * 8.)).shrink2(if grid {
            vec2(4., 4.)
        } else {
            vec2(0., 1.)
        });
        if selected || a.hovered() || a.context_menu_opened() {
            p.rect_filled(cell, 8, if selected { EMBER } else { RAISED });
            if selected {
                glow(
                    &p,
                    rect(cell.left() + 1., cell.center().y - 10., 3., 20.),
                    self.motion_time,
                );
            }
        }
        if e.dir {
            self.file_target(&a, &e.path);
        }
        let cut = self
            .cut
            .as_ref()
            .is_some_and(|(_, paths)| paths.contains(&e.path));
        if cut || e.hidden {
            p.set_opacity(if cut { 0.46 } else { 0.73 });
        }
        let icon_size = if grid { 46. } else { 23. };
        let mid = if grid {
            pos2(cell.center().x, cell.top() + 33.)
        } else {
            pos2(cell.left() + 26., cell.center().y)
        };
        if let Some(tex) = self.icons.get(e) {
            p.image(
                tex,
                Rect::from_center_size(mid, Vec2::splat(icon_size)),
                rect(0., 0., 1., 1.),
                Color32::WHITE,
            );
        } else {
            glyph(
                &p,
                mid,
                if e.dir { FOLDER } else { "\u{e7c3}" },
                icon_size * 0.78,
                if e.dir { WARM } else { SUB },
            );
        }
        let name = e.display(self.prefs.extensions);
        let search = self.tab().search.active();
        if grid {
            let mut job = egui::text::LayoutJob::simple(
                name.to_string(),
                font(14., false),
                TEXT,
                cell.width() - 12.,
            );
            job.wrap.max_rows = 2;
            job.wrap.break_anywhere = true;
            job.halign = Align::Center;
            let galley = p.layout_job(job);
            p.galley(pos2(cell.center().x, cell.top() + 62.), galley, TEXT);
        } else {
            let [col, date, kind, size] = columns(cell);
            let x = col.left() + 34.;
            let w = col.right() - x - 12.;
            let y = cell.center().y;
            clipped(
                &p,
                rect(x, y - if search { 18. } else { 10. }, w, 20.),
                name,
                15.,
                TEXT,
                false,
            );
            if search && let Some(parent) = e.path.parent() {
                clipped(
                    &p,
                    rect(x, y + 2., w, 16.),
                    &parent.display().to_string(),
                    11.5,
                    MUTED,
                    false,
                );
            }
            clipped(&p, date.shrink2(vec2(3., 0.)), &e.date(), 13.5, SUB, false);
            clipped(&p, kind.shrink2(vec2(3., 0.)), &e.kind(), 13.5, SUB, false);
            p.text(
                pos2(size.right() - 3., y),
                Align2::RIGHT_CENTER,
                if e.dir {
                    "—".to_owned()
                } else {
                    model::human_size(e.bytes)
                },
                font(13.5, false),
                if e.dir { MUTED } else { SUB },
            );
        }
        a.context_menu(|ui| {
            let single = self.tab().selected.len() == 1;
            if single && menu(ui, "Open") {
                self.action = Some(Open);
            }
            if e.dir && single {
                if menu(ui, "Open in new tab") {
                    self.action = Some(NewTab(e.path.clone()));
                }
                if menu(ui, "Add to favorites") {
                    self.action = Some(Add(e.path.clone()));
                }
            }
            if search
                && let Some(parent) = e.path.parent()
                && menu(ui, "Open file location")
            {
                self.action = Some(Go(parent.to_path_buf()));
            }
            ui.separator();
            if menu(ui, "Copy") {
                self.action = Some(Copy(false));
            }
            if menu(ui, "Cut") {
                self.action = Some(Copy(true));
            }
            if menu(ui, "Paste here") {
                self.action = Some(Paste);
            }
            if single && menu(ui, "Copy path") {
                ui.ctx().copy_text(e.path.display().to_string());
            }
            ui.separator();
            if single && menu(ui, "Rename") {
                self.action = Some(Rename);
            }
            if menu(ui, "Move to Recycle Bin") {
                self.action = Some(Delete);
            }
            if single && menu(ui, "Properties") {
                self.action = Some(Properties);
            }
        });
        a.on_hover_text(e.path.display().to_string());
    }
}
