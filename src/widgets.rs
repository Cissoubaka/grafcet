//! Small Windows-11-looking controls placed at the original forms' exact coordinates.

use crate::gdi_text::TFont;
use egui::{Color32, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

/// Convert a Delphi font height in pixels (character height) to an egui font size for Arial.
pub fn px(h: f32) -> f32 {
    // egui's font size is the em size, like Delphi's negative Font.Height
    h
}

pub fn ui_font(h: f32) -> FontId {
    FontId::new(px(h), FontFamily::Proportional)
}
pub fn ui_bold(h: f32) -> FontId {
    FontId::new(px(h), FontFamily::Name("bold".into()))
}

pub const BTN_FACE: Color32 = Color32::from_rgb(240, 240, 240);
pub const DISABLED: Color32 = Color32::from_rgb(160, 160, 160);

// Delphi colour constants used by the forms
pub const CL_RED: Color32 = Color32::from_rgb(255, 0, 0);
pub const CL_GREEN: Color32 = Color32::from_rgb(0, 128, 0);
pub const CL_TEAL: Color32 = Color32::from_rgb(0, 128, 128);
pub const CL_BLUE: Color32 = Color32::from_rgb(0, 0, 255);
pub const CL_PURPLE: Color32 = Color32::from_rgb(128, 0, 128);
pub const CL_MAROON: Color32 = Color32::from_rgb(128, 0, 0);
pub const CL_BLACK: Color32 = Color32::from_rgb(0, 0, 0);

pub fn at(origin: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(origin + Vec2::new(x, y), Vec2::new(w, h))
}

fn frame(ui: &Ui, rect: Rect, resp: &Response, enabled: bool) -> Color32 {
    let p = ui.painter();
    // themed buttons leave a 1 px margin around their border (measured on the pictures)
    let r = rect.shrink(1.5);
    let (fill, border) = if !enabled {
        (Color32::from_rgb(250, 250, 250), Color32::from_rgb(220, 220, 220))
    } else if resp.is_pointer_button_down_on() {
        (Color32::from_rgb(204, 228, 247), Color32::from_rgb(0, 84, 153))
    } else if resp.hovered() {
        (Color32::from_rgb(229, 241, 251), Color32::from_rgb(0, 120, 215))
    } else {
        (Color32::from_rgb(253, 253, 253), Color32::from_rgb(208, 208, 208))
    };
    p.rect(r, 3.0, fill, Stroke::new(1.0, border));
    fill
}

/// A push button (TButton / TBitBtn).
pub fn button(ui: &mut Ui, rect: Rect, text: &str, color: Color32, enabled: bool, font_h: f32) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_rect(rect, sense);
    let fill = frame(ui, rect, &resp, enabled);
    let col = if enabled { color } else { DISABLED };
    let p = ui.painter().with_clip_rect(rect.shrink(2.0));
    // sharp ClearType text drawn by Windows on the button's own colour
    crate::gdi_text::paint_on(&p, rect.center(), egui::Align2::CENTER_CENTER, &TFont::ui(font_h as i32), text, col, Some(fill));
    resp
}

#[derive(Clone, Copy)]
pub enum Glyph {
    RedUp,
    RedDown,
    RedLeft,
    RedRight,
    GreenUp,
    GreenDown,
    GreenLeft,
    GreenRight,
    DoubleArrow,
}

/// A speed button with one of the program's arrow pictures (redrawn, not copied).
pub fn glyph_button(ui: &mut Ui, rect: Rect, g: Glyph, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_rect(rect, sense);
    frame(ui, rect, &resp, enabled);
    let p = ui.painter().with_clip_rect(rect);
    let c = rect.center();
    let red = if enabled { CL_RED } else { DISABLED };
    let green = if enabled { CL_GREEN } else { DISABLED };
    let purple = if enabled { CL_PURPLE } else { DISABLED };
    // block arrow pointing up, rotated
    let block = |dir: Vec2, col: Color32| {
        let n = Vec2::new(-dir.y, dir.x);
        let tip = c + dir * 9.5;
        let base = c + dir * 0.5;
        let tail = c - dir * 9.5;
        p.add(Shape::convex_polygon(vec![tip, base + n * 9.0, base - n * 9.0], col, Stroke::NONE));
        p.add(Shape::convex_polygon(
            vec![base + n * 3.5, base - n * 3.5, tail - n * 3.5, tail + n * 3.5],
            col,
            Stroke::NONE,
        ));
    };
    let thin = |dir: Vec2, col: Color32| {
        let n = Vec2::new(-dir.y, dir.x);
        let tip = c + dir * 10.0;
        let base = c + dir * 1.0;
        let tail = c - dir * 11.0;
        p.line_segment([base, tail], Stroke::new(1.5, col));
        p.add(Shape::convex_polygon(vec![tip, base + n * 4.5, base - n * 4.5], col, Stroke::NONE));
    };
    match g {
        Glyph::RedUp => block(Vec2::new(0.0, -1.0), red),
        Glyph::RedDown => block(Vec2::new(0.0, 1.0), red),
        Glyph::RedLeft => block(Vec2::new(-1.0, 0.0), red),
        Glyph::RedRight => block(Vec2::new(1.0, 0.0), red),
        Glyph::GreenUp => thin(Vec2::new(0.0, -1.0), green),
        Glyph::GreenDown => thin(Vec2::new(0.0, 1.0), green),
        Glyph::GreenLeft => thin(Vec2::new(-1.0, 0.0), green),
        Glyph::GreenRight => thin(Vec2::new(1.0, 0.0), green),
        Glyph::DoubleArrow => {
            let s = Stroke::new(1.3, purple);
            let x0 = c.x - 12.0;
            p.line_segment([Pos2::new(x0, c.y - 3.0), Pos2::new(c.x + 7.0, c.y - 3.0)], s);
            p.line_segment([Pos2::new(x0, c.y + 3.0), Pos2::new(c.x + 7.0, c.y + 3.0)], s);
            p.add(Shape::line(
                vec![Pos2::new(c.x + 3.0, c.y - 9.0), Pos2::new(c.x + 12.0, c.y), Pos2::new(c.x + 3.0, c.y + 9.0)],
                s,
            ));
        }
    }
    resp
}

