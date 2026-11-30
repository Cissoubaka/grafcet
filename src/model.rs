//! The drawing sheet: `tableau : array[-1..maxligne+1, -1..maxcolonne+1] of Contenu`
//! and the file formats (.g7t, .arh, .arg). See MECHANICS.md.
//!
//! The original sheet is fixed at maxligne = 50, maxcolonne = 40. At the person's request the
//! rebuild's sheet grows without limit: it starts at that size and always keeps `SPARE` empty
//! rows and columns beyond the last used cell (or the selection).

/// The original sheet size (and the smallest the rebuild's sheet gets).
pub const MAXLIGNE: i32 = 50;
pub const MAXCOLONNE: i32 = 40;
/// Empty rows / columns always kept beyond what is used, so there is room to draw further.
pub const SPARE: i32 = 10;
/// `Rien` (empty cell).
pub const RIEN: u8 = 100;
/// Text length of the current format (`string[150]`).
pub const TEXT_MAX: usize = 150;

/// Size of one `.g7t` record: Quoi, Drapeau, string[150].
pub const G7T_CELL: usize = 1 + 1 + 1 + TEXT_MAX; // 153
/// Rows -1..=51 and columns -1..=41 of the original sheet.
const NR0: usize = (MAXLIGNE + 3) as usize; // 53
const NC0: usize = (MAXCOLONNE + 3) as usize; // 43
pub const G7T_SIZE: usize = NR0 * NC0 * G7T_CELL; // 348687
/// `.arh`: Quoi, Drapeau, string[30], same [-1..51, -1..41] shape.
pub const ARH_CELL: usize = 1 + 1 + 1 + 30; // 33
pub const ARH_SIZE: usize = NR0 * NC0 * ARH_CELL; // 75207
/// `.arg`: array[0..50, 0..40] of (Quoi, string[20]).
pub const ARG_CELL: usize = 1 + 1 + 20; // 22
pub const ARG_SIZE: usize = 51 * 41 * ARG_CELL; // 46002
/// Bigger sheets are saved as "G7TX" + version (u16) + maxligne (u32) + maxcolonne (u32),
/// followed by the same 153-byte records for [-1..maxligne+1, -1..maxcolonne+1].
const G7TX_MAGIC: &[u8; 4] = b"G7TX";

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub quoi: u8,
    pub drapeau: bool,
    pub texte: String,
}

impl Cell {
    pub fn rien() -> Self {
        Cell { quoi: RIEN, drapeau: false, texte: String::new() }
    }
}

#[derive(Clone, PartialEq)]
pub struct Tableau {
    /// maxligne / maxcolonne of this sheet (grid rows 0..rows-1, columns 0..cols-1).
    rows: i32,
    cols: i32,
    cells: Vec<Cell>,
}

impl Tableau {
    /// Fresh sheet: the program's globals start at zero, then `ClearTableau` (0x48c3d4)
    /// puts `Rien` in rows 0..50 / columns 0..40.
    pub fn new() -> Self {
        Self::with_size(MAXLIGNE, MAXCOLONNE)
    }

    fn with_size(rows: i32, cols: i32) -> Self {
        let n = ((rows + 3) * (cols + 3)) as usize;
        let mut t = Tableau {
            rows,
            cols,
            cells: vec![Cell { quoi: 0, drapeau: false, texte: String::new() }; n],
        };
        for r in 0..=rows {
            for c in 0..=cols {
                *t.cell_mut(r, c).unwrap() = Cell::rien();
            }
        }
        t
    }

    /// maxligne: the grid has rows 0..rows()-1.
    pub fn rows(&self) -> i32 {
        self.rows
    }
    /// maxcolonne: the grid has columns 0..cols()-1.
    pub fn cols(&self) -> i32 {
        self.cols
    }

    /// Back to an empty sheet of the original size.
    pub fn clear(&mut self) {
        *self = Self::new();
    }

    fn idx(&self, r: i32, c: i32) -> Option<usize> {
        if r < -1 || r > self.rows + 1 || c < -1 || c > self.cols + 1 {
            return None;
        }
        Some(((r + 1) * (self.cols + 3) + (c + 1)) as usize)
    }

    pub fn cell(&self, r: i32, c: i32) -> Option<&Cell> {
        self.idx(r, c).map(|i| &self.cells[i])
    }
    pub fn cell_mut(&mut self, r: i32, c: i32) -> Option<&mut Cell> {
        let i = self.idx(r, c)?;
        Some(&mut self.cells[i])
    }
    /// Quoi, or `Rien` outside the array.
    pub fn q(&self, r: i32, c: i32) -> u8 {
        self.cell(r, c).map(|x| x.quoi).unwrap_or(RIEN)
    }
    /// Writing past the edge grows the sheet (the original's sheet was fixed).
    pub fn set_q(&mut self, r: i32, c: i32, q: u8) {
        self.ensure(r, c);
        if let Some(x) = self.cell_mut(r, c) {
            x.quoi = q;
        }
    }
    pub fn t(&self, r: i32, c: i32) -> &str {
        self.cell(r, c).map(|x| x.texte.as_str()).unwrap_or("")
    }
    pub fn set_t(&mut self, r: i32, c: i32, s: &str) {
        self.ensure(r, c);
        if let Some(x) = self.cell_mut(r, c) {
            x.texte = clamp_text(s, TEXT_MAX);
        }
    }
    pub fn d(&self, r: i32, c: i32) -> bool {
        self.cell(r, c).map(|x| x.drapeau).unwrap_or(false)
    }
    pub fn set_d(&mut self, r: i32, c: i32, v: bool) {
        self.ensure(r, c);
        if let Some(x) = self.cell_mut(r, c) {
            x.drapeau = v;
        }
    }

