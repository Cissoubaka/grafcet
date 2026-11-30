//! Cell drawing (Drawgrid1DrawCell 0x489c78 and the routines it calls) and the automatic
//! column/row sizing (0x485070). Everything draws through `Canvas`, so the screen, the SVG
//! file and the bitmap / EMF exports share the same rules. See MECHANICS.md.

use crate::model::Tableau;

/// Grid size of the original DrawGrid: 40 columns, 50 rows (column 0 and row 0 have zero
/// size). The rebuild's grid starts there and grows with the sheet.
pub const NCOLS: usize = 40;
pub const NROWS: usize = 50;
pub const DEFAULT_COL_WIDTH: i32 = 16;
pub const DEFAULT_ROW_HEIGHT: i32 = 12;

pub type Rgb = [u8; 3];
pub const WHITE: Rgb = [255, 255, 255];
pub const GREEN: Rgb = [0, 255, 0];
pub const RED: Rgb = [255, 0, 0];

/// GDI-like drawing surface (integer pixels, black 1-pixel pen).
pub trait Canvas {
    /// Brush used to fill Rectangle / RoundRect / Ellipse.
    fn set_brush(&mut self, rgb: Option<Rgb>);
    /// MoveTo(x1, y1); LineTo(x2, y2).
    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32);
    fn rect(&mut self, l: i32, t: i32, r: i32, b: i32);
    fn round_rect(&mut self, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32);
    fn ellipse(&mut self, l: i32, t: i32, r: i32, b: i32);
    /// Filled black polygon.
    fn polygon(&mut self, pts: &[(i32, i32)]);
    fn polyline(&mut self, pts: &[(i32, i32)]);
    fn fill(&mut self, l: i32, t: i32, r: i32, b: i32, rgb: Rgb);
    /// TextOut(x, y): (x, y) is the top-left of the text.
    fn text(&mut self, x: i32, y: i32, s: &str);
    fn text_size(&mut self, s: &str) -> (i32, i32);
}

#[derive(Clone, Copy, Debug)]
pub struct Prefs {
    /// Préférences > Pointes de Flèche triangulaires (0xaafab8).
    pub triangle_arrows: bool,
    /// Préférences > Aligner les actions sur la grille (0xaafab1).
    pub align_actions: bool,
    /// Préférences > Indenter les receptivités (checked at start).
    pub indent_recep: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { triangle_arrows: false, align_actions: false, indent_recep: true }
    }
}

/// Column widths / row heights and the cell rectangles (`tableaurect`). The original grid has
/// NCOLS x NROWS cells; the rebuild's grows with the sheet (`Tableau::cols()` x `rows()`).
#[derive(Clone, Debug)]
pub struct Layout {
    pub colw: Vec<i32>,
    pub rowh: Vec<i32>,
    pub colx: Vec<i32>,
    pub rowy: Vec<i32>,
}

impl Layout {
    pub fn ncols(&self) -> usize {
        self.colw.len()
    }
    pub fn nrows(&self) -> usize {
        self.rowh.len()
    }
    /// Rect (L, T, R, B) of a cell; R and B are exclusive, as in TDrawGrid.CellRect.
    pub fn rect(&self, r: i32, c: i32) -> (i32, i32, i32, i32) {
        let c = c.clamp(0, self.ncols() as i32 - 1) as usize;
        let r = r.clamp(0, self.nrows() as i32 - 1) as usize;
        (self.colx[c], self.rowy[r], self.colx[c] + self.colw[c], self.rowy[r] + self.rowh[r])
    }
    pub fn total_w(&self) -> i32 {
        let n = self.ncols() - 1;
        self.colx[n] + self.colw[n] + 1
    }
    pub fn total_h(&self) -> i32 {
        let n = self.nrows() - 1;
        self.rowy[n] + self.rowh[n] + 1
    }
    /// Cell under a point (grid coordinates).
    pub fn hit(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let find = |pos: &[i32], size: &[i32], v: i32| -> Option<i32> {
            // first cell whose end (its grid line included) is at or after v
            let i = pos.partition_point(|&p| p <= v);
            let i = i.checked_sub(1)?;
            if i >= 1 && v <= pos[i] + size[i] {
                Some(i as i32)
            } else {
                None
            }
        };
        Some((find(&self.rowy, &self.rowh, y)?, find(&self.colx, &self.colw, x)?))
    }
}

