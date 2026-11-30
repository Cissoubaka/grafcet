//! Editing rules of the original program (button handlers, sketches, undo).
//! Each function names the address of the handler it follows; see MECHANICS.md.

use crate::model::{Tableau, RIEN};

/// A grid selection (TGridRect): left/top/right/bottom, inclusive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sel {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Sel {
    pub fn cell(r: i32, c: i32) -> Self {
        Sel { left: c, top: r, right: c, bottom: r }
    }
    pub fn single(&self) -> bool {
        self.left == self.right && self.top == self.bottom
    }
    pub fn contains(&self, r: i32, c: i32) -> bool {
        r >= self.top && r <= self.bottom && c >= self.left && c <= self.right
    }
    pub fn shifted(&self, dr: i32, dc: i32) -> Self {
        Sel { left: self.left + dc, top: self.top + dr, right: self.right + dc, bottom: self.bottom + dr }
    }
}

fn in_set(q: u8, set: &[u8]) -> bool {
    set.contains(&q)
}

// Neighbour sets of ArcCode (0x48c7ac), bit tables at 0x48cb60.. .
const SET_A_LEFT: &[u8] = &[2, 3, 6, 7, 10, 11, 14, 15, 22, 24, 25, 30, 52, 54, 55, 56, 58, 60, 62];
const SET_B_RIGHT: &[u8] = &[8, 9, 10, 11, 12, 13, 14, 15, 22, 24, 25, 30, 50, 52, 54, 55, 56, 58, 60, 62];
const SET_C_UP: &[u8] =
    &[4, 5, 6, 7, 12, 13, 14, 15, 18, 21, 22, 23, 24, 25, 27, 29, 52, 54, 55, 56, 57, 60, 62];
const SET_D_DOWN: &[u8] = &[
    1, 3, 5, 7, 9, 11, 13, 15, 17, 21, 22, 23, 24, 25, 28, 29, 52, 54, 55, 56, 57, 60, 62, 63,
];
const SET_E_BAR_UP: &[u8] = &[4, 5, 6, 7, 12, 13, 14, 15, 18, 21, 23, 27, 52, 54, 55, 56, 57];
const SET_F_BAR_DOWN: &[u8] =
    &[1, 3, 5, 7, 9, 11, 13, 15, 17, 21, 22, 23, 28, 52, 54, 55, 56, 57];

pub fn is_bar(q: u8) -> bool {
    matches!(q, 16 | 17 | 18 | 21)
}

/// ArcCode(row, col) at 0x48c7ac: the arc shape a cell should take from its neighbours.
pub fn arc_code(t: &Tableau, r: i32, c: i32) -> u8 {
    let q = t.q(r, c);
    if (1..=13).contains(&q) {
        let mut code = 0u8;
        if c > 0 && in_set(t.q(r, c - 1), SET_A_LEFT) {
            code += 8;
        }
        if c < t.cols() && in_set(t.q(r, c + 1), SET_B_RIGHT) {
            code += 2;
        }
        if r > 0 && in_set(t.q(r - 1, c), SET_C_UP) {
            code += 1;
        }
        if r < t.rows() && in_set(t.q(r + 1, c), SET_D_DOWN) {
            code += 4;
        }
        code
    } else if is_bar(q) {
        let up = r > 0 && in_set(t.q(r - 1, c), SET_E_BAR_UP);
        let down = r < t.rows() && in_set(t.q(r + 1, c), SET_F_BAR_DOWN);
        match (up, down) {
            (true, true) => 21,
            (true, false) => 17,
            (false, true) => 18,
            (false, false) => 16,
        }
    } else {
        q
    }
}

/// Arc button (BitBtn1Click, 0x48cb90).
pub fn arc(t: &mut Tableau, s: Sel) {
    if s.top == s.bottom {
        for c in s.left..=s.right {
            t.set_q(s.top, c, 10);
        }
        for c in s.left..=s.right {
            let v = arc_code(t, s.top, c);
            t.set_q(s.top, c, v);
        }
    } else if s.left == s.right {
        let c = s.left;
        for r in s.top..=s.bottom {
            let v = if is_bar(t.q(r, c)) { 21 } else { 5 };
            t.set_q(r, c, v);
        }
        for r in s.top..=s.bottom {
            let v = arc_code(t, r, c);
            t.set_q(r, c, v);
        }
        if is_bar(t.q(s.top - 1, c)) {
            let v = arc_code(t, s.top - 1, c);
            t.set_q(s.top - 1, c, v);
        }
    }
}