    /// Grow (never shrink) so that cell (r, c) has `SPARE` free rows / columns after it.
    pub fn ensure(&mut self, r: i32, c: i32) {
        let want_r = (r + SPARE).max(self.rows);
        let want_c = (c + SPARE).max(self.cols);
        if want_r == self.rows && want_c == self.cols {
            return;
        }
        let mut n = Self::with_size(want_r, want_c);
        for rr in -1..=self.rows + 1 {
            for cc in -1..=self.cols + 1 {
                let cell = self.cell(rr, cc).unwrap().clone();
                // the old outer border (row rows+1 / column cols+1) is inside the new sheet
                let inside = rr <= self.rows && cc <= self.cols;
                if inside || cell.quoi != 0 {
                    *n.cell_mut(rr, cc).unwrap() = cell;
                }
            }
        }
        *self = n;
    }

    /// Last used row and column (0 when the sheet is empty).
    pub fn used_extent(&self) -> (i32, i32) {
        let (mut lr, mut lc) = (0, 0);
        for r in 0..=self.rows {
            for c in 0..=self.cols {
                if self.q(r, c) != RIEN {
                    lr = lr.max(r);
                    lc = lc.max(c);
                }
            }
        }
        (lr, lc)
    }

    /// Room after the drawing: keep `SPARE` free rows / columns beyond the last used cell.
    pub fn fit(&mut self) {
        let (r, c) = self.used_extent();
        self.ensure(r, c);
    }

    // ---------- files ----------

    /// `Sauvegarder1Click` (0x490180): cells whose Quoi is Rien get an empty text and a
    /// false Drapeau, then the whole array is written with BlockWrite. A drawing that fits the
    /// original 50 x 40 sheet is written exactly as the original program writes it (and so can
    /// be opened by it); a bigger one gets the "G7TX" header with its size.
    pub fn to_g7t(&mut self) -> Vec<u8> {
        for cell in self.cells.iter_mut() {
            if cell.quoi == RIEN {
                cell.texte.clear();
                cell.drapeau = false;
            }
        }
        let (ur, uc) = self.used_extent();
        let mut out = Vec::new();
        if ur <= MAXLIGNE && uc <= MAXCOLONNE {
            for r in -1..=MAXLIGNE + 1 {
                for c in -1..=MAXCOLONNE + 1 {
                    let cell = if r <= MAXLIGNE && c <= MAXCOLONNE {
                        self.cell(r, c).cloned().unwrap_or_else(Cell::rien)
                    } else {
                        // the original's outer border was never written to: zeros
                        Cell { quoi: 0, drapeau: false, texte: String::new() }
                    };
                    push_cell(&mut out, &cell);
                }
            }
        } else {
            out.extend_from_slice(G7TX_MAGIC);
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&(self.rows as u32).to_le_bytes());
            out.extend_from_slice(&(self.cols as u32).to_le_bytes());
            for cell in &self.cells {
                push_cell(&mut out, cell);
            }
        }
        out
    }

    /// `Lire2click` (0x4927f4): BlockRead of the whole array (or a bigger "G7TX" sheet).
    pub fn from_g7t(data: &[u8]) -> Result<Self, String> {
        if data.len() >= 14 && &data[0..4] == G7TX_MAGIC {
            let rows = u32::from_le_bytes(data[6..10].try_into().unwrap()) as i32;
            let cols = u32::from_le_bytes(data[10..14].try_into().unwrap()) as i32;
            if !(MAXLIGNE..=100_000).contains(&rows) || !(MAXCOLONNE..=100_000).contains(&cols) {
                return Err("taille de grille invalide".into());
            }
            let n = ((rows + 3) * (cols + 3)) as usize;
            let body = &data[14..];
            if body.len() < n * G7T_CELL {
                return Err(format!("taille {} au lieu de {}", data.len(), 14 + n * G7T_CELL));
            }
            let mut t = Tableau::with_size(rows, cols);
            for (i, cell) in t.cells.iter_mut().enumerate() {
                *cell = read_cell(&body[i * G7T_CELL..(i + 1) * G7T_CELL]);
            }
            t.fit();
            return Ok(t);
        }
        if data.len() < G7T_SIZE {
            return Err(format!("taille {} au lieu de {}", data.len(), G7T_SIZE));
        }
        let mut t = Tableau::new();
        for (i, cell) in t.cells.iter_mut().enumerate() {
            *cell = read_cell(&data[i * G7T_CELL..(i + 1) * G7T_CELL]);
        }
        t.fit();
        Ok(t)
    }

    /// `Lire1Click` (0x4903d4), "ancien format" .arh: rows 0..50 / columns 0..40 are copied
    /// (Quoi and Texte); Drapeau is reset.
    pub fn from_arh(data: &[u8]) -> Result<Self, String> {
        if data.len() < ARH_SIZE {
            return Err(format!("taille {} au lieu de {}", data.len(), ARH_SIZE));
        }
        let mut t = Tableau::new();
        for r in 0..=MAXLIGNE {
            for c in 0..=MAXCOLONNE {
                let i = ((r + 1) as usize) * NC0 + (c + 1) as usize;
                let b = &data[i * ARH_CELL..(i + 1) * ARH_CELL];
                let cell = t.cell_mut(r, c).unwrap();
                cell.quoi = b[0];
                cell.drapeau = false;
                cell.texte = read_short_string(&b[2..], 30);
            }
        }
        t.fit();
        Ok(t)
    }

    /// Oldest format `.arg` (from the person's source): array[0..50, 0..40] of
    /// (Quoi: byte; Texte: string[20]).
    pub fn from_arg(data: &[u8]) -> Result<Self, String> {
        if data.len() < ARG_SIZE {
            return Err(format!("taille {} au lieu de {}", data.len(), ARG_SIZE));
        }
        let mut t = Tableau::new();
        for r in 0..=MAXLIGNE {
            for c in 0..=MAXCOLONNE {
                let i = (r as usize) * 41 + c as usize;
                let b = &data[i * ARG_CELL..(i + 1) * ARG_CELL];
                let cell = t.cell_mut(r, c).unwrap();
                cell.quoi = b[0];
                cell.drapeau = false;
                cell.texte = read_short_string(&b[1..], 20);
            }
        }
        t.fit();
        Ok(t)
    }
}