fn text_w(cv: &mut dyn Canvas, s: &str) -> i32 {
    if s.is_empty() {
        0
    } else {
        cv.text_size(s).0
    }
}
fn text_h(cv: &mut dyn Canvas, s: &str) -> i32 {
    if s.is_empty() {
        0
    } else {
        cv.text_size(s).1
    }
}

/// Automatic sizing (0x485070): each column is as wide as its widest content, each row as
/// tall as its tallest, never below the defaults (16 x 12).
pub fn compute_layout(t: &Tableau, cv: &mut dyn Canvas) -> Layout {
    let pg_h = cv.text_size("Pg").1;
    let (ncols, nrows) = (t.cols().max(NCOLS as i32) as usize, t.rows().max(NROWS as i32) as usize);
    let mut colw = vec![DEFAULT_COL_WIDTH; ncols];
    let mut rowh = vec![DEFAULT_ROW_HEIGHT; nrows];
    for c in 1..ncols as i32 {
        let mut w = DEFAULT_COL_WIDTH;
        for r in 1..nrows as i32 {
            let q = t.q(r, c);
            let s = t.t(r, c);
            let v = match q {
                22 | 24 | 25 | 50 | 52 | 54 | 56 | 62 => text_w(cv, s) + 14,
                26 => text_w(cv, &without_negation_marks(s)) + 3,
                53 => text_w(cv, s) + 3,
                55 => pg_h + 8,
                59 => {
                    let first: String = s.chars().take(1).collect();
                    text_w(cv, &first) + 8
                }
                _ => 0,
            };
            w = w.max(v);
        }
        colw[c as usize] = w;
    }
    for r in 1..nrows as i32 {
        let mut h = DEFAULT_ROW_HEIGHT;
        for c in 1..ncols as i32 {
            let q = t.q(r, c);
            let s = t.t(r, c);
            let v = match q {
                22 | 24 | 25 | 26 | 50 | 52 | 53 | 54 | 56 | 62 => text_h(cv, s) + 8,
                55 | 59 => pg_h + 8,
                _ => 0,
            };
            h = h.max(v);
        }
        rowh[r as usize] = h;
    }
    colw[0] = 0;
    rowh[0] = 0;
    let mut colx = vec![0; ncols];
    let mut x = 0;
    for c in 0..ncols {
        colx[c] = x;
        x += colw[c] + 1;
    }
    let mut rowy = vec![0; nrows];
    let mut y = 0;
    for r in 0..nrows {
        rowy[r] = y;
        y += rowh[r] + 1;
    }
    Layout { colw, rowh, colx, rowy }
}

/// Arrow head (0x484694). `a` in radians; constants 10, 5, 2 (0x484b9c).
pub fn arrow(cv: &mut dyn Canvas, x: i32, y: i32, a: f64, triangle: bool, scale: f64) {
    let r = |v: f64| v.round() as i32;
    let (s, c) = (a.sin() * scale, a.cos() * scale);
    let (xf, yf) = (x as f64, y as f64);
    let p1 = (r(xf + 10.0 * c), r(yf - 10.0 * s));
    let p2 = (r(xf - 5.0 * s), r(yf - 5.0 * c));
    let p3 = (r(xf + 2.0 * c), r(yf - 2.0 * s));
    let p4 = (r(xf + 5.0 * s), r(yf + 5.0 * c));
    if triangle {
        cv.polygon(&[p1, p2, p4]);
    } else {
        cv.polygon(&[p1, p2, p3, p4]);
    }
}

