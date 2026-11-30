//! "Sauver l'image en .SVG" (SauverlimageenSVG1Click, 0x4922c4): the same drawing written as
//! SVG elements in the original's format (strings at 0x484634.., 0x49263c..).

use crate::render::{Canvas, Rgb};

pub struct SvgCanvas<'a> {
    pub out: String,
    measure: &'a mut dyn FnMut(&str) -> (i32, i32),
    font_px: i32,
    ascent: i32,
    bold: bool,
    brush: Option<Rgb>,
}

impl<'a> SvgCanvas<'a> {
    pub fn new(measure: &'a mut dyn FnMut(&str) -> (i32, i32), font_px: i32, bold: bool) -> Self {
        // Arial ascent is about 0.905 em
        let ascent = (font_px as f32 * 0.905).round() as i32;
        SvgCanvas { out: String::new(), measure, font_px, ascent, bold, brush: None }
    }

    pub fn document(&self, w: i32, h: i32, date: &str) -> String {
        let mut s = String::new();
        s.push_str("<?xml version =\"1.0\" encoding=\"ISO-8859-1\" standalone=\"no\" ?>\r\n");
        s.push_str("<!-- SVG  genere par Grafcet\r\n");
        s.push_str(&format!(" Date       : {}\r\n", date));
        s.push_str("-->\r\n");
        s.push_str(&format!(
            "<svg width=\"{w}\" height=\"{h}\" viewbox=\"0 0 {w} {h}\" xmlns=\"http://www.w3.org/2000/svg\">\r\n"
        ));
        s.push_str(&self.out);
        s.push_str("</svg>\r\n");
        s
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

fn pts(p: &[(i32, i32)]) -> String {
    p.iter().map(|(x, y)| format!("{x},{y}")).collect::<Vec<_>>().join(" ")
}

impl Canvas for SvgCanvas<'_> {
    fn set_brush(&mut self, rgb: Option<Rgb>) {
        self.brush = rgb;
    }
    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        self.out.push_str(&format!(
            "   <line x1= \"{x1}\" y1= \"{y1}\" x2 = \"{x2}\" y2= \"{y2}\"  stroke=\"black\"    />\r\n"
        ));
    }
    fn rect(&mut self, l: i32, t: i32, r: i32, b: i32) {
        self.out.push_str(&format!(
            "   <rect x= \"{l}\" y= \"{t}\" width= \"{}\" height = \"{}\" rx=\"0\" ry=\"0\" fill=\"none\" stroke=\"black\" stroke-width=\"1\"   />\r\n",
            r - l - 1,
            b - t - 1
        ));
    }
    fn round_rect(&mut self, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) {
        self.out.push_str(&format!(
            "   <rect x= \"{l}\" y= \"{t}\" width= \"{}\" height = \"{}\" rx=\"{}\" ry=\"{}\" fill=\"none\" stroke=\"black\" stroke-width=\"1\"   />\r\n",
            r - l - 1,
            b - t - 1,
            w / 2,
            h / 2
        ));
    }
    fn ellipse(&mut self, l: i32, t: i32, r: i32, b: i32) {
        self.out.push_str(&format!(
            "   <ellipse cx= \"{}\" cy= \"{}\" rx = \"{}\" ry= \"{}\"  fill=\"none\" stroke=\"black\"  stroke-width=\"1\"  />\r\n",
            (l + r) / 2,
            (t + b) / 2,
            (r - l) / 2,
            (b - t) / 2
        ));
    }
    fn polygon(&mut self, p: &[(i32, i32)]) {
        self.out.push_str(&format!(
            "   <polygon points=\"{}\" fill=\"black\" stroke=\"black\" stroke-width=\"1\"  />\r\n",
            pts(p)
        ));
    }
    fn polyline(&mut self, p: &[(i32, i32)]) {
        self.out.push_str(&format!(
            "   <polyline points=\"{}\" fill=\"none\" stroke=\"black\" stroke-width=\"1\"/>\r\n",
            pts(p)
        ));
    }
    fn fill(&mut self, l: i32, t: i32, r: i32, b: i32, rgb: Rgb) {
        // only the black token is visible on the white page
        if rgb == [0, 0, 0] {
            self.out.push_str(&format!(
                "   <rect x= \"{l}\" y= \"{t}\" width= \"{}\" height = \"{}\" fill=\"black\" />\r\n",
                r - l,
                b - t
            ));
        }
    }
    fn text(&mut self, x: i32, y: i32, s: &str) {
        if s.trim().is_empty() {
            return;
        }
        let weight = if self.bold { ";font-weight:bold" } else { "" };
        self.out.push_str(&format!(
            "   <text x= \"{x}\" y= \"{}\" style=\"font-size:{}px;font-family:Arial{weight}\">{}</text>\r\n",
            y + self.ascent,
            self.font_px,
            esc(s)
        ));
    }
    fn text_size(&mut self, s: &str) -> (i32, i32) {
        (self.measure)(s)
    }
}