fn push_cell(out: &mut Vec<u8>, cell: &Cell) {
    out.push(cell.quoi);
    out.push(cell.drapeau as u8);
    push_short_string(out, &cell.texte, TEXT_MAX);
}

fn read_cell(b: &[u8]) -> Cell {
    Cell { quoi: b[0], drapeau: b[1] != 0, texte: read_short_string(&b[2..], TEXT_MAX) }
}

pub fn clamp_text(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn push_short_string(out: &mut Vec<u8>, s: &str, max: usize) {
    let bytes: Vec<u8> = s.chars().map(char_to_cp1252).take(max).collect();
    out.push(bytes.len() as u8);
    out.extend_from_slice(&bytes);
    out.extend(std::iter::repeat(0u8).take(max - bytes.len()));
}

fn read_short_string(b: &[u8], max: usize) -> String {
    let n = (b[0] as usize).min(max).min(b.len() - 1);
    b[1..1 + n].iter().map(|&x| cp1252_to_char(x)).collect()
}

const CP1252_HIGH: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

/// Windows-1252 (the program's ANSI code page) to Unicode.
pub fn cp1252_to_char(b: u8) -> char {
    if (0x80..0xA0).contains(&b) {
        char::from_u32(CP1252_HIGH[(b - 0x80) as usize] as u32).unwrap_or('?')
    } else {
        b as char
    }
}

pub fn char_to_cp1252(c: char) -> u8 {
    let u = c as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) {
        return u as u8;
    }
    for (i, &v) in CP1252_HIGH.iter().enumerate() {
        if v as u32 == u {
            return 0x80 + i as u8;
        }
    }
    b'?'
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut t = Tableau::new();
        t.set_q(3, 4, 22);
        t.set_t(3, 4, "Étape ¯x");
        t.set_d(3, 4, true);
        let b = t.to_g7t();
        assert_eq!(b.len(), G7T_SIZE);
        let u = Tableau::from_g7t(&b).unwrap();
        assert_eq!(u.t(3, 4), "Étape ¯x");
        assert!(u.d(3, 4));
        assert_eq!(u.q(3, 4), 22);
    }
    #[test]
    fn grows_and_roundtrips_big() {
        let mut t = Tableau::new();
        t.set_q(120, 75, 22);
        t.set_t(120, 75, "99");
        assert!(t.rows() >= 130 && t.cols() >= 85);
        assert_eq!(t.q(120, 75), 22);
        let b = t.to_g7t();
        assert_eq!(&b[0..4], b"G7TX");
        let u = Tableau::from_g7t(&b).unwrap();
        assert_eq!(u.t(120, 75), "99");
        assert_eq!(u.q(5, 5), RIEN);
        // a sample for screenshots: steps on both sides of the old 50-row limit
        let mut s = Tableau::new();
        for (i, r) in [44, 48, 52, 56].iter().enumerate() {
            s.set_q(*r, 3, 22);
            s.set_t(*r, 3, &format!("{}", 10 * (i + 1)));
        }
        std::fs::create_dir_all("shots").unwrap();
        std::fs::write("shots/big.g7t", s.to_g7t()).unwrap();
    }
}