pub fn label(ui: &Ui, pos: Pos2, text: &str, color: Color32, bold: bool) {
    let f = if bold { TFont::ui_bold(11) } else { TFont::ui(11) };
    crate::gdi_text::paint_on(ui.painter(), pos, egui::Align2::LEFT_TOP, &f, text, color, Some(BTN_FACE));
}

/// TPanel with its raised bevel.
pub fn panel(ui: &Ui, rect: Rect) {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, BTN_FACE);
    let r = rect.shrink(0.5);
    let light = Stroke::new(1.0, Color32::WHITE);
    let dark = Stroke::new(1.0, Color32::from_rgb(160, 160, 160));
    p.line_segment([r.left_top(), r.right_top()], light);
    p.line_segment([r.left_top(), r.left_bottom()], light);
    p.line_segment([r.left_bottom(), r.right_bottom()], dark);
    p.line_segment([r.right_top(), r.right_bottom()], dark);
}

/// Single-line edit; returns the char index of the cursor while it has focus.
pub fn edit(ui: &mut Ui, rect: Rect, text: &mut String, id: egui::Id) -> Option<usize> {
    let mut cursor = None;
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
        let out = egui::TextEdit::singleline(text)
            .id(id)
            .desired_width(rect.width() - 8.0)
            .font(ui_font(11.0))
            .text_color(Color32::BLACK)
            .show(ui);
        if let Some(cr) = out.cursor_range {
            cursor = Some(cr.primary.ccursor.index);
        }
    });
    cursor
}

/// Insert a character in an edit at a remembered cursor position and give it focus back.
pub fn insert_at(ctx: &egui::Context, id: egui::Id, text: &mut String, pos: usize, ch: char) {
    let pos = pos.min(text.chars().count());
    let byte = text.char_indices().nth(pos).map(|(b, _)| b).unwrap_or(text.len());
    text.insert(byte, ch);
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let cc = egui::text::CCursor::new(pos + 1);
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(cc)));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

pub fn radio(ui: &mut Ui, rect: Rect, checked: bool, text: &str) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    let p = ui.painter();
    let c = Pos2::new(rect.left() + 7.0, rect.center().y);
    if checked {
        p.circle_filled(c, 6.5, Color32::from_rgb(0, 95, 184));
        p.circle_filled(c, 3.0, Color32::WHITE);
    } else {
        let ring = if resp.hovered() { Color32::from_rgb(60, 60, 60) } else { Color32::from_rgb(110, 110, 110) };
        p.circle(c, 6.0, Color32::WHITE, Stroke::new(1.0, ring));
    }
    crate::gdi_text::paint_on(p, Pos2::new(rect.left() + 17.0, rect.center().y), egui::Align2::LEFT_CENTER, &TFont::ui(11), text, Color32::BLACK, Some(BTN_FACE));
    resp.clicked()
}

pub fn checkbox(ui: &mut Ui, rect: Rect, value: &mut bool, text: &str) {
    let resp = ui.allocate_rect(rect, Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let b = Rect::from_center_size(Pos2::new(rect.left() + 7.0, rect.center().y), Vec2::splat(13.0));
    if *value {
        p.rect_filled(b, 2.0, Color32::from_rgb(0, 95, 184));
        let s = Stroke::new(1.6, Color32::WHITE);
        p.add(Shape::line(
            vec![
                Pos2::new(b.left() + 3.0, b.center().y),
                Pos2::new(b.left() + 5.5, b.bottom() - 3.5),
                Pos2::new(b.right() - 3.0, b.top() + 3.5),
            ],
            s,
        ));
    } else {
        p.rect(b.shrink(0.5), 2.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(110, 110, 110)));
    }
    crate::gdi_text::paint_on(p, Pos2::new(rect.left() + 17.0, rect.center().y), egui::Align2::LEFT_CENTER, &TFont::ui(11), text, Color32::BLACK, Some(BTN_FACE));
}
