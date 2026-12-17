use eframe::egui::*;
use std::{env, fs, path::PathBuf, sync::Arc};

pub const BG: Color32 = Color32::from_rgb(16, 16, 19);
pub const SURFACE: Color32 = Color32::from_rgb(24, 24, 28);
pub const FIELD: Color32 = Color32::from_rgb(31, 31, 36);
pub const RAISED: Color32 = Color32::from_rgb(40, 40, 46);
pub const LINE: Color32 = Color32::from_rgb(48, 48, 54);
pub const TEXT: Color32 = Color32::from_rgb(242, 241, 243);
pub const SUB: Color32 = Color32::from_rgb(178, 177, 188);
pub const MUTED: Color32 = Color32::from_rgb(143, 142, 155);
pub const ORANGE: Color32 = Color32::from_rgb(255, 122, 68);
pub const WARM: Color32 = Color32::from_rgb(255, 162, 93);
pub const EMBER: Color32 = Color32::from_rgb(66, 40, 34);

pub const FOLDER: &str = "\u{e8b7}";
pub const CLOSE: &str = "\u{e711}";
pub const PLUS: &str = "\u{e710}";
pub const SETTINGS: &str = "\u{e713}";
pub const DRIVE: &str = "\u{eda2}";
pub const SEARCH: &str = "\u{e721}";
pub const REFRESH: &str = "\u{e72c}";
pub const GRID: &str = "\u{e80a}";
pub const LIST: &str = "\u{e8fd}";

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let system =
        PathBuf::from(env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    for (name, files, family) in [
        ("ui", vec!["segoeui.ttf"], FontFamily::Proportional),
        (
            "bold",
            vec!["seguisb.ttf", "segoeuib.ttf"],
            FontFamily::Name("bold".into()),
        ),
        (
            "symbols",
            vec!["SegoeIcons.ttf", "segmdl2.ttf"],
            FontFamily::Name("symbols".into()),
        ),
    ] {
        let mut list = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        if let Some(data) = files
            .iter()
            .find_map(|file| fs::read(system.join(file)).ok())
        {
            fonts
                .font_data
                .insert(name.into(), Arc::new(FontData::from_owned(data)));
            list.insert(0, name.into());
        }
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = FIELD;
    v.window_stroke = Stroke::new(1_f32, LINE);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(9);
    v.extreme_bg_color = BG;
    v.faint_bg_color = FIELD;
    v.selection.bg_fill = Color32::from_rgb(132, 62, 35);
    v.selection.stroke = Stroke::new(1_f32, WARM);
    v.hyperlink_color = ORANGE;
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.inactive.bg_fill = RAISED;
    v.widgets.inactive.fg_stroke.color = SUB;
    v.widgets.inactive.corner_radius = CornerRadius::same(6);
    v.widgets.hovered.bg_stroke = Stroke::new(1_f32, ORANGE);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(62, 54, 51);
    v.widgets.active.bg_stroke = Stroke::new(1_f32, ORANGE);
    v.widgets.active.weak_bg_fill = EMBER;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.spacing.item_spacing = vec2(8., 6.);
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.interact_size.y = 28.;
        s.spacing.menu_margin = Margin::same(6);
        s.spacing.window_margin = Margin::same(20);
        s.spacing.scroll.bar_width = 6.;
    });
}

pub fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(size)
    }
}

pub fn label(p: &Painter, x: f32, y: f32, s: &str, size: f32, c: Color32, bold: bool) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, s, font(size, bold), c);
}

pub fn clipped(p: &Painter, r: Rect, s: &str, size: f32, c: Color32, bold: bool) {
    if r.width() < 2. {
        return;
    }
    let mut job = eframe::egui::text::LayoutJob::simple_singleline(s.into(), font(size, bold), c);
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    p.galley(pos2(r.left(), r.center().y - g.size().y * 0.5), g, c);
}

pub fn glyph(p: &Painter, at: Pos2, g: &str, size: f32, c: Color32) {
    p.text(
        at,
        Align2::CENTER_CENTER,
        g,
        FontId::new(size, FontFamily::Name("symbols".into())),
        c,
    );
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn border(p: &Painter, r: Rect, rad: u8, c: Color32) {
    p.rect_stroke(r, rad, Stroke::new(1_f32, c), StrokeKind::Inside);
}

pub fn tool(ui: &mut Ui, r: Rect, g: &str, tip: &str, active: bool) -> Response {
    let response = ui
        .interact(r, ui.id().with(("button", tip)), Sense::click())
        .on_hover_text(tip)
        .on_hover_cursor(CursorIcon::PointingHand);
    let hot = response.hovered() || response.is_pointer_button_down_on();
    if active || hot {
        ui.painter()
            .rect_filled(r, 7, if active { EMBER } else { RAISED });
    }
    glyph(
        ui.painter(),
        r.center(),
        g,
        16.,
        if active {
            ORANGE
        } else if hot {
            TEXT
        } else {
            SUB
        },
    );
    response
}

pub fn child(ui: &mut Ui, r: Rect, key: impl std::hash::Hash) -> Ui {
    let mut u = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .id_salt(key)
            .layout(Layout::top_down(Align::Min)),
    );
    u.set_clip_rect(r.intersect(ui.clip_rect()));
    u
}

fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let at = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f) as u8;
    Color32::from_rgb(at(a.r(), b.r()), at(a.g(), b.g()), at(a.b(), b.b()))
}

fn strip(mesh: &mut Mesh, top: Pos2, bottom: Pos2, c1: Color32, c2: Color32, start: bool) {
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(top, c1);
    mesh.colored_vertex(bottom, c2);
    if !start {
        mesh.add_triangle(i - 2, i - 1, i);
        mesh.add_triangle(i, i - 1, i + 1);
    }
}

pub fn glow(p: &Painter, r: Rect, t: f32) {
    let mut mesh = Mesh::default();
    for k in 0..=18 {
        let f = k as f32 / 18.;
        let x = r.left() + f * r.width();
        let c = mix(
            Color32::from_rgb(255, 67, 36),
            Color32::from_rgb(255, 169, 71),
            0.5 + 0.5 * (f * 4. - t * 1.5).sin(),
        );
        strip(
            &mut mesh,
            pos2(x, r.top()),
            pos2(x, r.bottom()),
            c,
            c,
            k == 0,
        );
    }
    p.add(mesh);
}

pub fn lava(p: &Painter, r: Rect, t: f32) {
    let p = p.with_clip_rect(r);
    let mut mesh = Mesh::default();
    let at = |x: f32, layer: f32| {
        let shift = t * 0.28 + layer * 0.45;
        r.bottom()
            - r.height()
                * (0.33
                    + 0.135 * (x * 4.2 + shift).sin()
                    + 0.073 * (x * 7.6 - shift * 1.6).sin()
                    + 0.044 * (x * 10. + shift * 1.3).cos()
                    - layer * 0.055)
    };
    for k in 0..=64 {
        let x = k as f32 / 64.;
        let px = r.left() + r.width() * x;
        let y = at(x, 0.);
        let c = mix(
            Color32::from_rgb(70, 26, 23),
            Color32::from_rgb(162, 54, 24),
            0.5 + 0.5 * (x * 4. + t * 0.6).sin(),
        );
        strip(
            &mut mesh,
            pos2(px, y - r.height() * 0.37),
            pos2(px, y),
            Color32::TRANSPARENT,
            c,
            k == 0,
        );
    }
    for j in 0..4 {
        for k in 0..=64 {
            let x = k as f32 / 64.;
            let px = r.left() + r.width() * x;
            let y = at(x, j as f32);
            let f = 0.5 + 0.5 * (x * 5. + j as f32 * 2. + t * 0.7).cos();
            let c = mix(
                Color32::from_rgb(186, 43, 19),
                Color32::from_rgb(255, 154, 62),
                f,
            );
            let dim = [0.95, 0.58, 0.4, 0.16][j];
            strip(
                &mut mesh,
                pos2(px, y),
                pos2(px, r.bottom() + 1.),
                c.gamma_multiply(dim),
                Color32::from_rgb(24, 14, 18),
                k == 0,
            );
        }
    }
    p.add(mesh);
    for j in 0..12 {
        let mut line = Vec::with_capacity(65);
        for k in 0..=64 {
            let x = k as f32 / 64.;
            let l = j as f32 * 0.32 - 1.6;
            line.push(pos2(r.left() + r.width() * x, at(x, l)));
        }
        let alpha = if j == 5 { 180 } else { 32 };
        p.add(Shape::line(
            line,
            Stroke::new(1_f32, Color32::from_rgba_unmultiplied(255, 142, 71, alpha)),
        ));
    }
    for j in 0..17 {
        let f = j as f32;
        let x = (f * 0.618 + 0.05 * (t * 0.2 + f).sin()).rem_euclid(1.);
        let age = (t * 0.095 + f * 0.31).fract();
        let y = at(x, 0.) - age * r.height() * 0.43;
        let c = ORANGE.gamma_multiply((age * std::f32::consts::PI).sin() * 0.65);
        p.circle_filled(
            pos2(r.left() + r.width() * x, y),
            0.7 + (f * 2.73).sin() * 0.45,
            c,
        );
    }
}
