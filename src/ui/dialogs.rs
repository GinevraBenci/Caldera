use super::*;

impl Explorer {
    pub(super) fn dialog(&mut self, ctx: &Context) {
        let Some(mut prompt) = self.prompt.take() else {
            return;
        };
        let (title_text, ok) = match &prompt.dialog {
            Dialog::Folder(_) => ("New folder", "Create"),
            Dialog::Rename(_) => ("Rename", "Rename"),
            Dialog::Favorite(Some(_), _) => ("Rename favorite", "Save"),
            Dialog::Favorite(None, _) => ("Add to favorites", "Add"),
            Dialog::Recycle(_) => ("Move to Recycle Bin?", "Recycle"),
            Dialog::Settings => ("Settings", "Done"),
        };
        let mut submit = false;
        let mut cancel = false;
        let settings = matches!(prompt.dialog, Dialog::Settings);
        let response = Modal::new(Id::new("prompt"))
            .frame(Frame::window(&ctx.style()).inner_margin(Margin::same(20)))
            .backdrop_color(Color32::from_black_alpha(146))
            .show(ctx, |ui| {
                ui.set_width(if settings { 440. } else { 375. });
                ui.label(RichText::new(title_text).font(font(21., true)));
                ui.add_space(10.);
                match &prompt.dialog {
                    Dialog::Settings => {
                        ScrollArea::vertical()
                            .max_height(325.)
                            .show(ui, |u| self.preferences(u));
                    }
                    Dialog::Recycle(paths) => {
                        let name = if paths.len() == 1 {
                            title(&paths[0])
                        } else {
                            format!("{} items", paths.len())
                        };
                        ui.label(&name);
                        ui.add_space(5.);
                        ui.label(
                            RichText::new(
                                "Windows may ask for confirmation if an item cannot be recycled.",
                            )
                            .size(13.)
                            .color(SUB),
                        );
                    }
                    other => {
                        if let Dialog::Favorite(_, p) = other {
                            ui.label(RichText::new(p.to_string_lossy()).size(13.).color(SUB));
                        }
                        let out = TextEdit::singleline(&mut prompt.input)
                            .desired_width(f32::INFINITY)
                            .margin(Margin::same(9))
                            .show(ui);
                        if prompt.first {
                            let len = if let Dialog::Rename(path) = other {
                                path.file_stem()
                                    .map(|s| s.to_string_lossy().chars().count())
                                    .unwrap_or_default()
                            } else {
                                prompt.input.chars().count()
                            };
                            select_text(ui, out, len);
                        }
                    }
                }
                if !prompt.error.is_empty() {
                    ui.colored_label(ORANGE, &prompt.error);
                }
                ui.add_space(15.);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let btn = Button::new(RichText::new(ok).strong().color(BG))
                        .fill(ORANGE)
                        .corner_radius(7);
                    if ui.add_sized([88., 34.], btn).clicked() {
                        submit = true;
                    }
                    if !settings && ui.add_sized([80., 34.], Button::new("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if !prompt.first && ctx.input(|i| i.key_pressed(Key::Enter)) && !settings {
            submit = true;
        }
        prompt.first = false;
        if cancel || response.should_close() || matches!(self.action, Some(Go(_))) {
            return;
        }
        if submit {
            match self.submit(ctx, &prompt) {
                Ok(()) => return,
                Err(e) => prompt.error = e,
            }
        }
        self.prompt = Some(prompt);
    }

    fn preferences(&mut self, ui: &mut Ui) {
        if ui
            .checkbox(&mut self.prefs.hidden, "Show hidden files and folders")
            .changed()
        {
            self.reset_visibility();
            self.dirty = true;
        }
        if ui
            .checkbox(&mut self.prefs.extensions, "Show file extensions")
            .changed()
        {
            self.dirty = true;
        }
        if ui
            .checkbox(&mut self.prefs.motion, "Animate lava and transitions")
            .changed()
        {
            self.dirty = true;
        }
        ui.add_space(9.);
        ui.separator();
        ui.add_space(6.);
        ui.label(RichText::new("Windows context menu").font(font(16., true)));
        ui.label(
            RichText::new(
                "Add “Open in Caldera” for this user on folders, drives and folder backgrounds.",
            )
            .color(SUB)
            .size(14.),
        );
        ui.horizontal(|u| {
            for (name, enable) in [("Add command", true), ("Remove command", false)] {
                if u.button(name).clicked() {
                    match shell::context_menu(enable) {
                        Ok(()) => self.tell(if enable {
                            "Context menu added"
                        } else {
                            "Context menu removed"
                        }),
                        Err(e) => self.tell(e),
                    }
                }
            }
        });
        if let Some((msg, _)) = &self.toast {
            ui.colored_label(WARM, msg);
        }
        ui.add_space(9.);
        ui.separator();
        ui.add_space(6.);
        ui.label(RichText::new("Drag and drop").font(font(16., true)));
        ui.label(RichText::new("Drag to a folder, favorite or tab to move. Hold Ctrl to copy or start with Alt to drag to another app.").color(SUB).size(14.));
        ui.add_space(7.);
        if ui.button("Open settings folder").clicked()
            && let Some(path) = config::location().parent()
        {
            self.action = Some(Go(path.to_owned()));
            self.dirty = true;
        }
    }
}