/// "//" button (BitBtn8Click, 0x48cf8c): a parallel bar on one row.
pub fn parallel_bar(t: &mut Tableau, s: Sel) {
    if s.top != s.bottom {
        return;
    }
    for c in s.left..=s.right {
        t.set_q(s.top, c, 16);
    }
    for c in s.left..=s.right {
        let v = arc_code(t, s.top, c);
        t.set_q(s.top, c, v);
    }
}

/// Cadre (BitBtn15Click, 0x4919f8). Returns false when the selection is too small.
pub fn cadre(t: &mut Tableau, s: Sel) -> bool {
    if (s.top - s.bottom).abs() < 2 || (s.left - s.right).abs() < 2 {
        return false;
    }
    for c in s.left + 1..=s.right - 1 {
        t.set_q(s.top, c, 10);
        t.set_q(s.bottom, c, 10);
    }
    for r in s.top + 1..=s.bottom - 1 {
        t.set_q(r, s.right, 5);
        t.set_q(r, s.left, 5);
    }
    t.set_q(s.top, s.right, 12);
    t.set_q(s.bottom, s.right, 9);
    t.set_q(s.bottom, s.left, 3);
    t.set_q(s.top, s.left, 6);
    true
}

/// Effacer (0x48c28c).
pub fn effacer(t: &mut Tableau, s: Sel) {
    for c in s.left..=s.right {
        for r in s.top..=s.bottom {
            t.set_q(r, c, RIEN);
            t.set_t(r, c, "");
            t.set_d(r, c, false);
        }
    }
}

/// Red arrows (SpeedButton1..4): move the selected block one cell. Returns the new selection.
pub fn move_block(t: &mut Tableau, s: Sel, dr: i32, dc: i32) -> Option<Sel> {
    // the original stopped at its last row / column; the rebuild's sheet grows instead
    let ok = match (dr, dc) {
        (0, -1) => s.left > 1,
        (0, 1) => true,
        (-1, 0) => s.top > 1,
        (1, 0) => true,
        _ => false,
    };
    if !ok {
        return None;
    }
    t.ensure(s.bottom + dr.max(0), s.right + dc.max(0));
    let rows: Vec<i32> = if dr > 0 { (s.top..=s.bottom).rev().collect() } else { (s.top..=s.bottom).collect() };
    let cols: Vec<i32> = if dc > 0 { (s.left..=s.right).rev().collect() } else { (s.left..=s.right).collect() };
    for &c in &cols {
        for &r in &rows {
            if let Some(cell) = t.cell(r, c).cloned() {
                if let Some(dst) = t.cell_mut(r + dr, c + dc) {
                    *dst = cell;
                }
            }
        }
    }
    // the row/column left behind becomes empty (Quoi only, as in the original)
    if dc < 0 {
        for r in s.top..=s.bottom {
            t.set_q(r, s.right, RIEN);
        }
    } else if dc > 0 {
        for r in s.top..=s.bottom {
            t.set_q(r, s.left, RIEN);
        }
    } else if dr < 0 {
        for c in s.left..=s.right {
            t.set_q(s.bottom, c, RIEN);
        }
    } else {
        for c in s.left..=s.right {
            t.set_q(s.top, c, RIEN);
        }
    }
    Some(s.shifted(dr, dc))
}

/// Paste (CopiercollerClick, 0x48f964): the block saved at `src` is copied with its top-left
/// at (row, col). The original dropped cells past row 49 / column 39; the rebuild's sheet grows.
pub fn paste(t: &mut Tableau, saved: &Tableau, src: Sel, row: i32, col: i32) {
    t.ensure(row + src.bottom - src.top, col + src.right - src.left);
    for i in 0..=(src.bottom - src.top) {
        for j in 0..=(src.right - src.left) {
            if let Some(cell) = saved.cell(src.top + i, src.left + j).cloned() {
                if let Some(dst) = t.cell_mut(row + i, col + j) {
                    *dst = cell;
                }
            }
        }
    }
}