const PI: f64 = std::f64::consts::PI;

const UP_12H: &[u8] = &[1, 3, 5, 7, 9, 11, 13, 15, 23, 28, 29, 57, 60];
const RIGHT_3H: &[u8] = &[2, 3, 6, 7, 10, 11, 14, 15, 30, 58];
const DOWN_6H: &[u8] = &[4, 5, 6, 7, 12, 13, 14, 15, 23, 27, 29, 57, 60];
const LEFT_9H: &[u8] = &[8, 9, 10, 11, 12, 13, 14, 15, 30, 58];
const DBL_LEFT: &[u8] = &[16, 17, 18, 19, 21, 61];
const DBL_RIGHT: &[u8] = &[16, 17, 18, 20, 21, 61];

/// Draw one cell (Drawgrid1DrawCell, 0x489c78). `edition` = grid mode (selection colour,
/// short "hors case" text); false for Résultat and exported pictures.
#[allow(clippy::too_many_arguments)]
pub fn draw_cell(
    cv: &mut dyn Canvas,
    t: &Tableau,
    lay: &Layout,
    prefs: &Prefs,
    r: i32,
    c: i32,
    bg: Rgb,
    edition: bool,
) {
    let (l, tp, rt, b) = lay.rect(r, c);
    if rt <= l || b <= tp {
        return;
    }
    cv.fill(l, tp, rt, b, bg);
    cv.set_brush(Some(bg));
    let q = t.q(r, c);
    let xm = l + (rt - l) / 2;
    let ym = tp + (b - tp) / 2;

    // segments (0x4892c4)
    if UP_12H.contains(&q) {
        cv.line(xm, ym, xm, tp - 1);
    }
    if RIGHT_3H.contains(&q) {
        cv.line(xm, ym, rt + 1, ym);
    }
    if DOWN_6H.contains(&q) {
        cv.line(xm, ym, xm, b + 1);
    }
    if LEFT_9H.contains(&q) {
        cv.line(xm, ym, l - 1, ym);
    }
    if DBL_LEFT.contains(&q) {
        cv.line(xm, ym - 2, l - 1, ym - 2);
        cv.line(xm, ym + 2, l - 1, ym + 2);
    }
    if DBL_RIGHT.contains(&q) {
        cv.line(xm, ym - 2, rt + 1, ym - 2);
        cv.line(xm, ym + 2, rt + 1, ym + 2);
    }
    if q == 17 || q == 21 {
        cv.line(xm, ym - 2, xm, tp - 1);
    }
    if q == 18 || q == 21 {
        cv.line(xm, ym + 2, xm, b + 1);
    }
    if matches!(q, 23 | 27 | 28) {
        cv.line(xm - 9, ym, xm + 9, ym);
    }
    let tri = prefs.triangle_arrows;
    match q {
        29 => arrow(cv, xm, tp + 9, PI / 2.0, tri, 1.0),
        30 => arrow(cv, l + 10, ym, PI, tri, 1.0),
        57 => arrow(cv, xm, b - 10, 3.0 * PI / 2.0, tri, 1.0),
        58 => arrow(cv, rt - 10, ym, 0.0, tri, 1.0),
        61 => cv.polyline(&[(rt - 6, ym - 8), (rt + 2, ym), (rt - 6, ym + 8)]),
        63 => {
            cv.line(l - 1, ym, rt, ym);
            cv.line(xm, ym, xm, tp - 1);
            let mut x = l + 4;
            while x < rt + 3 {
                cv.line(x, ym, x - 6, ym + 6);
                x += 6;
            }
        }
        _ => {}
    }

    let text = t.t(r, c);
    match q {
        22 | 24 | 25 | 52 | 54 | 62 if edition => draw_box(cv, q, text, t.d(r, c), (l, tp, rt, b)),
        22 | 24 | 25 | 52 | 54 | 62 => draw_box_result(cv, q, text, t.d(r, c), (l, tp, rt, b)),
        // in the grid, actions are plain boxes (0x48881c); the Résultat picture draws them
        // with their kinds and separators (0x487c78)
        50 | 56 if edition => draw_box(cv, q, text, false, (l, tp, rt, b)),
        50 | 56 => draw_action(cv, t, lay, prefs, q, text, r, c, (l, tp, rt, b)),
        // in the grid, texts are written as typed at (L, T+3) (0x4857c4)
        26 if edition => {
            draw_negated(cv, l, tp + 3, text);
        }
        53 if edition => cv.text(l, tp + 3, text),
        26 => draw_text(cv, t, lay, prefs, text, r, c, (l, tp, rt, b)),
        53 => draw_condition(cv, text, (l, tp, rt, b)),
        55 => draw_sommateur(cv, text, (l, tp, rt, b)),
        59 => {
            if edition {
                // 0x4857c4: only the first 3 characters inside the grid
                let s: String = text.chars().take(3).collect();
                cv.text(l, tp + 3, &s);
            } else {
                cv.text(l + 2, tp + 4, text);
            }
        }
        60 => {
            // 0x487550: the horizontal line hops over the vertical one
            cv.polyline(&[(rt, ym), (xm + 5, ym), (xm, ym - 5), (xm - 5, ym), (l - 1, ym)]);
        }
        _ => {}
    }
}

