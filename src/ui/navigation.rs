use super::*;

fn favorite_icon(path: &Path) -> &'static str {
    match title(path).to_lowercase().as_str() {
        "desktop" => "\u{e770}",
        "downloads" => "\u{e896}",
        "documents" => "\u{e8a5}",
        "pictures" => "\u{e91b}",
        "music" => "\u{e8d6}",
        "videos" => "\u{e714}",
        _ => FOLDER,
    }
}

impl Explorer {
    pub(super) fn sidebar(&mut self, ui: &mut Ui, area: Rect) {
        let p = ui.painter().clone();
        let x = area.left() + 14.;
        let w = area.width() - 28.;
        let t = self.motion_time;
        p.image(
            self.logo.id(),
            rect(x + 2., 19., 36., 36.),
            rect(0., 0., 1., 1.),
            Color32::WHITE,
        );
        label(&p, x + 46., 36., "Caldera", 23., TEXT, true);
        let base = area.bottom();
        let lava_h = (area.height() * 0.18).clamp(80., 172.);
        lava(
            &p,
            rect(area.left(), base - lava_h, area.width(), lava_h),
            t,
        );
        let mut u = child(ui, rect(x, 76., w, base - lava_h - 110.), "places");
        let favorites = self.prefs.favorites.len();
        ScrollArea::vertical()
            .id_salt("favorites")
            .auto_shrink([false, false])
            .show(&mut u, |u| {
                u.spacing_mut().item_spacing.y = 2.;
                self.place(u, "Home", "\u{e80f}", &config::home(), None);
                u.add_space(12.);
                let (header, _) =
                    u.allocate_exact_size(vec2(u.available_width(), 32.), Sense::hover());
                label(
                    u.painter(),
                    x + 12.,
                    header.center().y,
                    "FAVORITES",
                    11.5,
                    MUTED,
                    true,
                );
                if tool(
                    u,
                    rect(header.right() - 30., header.top() + 2., 28., 28.),
                    PLUS,
                    "Add current folder",
                    false,
                )
                .clicked()
                {
                    self.action = Some(Add(self.tab().state.path.clone()));
                }
                for i in 0..favorites {
                    let fav = self.prefs.favorites[i].clone();
                    self.place(u, &fav.name, favorite_icon(&fav.path), &fav.path, Some(i));
                }
                u.add_space(15.);
                let (r, _) = u.allocate_exact_size(vec2(u.available_width(), 37.), Sense::hover());
                u.painter()
                    .hline(r.shrink(10.).x_range(), r.top(), Stroke::new(1_f32, LINE));
                label(
                    u.painter(),
                    x + 12.,
                    r.center().y + 3.,
                    "DRIVES",
                    11.5,
                    MUTED,
                    true,
                );
                for path in self.drives.clone() {
                    let name =
                        format!("Drive  ({})", path.to_string_lossy().trim_end_matches('\\'));
                    self.place(u, &name, DRIVE, &path, None);
                }
            });
        let settings = rect(x, base - lava_h - 30., w, 38.);
        let a = ui
            .interact(settings, ui.id().with("settings"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if a.hovered() {
            p.rect_filled(settings, 8, RAISED);
        }
        glyph(&p, pos2(x + 21., settings.center().y), SETTINGS, 17., SUB);
        label(
            &p,
            x + 43.,
            settings.center().y,
            "Settings",
            15.,
            SUB,
            false,
        );
        if a.clicked() {
            self.action = Some(Settings);
        }
    }

    fn place(&mut self, u: &mut Ui, name: &str, g: &str, path: &Path, index: Option<usize>) {
        let (r, a) = u.allocate_exact_size(
            vec2(u.available_width() - 4., 38.),
            if index.is_some() {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        let a = a
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(path.display().to_string());
        let active = self.tab().state.path == path;
        let p = u.painter().clone();
        if active || a.hovered() {
            p.rect_filled(r, 8, if active { EMBER } else { FIELD });
        }
        if active {
            glow(
                &p,
                rect(r.left() + 1., r.center().y - 9., 3., 18.),
                self.motion_time,
            );
        }
        let color = if active {
            ORANGE
        } else if a.hovered() {
            TEXT
        } else {
            SUB
        };
        glyph(&p, pos2(r.left() + 21., r.center().y), g, 17., color);
        clipped(
            &p,
            rect(r.left() + 43., r.top(), r.width() - 55., r.height()),
            name,
            15.,
            if active { WARM } else { color },
            active,
        );
        if a.clicked() {
            self.action = Some(Go(path.to_path_buf()));
        }
        if a.middle_clicked() {
            self.action = Some(NewTab(path.to_path_buf()));
        }
        if let Some(i) = index {
            if a.drag_started() {
                a.dnd_set_drag_payload(Payload::Favorite(i));
            }
            if let Some(payload) = a.dnd_hover_payload::<Payload>()
                && let Payload::Favorite(from) = payload.as_ref()
                && *from != i
            {
                let y = if *from > i { r.top() } else { r.bottom() };
                p.hline(r.x_range(), y, Stroke::new(2_f32, ORANGE));
                if a.dnd_release_payload::<Payload>().is_some() {
                    self.action = Some(Move(*from, i));
                }
            }
        }
        self.file_target(&a, path);
        a.context_menu(|ui| {
            if menu(ui, "Open in new tab") {
                self.action = Some(NewTab(path.to_path_buf()));
            }
            if let Some(i) = index {
                ui.separator();
                if menu(ui, "Rename") {
                    self.action = Some(Edit(i));
                }
                if i > 0 && menu(ui, "Move up") {
                    self.action = Some(Move(i, i - 1));
                }
                if i + 1 < self.prefs.favorites.len() && menu(ui, "Move down") {
                    self.action = Some(Move(i, i + 1));
                }
                if menu(ui, "Remove favorite") {
                    self.action = Some(Remove(i));
                }
            }
        });
    }

    pub(super) fn tab_bar(&mut self, ui: &mut Ui, r: Rect) {
        let mut u = child(
            ui,
            rect(r.left(), r.top(), r.width() - 45., r.height()),
            "tab bar",
        );
        let width = ((r.width() - 47.) / self.tabs.len() as f32 - 5.).clamp(125., 199.);
        ScrollArea::horizontal()
            .id_salt("tabs")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut u, |u| {
                u.horizontal(|u| {
                    u.spacing_mut().item_spacing.x = 5.;
                    for i in 0..self.tabs.len() {
                        let active = self.active == i;
                        let (r, _) = u.allocate_exact_size(vec2(width, 40.), Sense::hover());
                        let path = self.tabs[i].state.path.clone();
                        let id = u.id().with(("tab", self.tabs[i].id));
                        let mut body = r;
                        body.max.x -= 31.;
                        let a = u
                            .interact(body, id, Sense::click_and_drag())
                            .on_hover_text(path.display().to_string())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let p = u.painter().clone();
                        if active || a.hovered() {
                            p.rect_filled(r, 9, if active { FIELD } else { SURFACE });
                        }
                        if active {
                            let pct = if self.prefs.motion {
                                ((self.now - self.tab().animate) * 5.).clamp(0.03, 1.) as f32
                            } else {
                                1.
                            };
                            glow(
                                &p,
                                rect(r.left() + 12., r.bottom() - 2., (width - 24.) * pct, 2.),
                                self.motion_time,
                            );
                            if self.reveal_tab {
                                a.scroll_to_me(Some(Align::Center));
                                self.reveal_tab = false;
                            }
                        }
                        let g = if self.tabs[i].search.active() {
                            SEARCH
                        } else {
                            FOLDER
                        };
                        glyph(
                            &p,
                            pos2(r.left() + 19., r.center().y),
                            g,
                            15.,
                            if active { ORANGE } else { MUTED },
                        );
                        clipped(
                            &p,
                            rect(r.left() + 36., r.top(), width - 70., r.height()),
                            &title(&path),
                            14.,
                            if active { TEXT } else { SUB },
                            active,
                        );
                        let x = u
                            .interact(
                                rect(r.right() - 30., r.center().y - 12., 24., 24.),
                                id.with("x"),
                                Sense::click(),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if x.hovered() {
                            p.rect_filled(x.rect, 5, RAISED);
                        }
                        glyph(
                            &p,
                            x.rect.center(),
                            CLOSE,
                            11.,
                            if x.hovered() { TEXT } else { MUTED },
                        );
                        if a.clicked() {
                            self.action = Some(Switch(i));
                        }
                        if x.clicked() || a.middle_clicked() {
                            self.action = Some(Close(i));
                        }
                        if a.drag_started() {
                            a.dnd_set_drag_payload(Payload::Tab(i));
                        }
                        if let Some(payload) = a.dnd_hover_payload::<Payload>()
                            && let Payload::Tab(from) = payload.as_ref()
                            && *from != i
                        {
                            border(&p, r, 8, ORANGE);
                            if a.dnd_release_payload::<Payload>().is_some() {
                                self.action = Some(Reorder(*from, i));
                            }
                        }
                        self.file_target(&a, &path);
                        a.context_menu(|ui| {
                            if menu(ui, "Duplicate tab") {
                                self.action = Some(Duplicate(i));
                            }
                            if menu(ui, "Close tab") {
                                self.action = Some(Close(i));
                            }
                        });
                    }
                });
            });
        let pos = (r.left() + (width + 5.) * self.tabs.len() as f32 + 2.).min(r.right() - 37.);
        if tool(
            ui,
            rect(pos, r.top() + 3., 34., 34.),
            PLUS,
            "New tab  ·  Ctrl+T",
            false,
        )
        .clicked()
        {
            self.action = Some(NewTab(self.tab().state.path.clone()));
        }
    }

    pub(super) fn navigation(&mut self, ui: &mut Ui, r: Rect) {
        let small = r.width() < 710.;
        let step = if small { 31. } else { 36. };
        let x = r.left();
        let y = r.top();
        let p = ui.painter().clone();
        for (i, (g, tip, cmd)) in [
            ("\u{e72b}", "Back  ·  Alt+Left", Back),
            ("\u{e72a}", "Forward  ·  Alt+Right", Forward),
            ("\u{e74a}", "Up  ·  Alt+Up", Up),
            (REFRESH, "Refresh  ·  F5", Refresh),
        ]
        .into_iter()
        .enumerate()
        {
            if tool(
                ui,
                rect(x + i as f32 * step, y + 2., step - 2., 34.),
                g,
                tip,
                false,
            )
            .clicked()
            {
                self.action = Some(cmd);
            }
        }
        let sw = (r.width() * 0.31).clamp(193., 345.);
        let addr = rect(x + step * 4. + 7., y, r.width() - step * 4. - sw - 18., 38.);
        let search = rect(r.right() - sw, y, sw, 38.);
        p.rect_filled(addr, 9, FIELD);
        p.rect_filled(search, 9, FIELD);
        if let Some(input) = &mut self.address {
            border(&p, addr, 9, ORANGE);
            let mut child = child(ui, addr.shrink2(vec2(10., 4.)), "address");
            let out = TextEdit::singleline(input)
                .id(Id::new("address"))
                .vertical_align(Align::Center)
                .min_size(child.available_size())
                .desired_width(f32::INFINITY)
                .frame(false)
                .show(&mut child);
            if self.focus_address {
                select_text(&mut child, out, input.chars().count());
                self.focus_address = false;
            } else if ui.input(|i| i.key_pressed(Key::Enter)) {
                let path = PathBuf::from(input.trim().trim_matches('"'));
                let path = if path == Path::new("~") {
                    config::home()
                } else if path.is_absolute() {
                    path
                } else {
                    self.tab().state.path.join(path)
                };
                self.action = Some(Go(std::path::absolute(&path).unwrap_or(path)));
                self.address = None;
            } else if out.response.lost_focus() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.address = None;
            }
        } else {
            self.crumbs(ui, addr);
        }

        glyph(
            &p,
            pos2(search.left() + 19., search.center().y),
            SEARCH,
            15.,
            MUTED,
        );
        let active = self.tab().search.active();
        let filters = self.tab().filters;
        let id = Id::new(("query", self.tab().id));
        let edit = rect(
            search.left() + 32.,
            y + 3.,
            sw - if active { 101. } else { 72. },
            32.,
        );
        let hint = if self.tab().search.drive {
            "Search drive"
        } else {
            "Search folder"
        };
        let mut sub = child(ui, edit, "search");
        let result = TextEdit::singleline(&mut self.tab_mut().search.text)
            .id(id)
            .frame(false)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .min_size(edit.size())
            .vertical_align(Align::Center)
            .show(&mut sub);
        if result.response.has_focus() {
            border(&p, search, 9, ORANGE);
        }
        if self.focus_search {
            select_text(&mut sub, result, self.tab().search.text.chars().count());
            self.focus_search = false;
        } else if result.response.changed() {
            self.tab_mut().search.ordered = false;
            self.action = Some(Refilter);
        } else if result.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.action = Some(Clear);
        }
        if active
            && tool(
                ui,
                rect(search.right() - 66., y + 4., 29., 30.),
                CLOSE,
                "Clear search",
                false,
            )
            .clicked()
        {
            self.action = Some(Clear);
        }
        if tool(
            ui,
            rect(search.right() - 34., y + 4., 30., 30.),
            "\u{e71c}",
            "Search filters and scope",
            filters,
        )
        .clicked()
        {
            self.tab_mut().filters = !filters;
        }
    }

    fn crumbs(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let mut full = self
            .tab()
            .state
            .path
            .ancestors()
            .map(Path::to_owned)
            .collect::<Vec<_>>();
        let mut left = r.left() + 10.;
        let width = r.width() - 42.;
        let mut remaining = width;
        let mut visible = Vec::new();
        for path in full.drain(..) {
            let name = title(&path);
            let w = p
                .layout_no_wrap(name.clone(), font(14.5, false), TEXT)
                .size()
                .x
                + 13.;
            if !visible.is_empty() && remaining < w + 15. {
                break;
            }
            visible.push((path, name, w.min(remaining.max(0.))));
            remaining -= w + 15.;
        }
        let n = visible.len();
        for (i, (path, name, w)) in visible.into_iter().rev().enumerate() {
            if i > 0 {
                glyph(&p, pos2(left + 7., r.center().y), "\u{e76c}", 10., MUTED);
                left += 15.;
            }
            let part = rect(left, r.top() + 4., w, r.height() - 8.);
            let a = ui
                .interact(part, ui.id().with(("crumb", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(path.display().to_string());
            if a.hovered() {
                p.rect_filled(part, 6, RAISED);
            }
            clipped(
                &p,
                part.shrink2(vec2(5., 0.)),
                &name,
                14.5,
                if i + 1 == n { TEXT } else { SUB },
                false,
            );
            if a.clicked() {
                self.action = Some(if i + 1 == n {
                    Address
                } else {
                    Go(path.clone())
                });
            }
            if a.middle_clicked() {
                self.action = Some(NewTab(path.clone()));
            }
            self.file_target(&a, &path);
            left += w;
        }
        let a = ui
            .interact(
                rect(left, r.top(), r.right() - left, r.height()),
                ui.id().with("edit path"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::Text)
            .on_hover_text("Edit path  ·  Ctrl+L");
        if a.clicked() {
            self.action = Some(Address);
        }
        glyph(
            &p,
            pos2(r.right() - 17., r.center().y),
            "\u{e70f}",
            13.,
            MUTED,
        );
    }

    pub(super) fn filters(&mut self, ui: &mut Ui, r: Rect) {
        let start = self.tab().search.clone();
        let mut u = child(ui, r, "filters");
        let small = r.width() < 765.;
        u.horizontal_centered(|u| {
            u.spacing_mut().item_spacing.x = if small { 4. } else { 8. };
            let search = &mut self.tab_mut().search;
            ComboBox::from_id_salt("scope")
                .width(if small { 101. } else { 125. })
                .selected_text(if search.drive { "Drive" } else { "Folder" })
                .show_ui(u, |ui| {
                    ui.selectable_value(&mut search.drive, false, "Current folder");
                    ui.selectable_value(&mut search.drive, true, "Whole drive");
                })
                .response
                .on_hover_text("Include all subfolders");
            let w = (r.width() - if small { 467. } else { 570. }).clamp(76., 221.);
            u.add_sized(
                [w, 30.],
                TextEdit::singleline(&mut search.types).hint_text("Type: png, txt"),
            )
            .on_hover_text("Extensions separated by commas, or folder / file");
            for (key, list, idx) in [
                ("size", &model::SIZES, &mut search.size),
                ("date", &model::DATES, &mut search.date),
            ] {
                ComboBox::from_id_salt(key)
                    .width(if small { 105. } else { 132. })
                    .selected_text(list[*idx])
                    .show_ui(u, |u| {
                        for (i, s) in list.iter().enumerate() {
                            u.selectable_value(idx, i, *s);
                        }
                    });
            }
            let mut fuzzy = !search.exact;
            if u.checkbox(&mut fuzzy, "Fuzzy").changed() {
                search.exact = !fuzzy;
            }
            if u.button("Reset").clicked() {
                *search = Search::default();
            }
        });
        if self.tab().search != start {
            self.tab_mut().search.ordered = false;
            self.action = Some(Refilter);
        }
    }
}