/// Helper 0x492be0: a step with its link, an empty action and the transition below.
pub fn place_step(t: &mut Tableau, r: i32, c: i32) {
    t.set_q(r, c, 22);
    t.set_t(r, c, "");
    t.set_d(r, c, false);
    t.set_q(r, c + 1, 10);
    t.set_q(r, c + 2, 50);
    t.set_t(r, c + 2, "");
    t.set_d(r, c + 2, false);
    t.set_q(r + 1, c, 23);
}

/// Esquisse > 1 étape (0x493820). Err = "Pas la place....".
/// The original refused rows past 47 / columns past 37; the rebuild's sheet grows instead.
pub fn sketch_one_step(t: &mut Tableau, s: Sel) -> Result<Sel, ()> {
    place_step(t, s.top, s.left);
    Ok(s.shifted(2, 0))
}

/// Esquisse > Aiguillage (0x49392c).
pub fn sketch_aiguillage(t: &mut Tableau, s: Sel) -> Result<Sel, ()> {
    let (r, c) = (s.top, s.left);
    // room is needed above and on the left; below and on the right the sheet grows
    if r < 2 || c < 5 {
        return Err(());
    }
    if t.q(r - 1, c) == 23 {
        t.set_q(r - 1, c, 5);
    }
    t.set_q(r, c, 13);
    t.set_q(r, c - 1, 10);
    t.set_q(r, c - 2, 10);
    t.set_q(r, c - 3, 10);
    t.set_q(r, c - 4, 6);
    t.set_q(r + 1, c, 23);
    t.set_q(r + 1, c - 4, 23);
    Ok(s.shifted(2, 0))
}

/// Esquisse > Boucle n étapes (0x493c78).
pub fn sketch_boucle(t: &mut Tableau, s: Sel, n: u32) -> Result<Sel, ()> {
    if s.left < 3 {
        return Err(());
    }
    let (t0, l0) = (s.top, s.left);
    t.set_q(t0 - 1, l0 - 2, 6);
    t.set_q(t0 - 1, l0 - 1, 10);
    t.set_q(t0 - 1, l0, 12);
    let mut cur = s;
    for i in 1..=n {
        t.set_q(cur.top, cur.left - 2, 5);
        t.set_q(cur.top + 1, cur.left - 2, if i == 2 { 29 } else { 5 });
        match sketch_one_step(t, cur) {
            Ok(ns) => cur = ns,
            Err(_) => break,
        }
    }
    t.set_q(cur.top, cur.left - 2, 3);
    t.set_q(cur.top, cur.left - 1, 10);
    t.set_q(cur.top, cur.left, 9);
    Ok(cur)
}

/// Esquisse > Parallélisme (0x492eac).
pub fn sketch_parallelisme(t: &mut Tableau, s: Sel) -> Result<Sel, ()> {
    let (r, c) = (s.top, s.left);
    if c < 5 {
        return Err(());
    }
    // opening double bar
    t.set_q(r, c, 17);
    for dc in [-3, -2, -1, 1, 2] {
        t.set_q(r, c + dc, 16);
    }
    t.set_q(r, c - 4, 18);
    t.set_q(r, c + 3, 18);
    // one step on each branch, then a second (empty) step
    place_step(t, r + 1, c - 4);
    place_step(t, r + 1, c + 3);
    for cc in [c - 4, c + 3] {
        t.set_q(r + 3, cc, 22);
        t.set_t(r + 3, cc, "");
        t.set_d(r + 3, cc, false);
    }
    // closing double bar
    t.set_q(r + 4, c, 18);
    for dc in [-3, -2, -1, 1, 2] {
        t.set_q(r + 4, c + dc, 16);
    }
    t.set_q(r + 4, c - 4, 17);
    t.set_q(r + 4, c + 3, 17);
    // transition and its receptivity
    t.set_q(r + 5, c, 23);
    t.set_q(r + 5, c + 2, 26);
    t.set_t(r + 5, c + 2, "1");
    Ok(s.shifted(6, 0))
}

/// Défaire / Refaire stacks (`Pile: array[1..8] of Ttableau`, PushUndo 0x484044).
pub struct Undo {
    undo: Vec<Tableau>,
    redo: Vec<Tableau>,
}

pub const PILE: usize = 8;