/// Step / text boxes (0x48881c).
fn draw_box(cv: &mut dyn Canvas, q: u8, text: &str, token: bool, (l, t, r, b): (i32, i32, i32, i32)) {
    let h = b - t;
    if q == 62 {
        cv.round_rect(l - 1, t - 1, r, b + 1, h - 1, h - 1);
    } else {
        cv.rect(l - 1, t - 1, r, b);
    }
    match q {
        24 | 54 | 56 => {
            cv.rect(l + 2, t + 2, r - 3, b - 3);
        }
        25 => {
            cv.rect(l - 1, t - 1, r, t + 3);
            cv.rect(l - 1, b - 4, r, b);
        }
        _ => {}
    }
    if q == 52 {
        // encapsulating step: corner marks (9 px)
        cv.line(l - 1 + 9, t - 1, l - 1, t - 1 + 9);
        cv.line(r - 1 - 9, t - 1, r - 1, t - 1 + 9);
        cv.line(l - 1, b - 1 - 9, l - 1 + 9, b - 1);
        cv.line(r - 1, b - 1 - 9, r - 1 - 9, b - 1);
    }
    if q == 54 {
        cv.line(l + 2 + 7, t + 2, l + 2, t + 2 + 7);
        cv.line(r - 4 - 7, t + 2, r - 4, t + 2 + 7);
        cv.line(l + 2, b - 4 - 7, l + 2 + 7, b - 4);
        cv.line(r - 4, b - 4 - 7, r - 4 - 7, b - 4);
    }
    if !text.is_empty() {
        let tw = cv.text_size(text).0;
        let x = l + 1 + ((r - l) - tw) / 2;
        cv.text(x, t + 4, text);
    }
    if token && matches!(q, 22 | 24 | 25 | 52 | 54) {
        // active step: 3x3 dot (0x484c10)
        let cx = (l + r) / 2;
        let cy = b - 6;
        cv.fill(cx - 1, cy - 1, cx + 2, cy + 2, [0, 0, 0]);
    }
}

