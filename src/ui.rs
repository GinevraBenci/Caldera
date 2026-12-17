use crate::{
    app::{
        Action::{self, *},
        Dialog, Explorer,
    },
    config,
    model::{self, Column, Entry, Search, title},
    shell,
    theme::*,
};
use eframe::egui::{self, *};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

mod dialogs;
mod files;
mod navigation;

#[derive(Clone)]
enum Payload {
    Tab(usize),
    Favorite(usize),
    Files(Vec<PathBuf>),
}

fn menu(ui: &mut Ui, name: &str) -> bool {
    ui.set_min_width(164.);
    if ui
        .add_sized([ui.available_width(), 28.], Button::new(name).frame(false))
        .clicked()
    {
        ui.close_menu();
        true
    } else {
        false
    }
}

fn select_text(u: &mut Ui, mut out: egui::text_edit::TextEditOutput, len: usize) {
    out.response.request_focus();
    out.state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(len),
        )));
    out.state.store(u.ctx(), out.response.id);
}

impl Explorer {
    pub fn draw(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let area = ui.max_rect();
                let side = (area.width() * 0.183).clamp(176., 236.);
                let main = Rect::from_min_max(
                    pos2(area.left() + side, area.top() + 54.),
                    area.max - vec2(14., 14.),
                );
                let nav = rect(area.left(), area.top(), side, area.height());
                self.sidebar(ui, nav);
                self.tab_bar(ui, rect(main.left(), area.top() + 7., main.width(), 43.));
                let p = ui.painter().clone();
                p.rect_filled(
                    main.translate(vec2(0., 4.)),
                    14,
                    Color32::from_black_alpha(45),
                );
                p.rect_filled(main, 14, SURFACE);
                border(&p, main, 14, Color32::from_rgb(38, 38, 44));
                let x = main.left() + 18.;
                let width = main.width() - 36.;
                self.navigation(ui, rect(x, main.top() + 16., width, 38.));
                let mut y = main.top() + 66.;
                if self.tab().filters {
                    self.filters(ui, rect(x, y, width, 36.));
                    y += 46.;
                }
                let elapsed = (self.now - self.tab().animate) as f32;
                let drift = if self.prefs.motion {
                    (1. - elapsed / 0.22).clamp(0., 1.).powi(3) * 9.
                } else {
                    0.
                };
                self.commands(ui, rect(x + drift, y, width - drift, 56.));
                y += 65.;
                let bottom = main.bottom() - 38.;
                self.files(
                    ui,
                    rect(
                        main.left() + 12.,
                        y,
                        main.width() - 24.,
                        (bottom - y - 3.).max(1.),
                    ),
                );
                self.status(ui, rect(x, bottom, width, 37.));
                if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
                    border(&p, main.shrink(3.), 12, ORANGE);
                }
                if let Some(drag) = DragAndDrop::payload::<Payload>(ctx)
                    && let Payload::Files(items) = drag.as_ref()
                    && let Some(pos) = ctx.pointer_hover_pos()
                {
                    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("drag")));
                    let box_ = Rect::from_min_size(pos + vec2(14., 14.), vec2(137., 34.));
                    painter.rect_filled(box_, 8, EMBER);
                    border(&painter, box_, 8, ORANGE);
                    let verb = if ctx.input(|i| i.modifiers.ctrl) {
                        "Copy"
                    } else {
                        "Move"
                    };
                    label(
                        &painter,
                        box_.left() + 12.,
                        box_.center().y,
                        &format!("{verb} · {} items", items.len()),
                        14.,
                        TEXT,
                        true,
                    );
                }
            });
        self.dialog(ctx);
    }

    fn file_target(&mut self, r: &Response, dest: &Path) {
        if r.contains_pointer() {
            self.drop_target = Some(dest.into());
            if let Some(payload) = r.dnd_hover_payload::<Payload>()
                && let Payload::Files(items) = payload.as_ref()
            {
                border(&r.ctx.layer_painter(r.layer_id), r.rect, 7, ORANGE);
                if r.dnd_release_payload::<Payload>().is_some() {
                    let moving = !r.ctx.input(|i| i.modifiers.ctrl);
                    self.action = Some(Transfer(items.clone(), dest.into(), moving));
                }
            }
        }
    }

    fn status(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.hline(r.x_range(), r.top(), Stroke::new(1_f32, LINE));
        let y = r.center().y;
        let t = self.tab();
        let s = &t.snapshot;
        let text = if let Some((msg, _)) = &self.toast {
            msg.clone()
        } else if self.busy() {
            "File operation in progress…".into()
        } else if !t.selected.is_empty() {
            if t.selected.len() == 1 {
                t.selected
                    .iter()
                    .next()
                    .map(|v| v.display().to_string())
                    .unwrap_or_default()
            } else {
                format!("{} selected", t.selected.len())
            }
        } else {
            let mut status: String = if t.cancelled {
                "Stopped".into()
            } else if !s.done {
                "Scanning…".into()
            } else if t.search.active() {
                "Search complete".into()
            } else {
                "Ready".into()
            };
            if t.search.active() || !s.done {
                status.push_str(&format!("    ·    {} scanned", s.scanned));
            }
            if s.skipped > 0 {
                status.push_str(&format!("    ·    {} skipped", s.skipped));
            }
            status
        };
        p.circle_filled(
            pos2(r.left() + 6., y),
            3.,
            if s.done && !self.busy() { ORANGE } else { WARM },
        );
        let cancel = !s.done;
        clipped(
            &p,
            rect(r.left() + 18., r.top(), r.width() - 245., r.height()),
            &text,
            13.,
            if self.toast.is_some() { WARM } else { SUB },
            false,
        );
        if cancel {
            if ui
                .put(
                    rect(r.right() - 104., y - 13., 100., 26.),
                    Button::new("Stop scan"),
                )
                .clicked()
            {
                self.action = Some(Cancel);
            }
        } else {
            for (x, w, txt, on) in [
                (r.right() - 217., 105., "Hidden files", self.prefs.hidden),
                (r.right() - 104., 104., "Extensions", self.prefs.extensions),
            ] {
                let a = ui
                    .interact(rect(x, y - 13., w, 26.), ui.id().with(txt), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let color = if a.hovered() {
                    TEXT
                } else if on {
                    SUB
                } else {
                    MUTED
                };
                glyph(
                    &p,
                    pos2(x + 10., y),
                    if on { "\u{e73a}" } else { "\u{e739}" },
                    13.,
                    if on { ORANGE } else { MUTED },
                );
                label(&p, x + 23., y, txt, 13., color, false);
                if a.clicked() {
                    if txt == "Extensions" {
                        self.prefs.extensions = !self.prefs.extensions;
                    } else {
                        self.prefs.hidden = !self.prefs.hidden;
                        self.reset_visibility();
                    }
                    self.dirty = true;
                }
            }
        }
    }

    fn reset_visibility(&mut self) {
        for t in &mut self.tabs {
            t.scan = None;
            t.cancelled = false;
            t.snapshot = Default::default();
            t.clear_selection();
        }
    }
}
