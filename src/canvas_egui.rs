//! Canvas on the egui painter (screen) and a measuring-only canvas for layout.

use crate::render::{Canvas, Rgb};
use crate::gdi_text::TFont;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

pub fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub struct EguiCanvas {
    ctx: egui::Context,
    painter: Option<Painter>,
    origin: Pos2,
    /// The grid font; text is drawn and measured by Windows (see gdi_text).
    font: TFont,
    brush: Option<Color32>,
}

impl EguiCanvas {
    pub fn new(ctx: &egui::Context, painter: Option<Painter>, origin: Pos2, font: TFont) -> Self {
        EguiCanvas { ctx: ctx.clone(), painter, origin, font, brush: None }
    }
    fn p(&self, x: i32, y: i32) -> Pos2 {
        Pos2::new(self.origin.x + x as f32 + 0.5, self.origin.y + y as f32 + 0.5)
    }
    fn stroke() -> Stroke {
        Stroke::new(1.0, Color32::BLACK)
    }
}

impl Canvas for EguiCanvas {
    fn set_brush(&mut self, rgb_: Option<Rgb>) {
        self.brush = rgb_.map(rgb);
    }
    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        if let Some(p) = &self.painter {
            p.line_segment([self.p(x1, y1), self.p(x2, y2)], Self::stroke());
        }
    }
    fn rect(&mut self, l: i32, t: i32, r: i32, b: i32) {
        if let Some(p) = &self.painter {
            let outer = Rect::from_min_max(
                Pos2::new(self.origin.x + l as f32, self.origin.y + t as f32),
                Pos2::new(self.origin.x + r as f32, self.origin.y + b as f32),
            );
            if let Some(f) = self.brush {
                p.rect_filled(outer, 0.0, f);
            }
            let inner = Rect::from_min_max(self.p(l, t), self.p(r - 1, b - 1));
            p.rect_stroke(inner, 0.0, Self::stroke());
        }
    }
    fn round_rect(&mut self, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) {
        if let Some(p) = &self.painter {
            let inner = Rect::from_min_max(self.p(l, t), self.p(r - 1, b - 1));
            let rad = (w.min(h) as f32 / 2.0).max(0.0);
            if let Some(f) = self.brush {
                p.rect_filled(inner, rad, f);
            }
            p.rect_stroke(inner, rad, Self::stroke());
        }
    }
    fn ellipse(&mut self, l: i32, t: i32, r: i32, b: i32) {
        if let Some(p) = &self.painter {
            let c = Pos2::new(
                self.origin.x + (l + r) as f32 / 2.0,
                self.origin.y + (t + b) as f32 / 2.0,
            );
            let (rx, ry) = ((r - l) as f32 / 2.0 - 0.5, (b - t) as f32 / 2.0 - 0.5);
            let pts: Vec<Pos2> = (0..48)
                .map(|i| {
                    let a = i as f32 / 48.0 * std::f32::consts::TAU;
                    Pos2::new(c.x + rx * a.cos(), c.y + ry * a.sin())
                })
                .collect();
            if let Some(f) = self.brush {
                p.add(Shape::convex_polygon(pts.clone(), f, Stroke::NONE));
            }
            p.add(Shape::closed_line(pts, Self::stroke()));
        }
    }
    fn polygon(&mut self, pts: &[(i32, i32)]) {
        if let Some(p) = &self.painter {
            let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
            // fan triangulation from the first point (the arrow tip), fine for the dart shape
            for i in 1..v.len().saturating_sub(1) {
                p.add(Shape::convex_polygon(
                    vec![v[0], v[i], v[i + 1]],
                    Color32::BLACK,
                    Stroke::new(1.0, Color32::BLACK),
                ));
            }
        }
    }
    fn polyline(&mut self, pts: &[(i32, i32)]) {
        if let Some(p) = &self.painter {
            let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
            p.add(Shape::line(v, Self::stroke()));
        }
    }
    fn fill(&mut self, l: i32, t: i32, r: i32, b: i32, c: Rgb) {
        if let Some(p) = &self.painter {
            let rect = Rect::from_min_max(
                Pos2::new(self.origin.x + l as f32, self.origin.y + t as f32),
                Pos2::new(self.origin.x + r as f32, self.origin.y + b as f32),
            );
            p.rect_filled(rect, 0.0, rgb(c));
        }
    }
    fn text(&mut self, x: i32, y: i32, s: &str) {
        if s.is_empty() {
            return;
        }
        if let Some(p) = &self.painter {
            let pos = Pos2::new(self.origin.x + x as f32, self.origin.y + y as f32);
            crate::gdi_text::paint(p, pos, egui::Align2::LEFT_TOP, &self.font, s, Color32::BLACK);
        }
    }
    fn text_size(&mut self, s: &str) -> (i32, i32) {
        // GetTextExtentPoint32, as the original measures
        let v = crate::gdi_text::measure(&self.ctx, &self.font, s);
        (v.x.round() as i32, v.y.round() as i32)
    }
}