/// Step / text boxes in the Résultat picture (0x486288): the outer box reaches B+1, the macro
/// step gets two lines (T+2 and B-3), the text is centred without the grid's 1 px shift.
fn draw_box_result(cv: &mut dyn Canvas, q: u8, text: &str, token: bool, (l, t, r, b): (i32, i32, i32, i32)) {
    let h = b - t;
    if q == 62 {
        cv.round_rect(l - 1, t - 1, r, b + 1, h - 1, h - 1);
    } else {
        cv.rect(l - 1, t - 1, r, b + 1);
    }
    match q {
        24 | 54 => cv.rect(l + 2, t + 2, r - 3, b - 2),
        25 => {
            cv.line(l - 1, t + 2, r, t + 2);
            cv.line(l - 1, b - 3, r, b - 3);
        }
        52 => {
            cv.line(l - 1, t + 8, l + 8, t - 1);
            cv.line(r - 9, t - 1, r, t + 8);
            cv.line(l - 1, b - 9, l + 8, b);
            cv.line(r - 9, b, r, b - 9);
        }
        _ => {}
    }
    if q == 54 {
        cv.line(l + 2, t + 9, l + 9, t + 2);
        cv.line(r - 11, t + 2, r - 4, t + 9);
        cv.line(l + 2, b - 10, l + 9, b - 3);
        cv.line(r - 11, b - 3, r - 4, b - 10);
    }
    if !text.is_empty() {
        let tw = cv.text_size(text).0;
        cv.text(l + ((r - l) - tw) / 2, t + 4, text);
    }
    if token && matches!(q, 22 | 24 | 25 | 52 | 54) {
        let cx = (l + r) / 2;
        let cy = b - 6;
        cv.fill(cx - 1, cy - 1, cx + 2, cy + 2, [0, 0, 0]);
    }
}

/// Action boxes (0x487c78): several actions separated by '|', first character
/// '¯' (on activation), '_' (on deactivation), '@' (on event), '\' (on crossing).
#[allow(clippy::too_many_arguments)]
fn draw_action(
    cv: &mut dyn Canvas,
    t: &Tableau,
    lay: &Layout,
    prefs: &Prefs,
    q: u8,
    text: &str,
    row: i32,
    col: i32,
    (l, tp, r, b): (i32, i32, i32, i32),
) {
    // the original cut the text at 30 characters here (0x487c78); at the person's request the
    // whole text (up to the cell's 150) is drawn, as in the grid
    let text: String = text.to_string();
    let bar_half = cv.text_size("|").0 / 2;
    let plain: String = text.chars().filter(|&ch| !matches!(ch, '¯' | '_' | '@' | '\\')).collect();
    let tw = text_w(cv, &plain);
    let w = ((tw + 6) / 10) * 10 + 10;
    let right_is_action = matches!(t.q(row, col + 1), 50 | 56);
    let full = right_is_action || prefs.align_actions;
    let (bl, br) = if full { (l - 1, r + 1) } else { (l - 1, l - 1 + w) };
    cv.rect(bl, tp - 1, br, b + 1);
    if q == 56 {
        cv.rect(bl + 3, tp + 2, br - 3, b - 2);
    }
    // segments
    let segs: Vec<&str> = text.split('|').collect();
    let mut widths = vec![];
    for s in &segs {
        let p: String = s.chars().filter(|&ch| !matches!(ch, '¯' | '_' | '@' | '\\')).collect();
        widths.push(text_w(cv, &p));
    }
    let total: i32 = widths.iter().sum::<i32>() + 2 * bar_half * (segs.len() as i32 - 1).max(0);
    let mut x = bl + ((br - bl) - total) / 2;
    let tri = prefs.triangle_arrows;
    for (i, s) in segs.iter().enumerate() {
        let mut chars: Vec<char> = s.chars().collect();
        // first non-blank character is the kind of action
        if let Some(pos) = chars.iter().position(|&ch| ch != ' ') {
            let ax = x + 2;
            match chars[pos] {
                '¯' => {
                    cv.line(ax, tp, ax, tp - 15);
                    arrow(cv, ax, tp - 10, PI / 2.0, tri, 0.7);
                    chars.remove(pos);
                }
                '_' => {
                    cv.line(ax, b, ax, b + 15);
                    arrow(cv, ax, b + 10, 3.0 * PI / 2.0, tri, 0.7);
                    chars.remove(pos);
                }
                '@' => {
                    cv.line(ax, tp - 1, ax, tp - 15);
                    arrow(cv, ax, tp - 15, PI, tri, 0.7);
                    chars.remove(pos);
                }
                '\\' => {
                    if row > 1 && col > 2 {
                        let (l2, t2, r2, b2) = lay.rect(row - 1, col - 2);
                        cv.line(bl + 1, tp - 1, (l2 + r2) / 2, (t2 + b2) / 2);
                    }
                    chars.remove(pos);
                }
                _ => {}
            }
        }
        let seg: String = chars.into_iter().collect();
        cv.text(x, tp + 4, &seg);
        x += widths[i];
        if i + 1 < segs.len() {
            x += bar_half;
            cv.line(x, tp - 1, x, b + 1);
            x += bar_half;
        }
    }
}