impl Undo {
    pub fn new() -> Self {
        Undo { undo: vec![], redo: vec![] }
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
    pub fn push(&mut self, t: &Tableau) {
        self.redo.clear();
        self.undo.push(t.clone());
        if self.undo.len() > PILE {
            self.undo.remove(0);
        }
    }
    pub fn undo(&mut self, t: &mut Tableau) -> bool {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(t, prev));
            if self.redo.len() > PILE {
                self.redo.remove(0);
            }
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self, t: &mut Tableau) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(t, next));
            if self.undo.len() > PILE {
                self.undo.remove(0);
            }
            true
        } else {
            false
        }
    }
    pub fn n_undo(&self) -> usize {
        self.undo.len()
    }
    pub fn n_redo(&self) -> usize {
        self.redo.len()
    }
}

/// Cell kind shown in Label2 when one cell is clicked (Drawgrid1Click, 0x48f3e0).
pub fn kind_name(q: u8) -> &'static str {
    match q {
        1..=15 => "Arc",
        16 | 17 | 18 | 21 => "Parallélisme/Moe",
        22 => "Boite texte/Etape",
        23 => "Transition",
        24 => "Etape Initiale",
        25 => "Macro-étape",
        26 => "Texte",
        27 => "Transition source",
        28 => "Transition puits",
        29 | 30 | 57 | 58 => "Flèche",
        50 => "Action",
        51 => "Sous-programme",
        52 => "Encapsulante",
        53 => "Condition de l' Action",
        54 => "Encapsulante Initiale",
        55 => "Sommateur",
        56 => "Forçage",
        59 => "Texte Hors-case",
        60 => "Croisement",
        61 => "Flèche double Moe",
        62 => "Bulle",
        63 => "Masse",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arc_between_steps() {
        let mut t = Tableau::new();
        t.set_q(2, 3, 22);
        t.set_q(4, 3, 22);
        arc(&mut t, Sel::cell(3, 3));
        assert_eq!(t.q(3, 3), 5);
    }
    /// Writes shots/sample.g7t: a small Grafcet using most cell kinds (for screenshots).
    #[test]
    fn write_sample() {
        let mut t = Tableau::new();
        let s = sketch_boucle(&mut t, Sel::cell(3, 6), 3).unwrap();
        t.set_q(3, 6, 24);
        t.set_t(3, 6, "10");
        t.set_t(3, 8, "Sortir vérin A| Mettre en marche le convoyeur");
        t.set_t(5, 6, "20");
        t.set_t(5, 8, "V3+|¯KM1");
        t.set_d(5, 6, true);
        t.set_t(7, 6, "30");
        t.set_q(7, 8, 56);
        t.set_t(7, 8, "P");
        for (r, txt) in [(4, "dcy.!a0+!B"), (6, "¯a1"), (8, "_b1")] {
            t.set_q(r, 8, 26);
            t.set_t(r, 8, txt);
        }
        let _ = s;
        // a macro step, an encapsulating step, a bubble, a summing junction, a crossing
        t.set_q(3, 14, 25);
        t.set_t(3, 14, "M5");
        t.set_q(5, 14, 52);
        t.set_t(5, 14, "E6");
        t.set_q(7, 14, 62);
        t.set_t(7, 14, "B");
        t.set_q(9, 14, 55);
        t.set_t(9, 14, "+-__");
        t.set_q(4, 14, 5);
        t.set_q(6, 14, 60);
        t.set_q(6, 13, 10);
        t.set_q(6, 15, 10);
        t.set_q(8, 14, 57);
        t.set_q(11, 14, 63);
        t.set_q(10, 14, 5);
        t.set_q(3, 16, 59);
        t.set_t(3, 16, "Texte hors case");
        t.set_q(5, 16, 53);
        t.set_t(5, 16, "t/X5/2s");
        t.set_q(9, 16, 61);
        let b = t.to_g7t();
        std::fs::create_dir_all("shots").unwrap();
        std::fs::write("shots/sample.g7t", b).unwrap();
    }

    #[test]
    fn boucle_runs() {
        let mut t = Tableau::new();
        let s = sketch_boucle(&mut t, Sel::cell(5, 10), 2).unwrap();
        assert_eq!(s.top, 9);
        assert_eq!(t.q(9, 10), 9);
        assert_eq!(t.q(8, 8), 29);
    }
}