/// Free text / receptivity (0x48591c): '_' and '¯' are drawn as falling / rising edge arrows,
/// a lone "1" is the always-true receptivity.
#[allow(clippy::too_many_arguments)]
fn draw_text(
    cv: &mut dyn Canvas,
    t: &Tableau,
    lay: &Layout,
    prefs: &Prefs,
    text: &str,
    row: i32,
    col: i32,
    (l, tp, _r, b): (i32, i32, i32, i32),
) {
    let mut x = l + 2;
    if !prefs.indent_recep && col > 2 && t.q(row, col - 2) == 23 {
        // receptivity pulled next to its transition
        x = lay.rect(row, col - 2).2 + 5;
    }
    let y = tp + 4;
    if text == "1" {
        cv.text(x, y, "1");
        let w = cv.text_size("1").0;
        cv.line(x + 2, b - 3, x + w + 2, b - 3);
        return;
    }
    let slot = cv.text_size("_").0;
    let tri = prefs.triangle_arrows;
    let mut run = String::new();
    for ch in text.chars() {
        if ch == '_' || ch == '¯' {
            if !run.is_empty() {
                x = draw_negated(cv, x, y, &run);
                run.clear();
            }
            let cx = x + slot / 2;
            let (y1, y2) = (tp + 6, b - 4);
            cv.line(cx, y1, cx, y2);
            if ch == '_' {
                arrow(cv, cx, y2 - 6, 3.0 * PI / 2.0, tri, 0.6);
            } else {
                arrow(cv, cx, y1 + 6, PI / 2.0, tri, 0.6);
            }
            x += slot;
        } else {
            run.push(ch);
        }
    }
    if !run.is_empty() {
        draw_negated(cv, x, y, &run);
    }
}

/// Added at the person's request (not in the original): in a receptivity, "!" before an
/// input name means its negation, drawn as the name with a bar above it ("!a0" → a0 barred).
/// The name is the run of letters and digits after the "!"; a "!" not followed by one is
/// written as is. Returns the x after the text.
pub fn draw_negated(cv: &mut dyn Canvas, mut x: i32, y: i32, s: &str) -> i32 {
    let chars: Vec<char> = s.chars().collect();
    let mut plain = String::new();
    let mut i = 0;
    while i < chars.len() {
        let starts_name = chars[i] == '!' && chars.get(i + 1).is_some_and(|c| c.is_alphanumeric());
        if !starts_name {
            plain.push(chars[i]);
            i += 1;
            continue;
        }
        if !plain.is_empty() {
            cv.text(x, y, &plain);
            x += cv.text_size(&plain).0;
            plain.clear();
        }
        let mut name = String::new();
        i += 1;
        while i < chars.len() && chars[i].is_alphanumeric() {
            name.push(chars[i]);
            i += 1;
        }
        let (w, h) = cv.text_size(&name);
        cv.text(x, y, &name);
        // just above the capitals (Arial: cap top at about 0.17 of the text height)
        let yb = (y + (h as f32 * 0.17).round() as i32 - 2).max(y);
        cv.line(x, yb, x + w, yb);
        x += w;
    }
    if !plain.is_empty() {
        cv.text(x, y, &plain);
        x += cv.text_size(&plain).0;
    }
    x
}

/// The text as it shows once the negation marks are drawn as bars (for column widths).
pub fn without_negation_marks(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == '!' && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric()) {
            continue;
        }
        out.push(c);
    }
    out
}

/// Condition of an action (0x487958): a '|' in the text marks where the line goes down to the
/// action box below.
fn draw_condition(cv: &mut dyn Canvas, text: &str, (l, tp, _r, b): (i32, i32, i32, i32)) {
    // not cut at 30 characters either, so the picture shows what the grid shows
    let text: String = text.to_string();
    let mut x = l + 2;
    let ym = tp + (b - tp) / 2;
    for (i, part) in text.split('|').enumerate() {
        if i > 0 {
            let w = cv.text_size("|").0.max(4);
            cv.line(x + w / 2, ym, x + w / 2, b + 1);
            x += w;
        }
        if !part.is_empty() {
            cv.text(x, tp + 4, part);
            x += cv.text_size(part).0;
        }
    }
}

/// Sommateur (0x4870bc): circle with a cross; text[1..4] = sign at 12h, 9h, 6h, 3h
/// ('+', '-' or '_' for none).
fn draw_sommateur(cv: &mut dyn Canvas, text: &str, (l, tp, r, b): (i32, i32, i32, i32)) {
    let xm = l + (r - l) / 2;
    let ym = tp + (b - tp) / 2;
    let h2 = (b - tp) / 2;
    let (x1, x2) = (xm - h2, xm + h2);
    cv.set_brush(None);
    cv.ellipse(x1, tp, x2, b);
    let d = h2 * 7 / 10;
    cv.line(xm - d, ym - d, xm + d, ym + d);
    cv.line(xm - d, ym + d, xm + d, ym - d);
    cv.line(x1, ym, l - 1, ym);
    cv.line(x2, ym, r, ym);
    let signs: Vec<char> = text.chars().collect();
    let s = 3;
    let pos = [
        (xm + h2 / 2 + 3, tp + 4),  // 12h
        (x1 + 4, ym - h2 / 2 - 3),  // 9h
        (xm + h2 / 2 + 3, b - 5),   // 6h
        (x2 - 4, ym - h2 / 2 - 3),  // 3h
    ];
    for (i, &(cx, cy)) in pos.iter().enumerate() {
        match signs.get(i) {
            Some('+') => {
                cv.line(cx - s, cy, cx + s + 1, cy);
                cv.line(cx, cy - s, cx, cy + s + 1);
            }
            Some('-') => cv.line(cx - s, cy, cx + s + 1, cy),
            _ => {}
        }
    }
}

/// Last used column / row (0x48fcb2), at least 2: the size of exported pictures.
pub fn used_extent(t: &Tableau) -> (i32, i32) {
    let (r, c) = t.used_extent();
    (c.max(2), r.max(2))
}

/// Draw the whole sheet as a picture (Résultat / exports): white page, no grid lines.
pub fn draw_picture(cv: &mut dyn Canvas, t: &Tableau, prefs: &Prefs, w: i32, h: i32) -> Layout {
    let lay = compute_layout(t, cv);
    cv.fill(0, 0, w, h, WHITE);
    for r in 1..lay.nrows() as i32 {
        for c in 1..lay.ncols() as i32 {
            if t.q(r, c) != crate::model::RIEN {
                draw_cell(cv, t, &lay, prefs, r, c, WHITE, false);
            }
        }
    }
    lay
}

/// Size of the exported picture: up to the last used cell plus a margin.
pub fn picture_size(t: &Tableau, lay: &Layout) -> (i32, i32) {
    let (c, r) = used_extent(t);
    let (_, _, rr, _) = lay.rect(1, (c + 1).min(lay.ncols() as i32 - 1));
    let (_, _, _, bb) = lay.rect((r + 1).min(lay.nrows() as i32 - 1), 1);
    (rr + 1, bb + 1)
}
