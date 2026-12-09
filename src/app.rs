//! The main window (TForm1) and its dialogs (TForm2..TForm6, InputQuery, MessageDlg,
//! TFontDialog, TAboutBox). Coordinates come from the forms' DFM resources; the rules from
//! MECHANICS.md.

use crate::canvas_egui::EguiCanvas;
use crate::fonts::FontTable;
use crate::gdi_text::TFont;
use crate::model::{Tableau, RIEN};
use crate::ops::{self, Sel, Undo};
use crate::render::{self, Layout, Prefs, GREEN, RED, WHITE};
use crate::widgets::{self as w, at, Glyph};
use egui::{Color32, FontFamily, FontId, Order, Pos2, Rect, Sense, Stroke, Vec2};
use std::path::PathBuf;

// measured on reference/picture-3.png: menu bar 18 px, hint line down to the grid border 18 px
const MENU_H: f32 = 18.0;
const LEFT_W: f32 = 113.0;
const PANEL3_H: f32 = 18.0;
const CREAM: Color32 = Color32::from_rgb(255, 251, 240);
const GRID_LINE: Color32 = Color32::from_rgb(192, 192, 192);

pub fn icon() -> egui::IconData {
    // a small "00" display, drawn here (not taken from the original)
    let n = 32usize;
    let mut rgba = vec![0u8; n * n * 4];
    let mut put = |x: usize, y: usize, v: u8| {
        let i = (y * n + x) * 4;
        rgba[i] = v;
        rgba[i + 1] = v;
        rgba[i + 2] = v;
        rgba[i + 3] = 255;
    };
    for y in 2..30 {
        for x in 1..31 {
            let border = y == 2 || y == 29 || x == 1 || x == 30;
            put(x, y, if border { 0 } else { 255 });
        }
    }
    for (x0, x1) in [(5usize, 14usize), (17, 26)] {
        for y in 8..24 {
            for x in x0..x1 {
                let ring = y < 10 || y > 21 || x < x0 + 2 || x > x1 - 3;
                if ring {
                    put(x, y, 0);
                }
            }
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridFont {
    pub name: String,
    pub px: i32,
    pub bold: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum InputFor {
    Boite,
    Bulle,
    Sommateur,
    HorsCase,
}

#[derive(Clone, Copy, PartialEq)]
enum CountFor {
    NEtapes,
    Boucle,
}

#[derive(Clone, Copy, PartialEq)]
enum After {
    New,
    OpenG7t,
    OpenArh,
    Quit,
}

#[derive(Clone, Copy, PartialEq)]
enum F5 {
    Action,
    Texte,
}

struct EtapeDlg {
    r: i32,
    c: i32,
    kind: u8,
    active: bool,
    num: String,
    action: String,
    action_cur: usize,
    forcage: bool,
    recep: String,
    recep_cur: usize,
    simple: bool,
    puits: bool,
}

enum Dlg {
    Etape(EtapeDlg),
    Transition { r: i32, c: i32, kind: u8, text: String, cur: usize },
    Form5 { mode: F5, r: i32, c: i32, text: String, cur: usize },
    Condition { r: i32, c: i32, text: String, cur: usize },
    Input { purpose: InputFor, r: i32, c: i32, prompt: &'static str, text: String, max: usize },
    Count { purpose: CountFor, text: String },
    Font(GridFont),
    About,
    SaveAsk(After),
    Message(String),
}

struct DlgWin {
    dlg: Dlg,
    pos: Option<Pos2>,
}

pub struct GrafcetApp {
    t: Tableau,
    undo: Undo,
    sel: Sel,
    anchor: (i32, i32),
    dragging: bool,
    /// Copier/Coller: the copy of the sheet and the copied block, waiting for a click.
    coller: Option<(Tableau, Sel)>,
    modified: bool,
    filename: Option<PathBuf>,
    prefs: Prefs,
    font: GridFont,
    fonts: FontTable,
    resultat: bool,
    label1: String,
    label2: String,
    dlg: Option<DlgWin>,
    cancel_dialog: bool,
    pending_jpg: bool,
    quit_ok: bool,
    close_now: bool,
    screenshot: Option<String>,
    frames: u32,
    shot_sent: bool,
}

impl GrafcetApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<String>, open: Option<String>) -> Self {
        let fonts = crate::fonts::install(&cc.egui_ctx);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.window_fill = MENU_BG;
        style.visuals.panel_fill = w::BTN_FACE;
        style.visuals.extreme_bg_color = Color32::WHITE;
        style.visuals.selection.bg_fill = Color32::from_rgb(0, 120, 215);
        style.visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(122, 122, 122));
        let menu_font = FontId::new(12.0, FontFamily::Name("menu".into()));
        style.text_styles.insert(egui::TextStyle::Button, menu_font.clone());
        style.text_styles.insert(egui::TextStyle::Body, menu_font);
        style.spacing.menu_margin = egui::Margin::same(3.0);
        style.spacing.button_padding = Vec2::new(7.0, 2.0);
        cc.egui_ctx.set_style(style);
        let mut app = GrafcetApp {
            t: Tableau::new(),
            undo: Undo::new(),
            sel: Sel::cell(1, 1),
            anchor: (1, 1),
            dragging: false,
            coller: None,
            modified: false,
            filename: None,
            prefs: Prefs::default(),
            font: GridFont { name: "Arial".into(), px: 21, bold: true },
            fonts,
            resultat: false,
            label1: String::new(),
            label2: String::new(),
            dlg: None,
            cancel_dialog: false,
            pending_jpg: false,
            quit_ok: false,
            close_now: false,
            screenshot,
            frames: 0,
            shot_sent: false,
        };
        if let Some(p) = open {
            app.load_path(PathBuf::from(p));
        }
        // --resultat: start on the Résultat view (handy to check the picture)
        app.resultat = std::env::var("GRAFCET_RESULTAT").is_ok();
        // GRAFCET_COUNT=<n>: start with the "n étapes" window open (handy to check it)
        if let Ok(n) = std::env::var("GRAFCET_COUNT") {
            app.open_dlg(Dlg::Count { purpose: CountFor::NEtapes, text: n });
        }
        // GRAFCET_ABOUT: start with the "A propos" window open (handy to check it)
        if std::env::var("GRAFCET_ABOUT").is_ok() {
            app.open_dlg(Dlg::About);
        }
        app
    }

    /// The grid font (Drawgrid1.Font), drawn and measured by Windows for sharp text.
    fn grid_font(&self) -> TFont {
        TFont::new(&self.font.name, self.font.px, self.font.bold)
    }


    fn push(&mut self) {
        self.undo.push(&self.t);
        self.modified = true;
    }

    fn open_dlg(&mut self, d: Dlg) {
        self.dlg = Some(DlgWin { dlg: d, pos: None });
    }

    fn message(&mut self, s: &str) {
        self.open_dlg(Dlg::Message(s.to_string()));
    }

    fn top_left(&self) -> (i32, i32) {
        (self.sel.top, self.sel.left)
    }

    fn set_cell(&mut self, r: i32, c: i32, q: u8, text: Option<&str>) {
        self.t.set_q(r, c, q);
        if let Some(s) = text {
            self.t.set_t(r, c, s);
        }
    }

    // ------------------------------------------------------------------ files

    fn do_new(&mut self) {
        // Nouveau1Click 0x49084c
        self.push();
        self.t.clear();
        self.modified = false;
        self.filename = None;
    }

    fn save_as(&mut self) -> bool {
        // Sauvegarder1Click 0x490180
        let Some(path) = rfd::FileDialog::new().add_filter("Grafcet", &["g7t"]).save_file() else {
            return false;
        };
        let path = path.with_extension("g7t");
        let bytes = self.t.to_g7t();
        match std::fs::write(&path, bytes) {
            Ok(_) => {
                self.modified = false;
                self.filename = Some(path);
                true
            }
            Err(e) => {
                self.message(&format!("Impossible d'écrire le fichier : {e}"));
                false
            }
        }
    }

    fn open_file(&mut self, arh: bool) {
        let dlg = if arh {
            rfd::FileDialog::new()
                .add_filter("Grafcet (ancien format)", &["arh"])
                .add_filter("Grafcet (très ancien format)", &["arg"])
        } else {
            rfd::FileDialog::new().add_filter("Grafcet", &["g7t"])
        };
        if let Some(p) = dlg.pick_file() {
            self.load_path(p);
        }
    }

    fn load_path(&mut self, p: PathBuf) {
        let data = match std::fs::read(&p) {
            Ok(d) => d,
            Err(e) => {
                self.message(&format!("Impossible de lire le fichier : {e}"));
                return;
            }
        };
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let res = match ext.as_str() {
            "arh" => Tableau::from_arh(&data),
            "arg" => Tableau::from_arg(&data),
            _ => match data.len() {
                n if n == crate::model::ARH_SIZE => Tableau::from_arh(&data),
                n if n == crate::model::ARG_SIZE => Tableau::from_arg(&data),
                _ => Tableau::from_g7t(&data),
            },
        };
        match res {
            Ok(t) => {
                self.undo.push(&self.t);
                self.t = t;
                self.modified = false;
                self.filename = if ext == "g7t" { Some(p) } else { None };
                self.sel = Sel::cell(1, 1);
                self.anchor = (1, 1);
            }
            Err(e) => self.message(&format!("Fichier illisible ({e})")),
        }
    }

    fn ask_then(&mut self, after: After) {
        if self.modified {
            self.open_dlg(Dlg::SaveAsk(after));
        } else {
            self.run_after(after);
        }
    }

    fn run_after(&mut self, after: After) {
        match after {
            After::New => self.do_new(),
            After::OpenG7t => self.open_file(false),
            After::OpenArh => self.open_file(true),
            After::Quit => {
                self.quit_ok = true;
                self.close_now = true;
            }
        }
    }

    #[cfg(windows)]
    fn gdi_font(&self) -> crate::gdi::FontSpec {
        crate::gdi::FontSpec { name: self.font.name.clone(), px: self.font.px, bold: self.font.bold }
    }

    #[cfg(windows)]
    fn bitmap(&mut self) -> Option<image::RgbImage> {
        match crate::gdi::render_bitmap(&self.t, &self.prefs, &self.gdi_font(), 2000) {
            Ok(i) => Some(i),
            Err(e) => {
                self.message(&e);
                None
            }
        }
    }

    fn export(&mut self, kind: &str) {
        #[cfg(windows)]
        {
            match kind {
                "jpg" => {
                    if let Some(img) = self.bitmap() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Fichier image JPEG (*.jpg)", &["jpg"])
                            .save_file()
                        {
                            if let Err(e) = img.save_with_format(p.with_extension("jpg"), image::ImageFormat::Jpeg) {
                                self.message(&format!("{e}"));
                            }
                        }
                    }
                }
                "mspaint" => {
                    if let Some(img) = self.bitmap() {
                        let mut path = PathBuf::from("C:\\temporaire.bmp");
                        if img.save_with_format(&path, image::ImageFormat::Bmp).is_err() {
                            path = std::env::temp_dir().join("temporaire.bmp");
                            if let Err(e) = img.save_with_format(&path, image::ImageFormat::Bmp) {
                                self.message(&format!("{e}"));
                                return;
                            }
                        }
                        let _ = std::process::Command::new("mspaint").arg(&path).spawn();
                    }
                }
                "bmpclip" => {
                    if let Some(img) = self.bitmap() {
                        let (wd, ht) = img.dimensions();
                        let rgba: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
                        let r = arboard::Clipboard::new().and_then(|mut c| {
                            c.set_image(arboard::ImageData {
                                width: wd as usize,
                                height: ht as usize,
                                bytes: rgba.into(),
                            })
                        });
                        if r.is_err() {
                            self.message("Presse-papier indisponible");
                        }
                    }
                }
                "emf" => {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Métafichiers évolués (*.emf)", &["emf"])
                        .save_file()
                    {
                        let p = p.with_extension("emf");
                        if let Err(e) =
                            crate::gdi::save_emf(&self.t, &self.prefs, &self.gdi_font(), &p.to_string_lossy())
                        {
                            self.message(&e);
                        }
                    }
                }
                "emfclip" => {
                    if let Err(e) = crate::gdi::emf_to_clipboard(&self.t, &self.prefs, &self.gdi_font()) {
                        self.message(&e);
                    }
                }
                _ => {}
            }
        }
        #[cfg(not(windows))]
        {
            let _ = kind;
            self.message("Disponible seulement sous Windows");
        }
    }

    fn export_svg(&mut self, ctx: &egui::Context) {
        let Some(p) = rfd::FileDialog::new().add_filter("Fichier .SVG", &["svg"]).save_file() else {
            return;
        };
        let font = self.grid_font();
        let ctx2 = ctx.clone();
        let mut measure = move |s: &str| -> (i32, i32) {
            if s.is_empty() {
                return (0, 0);
            }
            let v = crate::gdi_text::measure(&ctx2, &font, s);
            (v.x.round() as i32, v.y.round() as i32)
        };
        let mut cv = crate::svg::SvgCanvas::new(&mut measure, self.font.px, self.font.bold);
        let lay = render::compute_layout(&self.t, &mut cv);
        let (wd, ht) = render::picture_size(&self.t, &lay);
        render::draw_picture(&mut cv, &self.t, &self.prefs, wd, ht);
        let date = date_string();
        let doc = cv.document(wd, ht, &date);
        let bytes: Vec<u8> = doc.chars().map(crate::model::char_to_cp1252).collect();
        if let Err(e) = std::fs::write(p.with_extension("svg"), bytes) {
            self.message(&format!("{e}"));
        }
    }

    // ------------------------------------------------------------------ grid events

    /// Drawgrid1Click 0x48f3e0
    fn grid_click(&mut self) {
        if let Some((saved, src)) = self.coller.take() {
            // CopiercollerClick: the click gives the place of the copy
            self.push();
            let (r, c) = (self.sel.top, self.sel.left);
            ops::paste(&mut self.t, &saved, src, r, c);
            let h = src.bottom - src.top;
            let wd = src.right - src.left;
            self.sel = Sel {
                top: r,
                left: c,
                bottom: r + h,
                right: c + wd,
            };
        }
        self.label1 = if self.modified { "Modifié".into() } else { String::new() };
        self.label2 = if self.sel.single() {
            ops::kind_name(self.t.q(self.sel.top, self.sel.left)).to_string()
        } else {
            String::new()
        };
    }

    /// Drawgrid1DblClick 0x4929bc
    fn grid_dblclick(&mut self) {
        if !self.sel.single() || self.coller.is_some() {
            return;
        }
        let (r, c) = self.top_left();
        match self.t.q(r, c) {
            22 => {
                if matches!(self.t.q(r, c + 2), 50 | 56) || matches!(self.t.q(r + 1, c), 17 | 23 | 28) {
                    self.etape_complete();
                } else {
                    self.input(InputFor::Boite);
                }
            }
            24 | 25 | 52 | 54 => self.etape_complete(),
            26 => self.form5(F5::Texte),
            23 | 27 | 28 => self.transition(),
            50 => self.form5(F5::Action),
            53 => self.condition(),
            55 => self.input(InputFor::Sommateur),
            59 => self.input(InputFor::HorsCase),
            62 => self.input(InputFor::Bulle),
            _ => {}
        }
    }

    // ------------------------------------------------------------------ palette

    fn etape_complete(&mut self) {
        // EtapecompClick 0x48d790: Form2 filled from the cells around the step
        self.push();
        let (r, c) = self.top_left();
        let q = self.t.q(r, c);
        let is_step = matches!(q, 22 | 24 | 25 | 52 | 54);
        let kind = if is_step { q } else { 22 };
        let num = if is_step { self.t.t(r, c).to_string() } else { String::new() };
        let action = if matches!(self.t.q(r, c + 2), 22 | 50 | 56) { self.t.t(r, c + 2).to_string() } else { String::new() };
        let below = self.t.q(r + 1, c);
        let recep = if matches!(below, 23 | 28) && self.t.q(r + 1, c + 2) == 26 {
            self.t.t(r + 1, c + 2).to_string()
        } else {
            String::new()
        };
        let d = EtapeDlg {
            r,
            c,
            kind,
            active: self.t.d(r, c),
            action_cur: action.chars().count(),
            recep_cur: recep.chars().count(),
            num,
            action,
            forcage: self.t.q(r, c + 2) == 56,
            recep,
            simple: below == 23,
            puits: below == 28,
        };
        self.open_dlg(Dlg::Etape(d));
    }

    fn apply_etape(&mut self, d: EtapeDlg) {
        let (r, c) = (d.r, d.c);
        if d.num.is_empty() && d.action.is_empty() && d.recep.is_empty() {
            return;
        }
        self.t.set_t(r, c, &d.num);
        self.t.set_q(r, c, d.kind);
        self.t.set_d(r, c, d.active);
        if !d.action.is_empty() {
            self.set_cell(r, c + 2, if d.forcage { 56 } else { 50 }, Some(&d.action));
            self.t.set_q(r, c + 1, 10);
        }
        if !d.recep.is_empty() {
            self.t.set_q(r + 1, c, 23);
            self.set_cell(r + 1, c + 2, 26, Some(&d.recep));
        }
        if d.simple {
            self.t.set_q(r + 1, c, 23);
        }
        if d.puits {
            self.t.set_q(r + 1, c, 28);
        }
        if (1..=18).contains(&self.t.q(r - 1, c)) {
            let v = ops::arc_code(&self.t, r - 1, c);
            self.t.set_q(r - 1, c, v);
        }
    }

    fn transition(&mut self) {
        // TransitionClick 0x48d310: Form3
        self.push();
        let (r, c) = self.top_left();
        let q = self.t.q(r, c);
        let kind = if matches!(q, 23 | 27 | 28) { q } else { 23 };
        let text = if self.t.q(r, c + 2) == 26 { self.t.t(r, c + 2).to_string() } else { String::new() };
        let cur = text.chars().count();
        self.open_dlg(Dlg::Transition { r, c, kind, text, cur });
    }

    fn form5(&mut self, mode: F5) {
        // ActionSupClick 0x491588 / BitBtn12Click 0x48e74c
        self.push();
        let (r, c) = self.top_left();
        let want = if mode == F5::Action { 50 } else { 26 };
        let text = if self.t.q(r, c) == want { self.t.t(r, c).to_string() } else { String::new() };
        let cur = text.chars().count();
        self.open_dlg(Dlg::Form5 { mode, r, c, text, cur });
    }

    fn condition(&mut self) {
        // ActionCondClick 0x490bb8: Form4
        self.push();
        let (r, c) = self.top_left();
        let text = if self.t.q(r, c) == 53 { self.t.t(r, c).to_string() } else { String::new() };
        let cur = text.chars().count();
        self.open_dlg(Dlg::Condition { r, c, text, cur });
    }

    fn input(&mut self, purpose: InputFor) {
        self.push();
        let (r, c) = self.top_left();
        let (q, prompt, max) = match purpose {
            InputFor::Boite => (22, "Texte :", 150),
            InputFor::Bulle => (62, "Texte :", 30),
            InputFor::HorsCase => (59, "Texte :", 30),
            InputFor::Sommateur => (55, "_ (souligné),+ (plus),- (moins) à : 12h, 9h , 6h, 3h", 4),
        };
        let text = if self.t.q(r, c) == q { self.t.t(r, c).to_string() } else { String::new() };
        self.open_dlg(Dlg::Input { purpose, r, c, prompt, text, max });
    }

    fn apply_input(&mut self, purpose: InputFor, r: i32, c: i32, text: String) {
        match purpose {
            InputFor::Boite => self.set_cell(r, c, 22, Some(&text)),
            InputFor::HorsCase => self.set_cell(r, c, 59, Some(&clip(&text, 30))),
            InputFor::Bulle => {
                let s = clip(&text, 30);
                self.t.set_t(r, c, &s);
                if !s.is_empty() {
                    self.t.set_q(r, c, 62);
                }
            }
            InputFor::Sommateur => {
                let s = clip(&format!("{text}_____"), 4);
                self.set_cell(r, c, 55, Some(&s));
            }
        }
    }

    fn single_code(&mut self, q: u8) {
        self.push();
        let (r, c) = self.top_left();
        self.t.set_q(r, c, q);
    }

    fn move_block(&mut self, dr: i32, dc: i32) {
        self.push();
        if let Some(ns) = ops::move_block(&mut self.t, self.sel, dr, dc) {
            self.sel = ns;
            self.anchor = (ns.top, ns.left);
        }
    }

    fn sketch(&mut self, which: &str) {
        let res = match which {
            "1" => ops::sketch_one_step(&mut self.t, self.sel),
            "aig" => {
                self.push();
                ops::sketch_aiguillage(&mut self.t, self.sel)
            }
            "par" => {
                self.push();
                ops::sketch_parallelisme(&mut self.t, self.sel)
            }
            _ => Err(()),
        };
        match res {
            Ok(s) => {
                self.sel = Sel::cell(s.top, s.left);
                self.anchor = (s.top, s.left);
            }
            Err(_) => self.message("Pas la place...."),
        }
    }

    fn apply_count(&mut self, purpose: CountFor, n: i32) {
        self.push();
        let res = match purpose {
            CountFor::NEtapes => {
                let mut s = self.sel;
                let mut ok = Ok(());
                for _ in 0..n {
                    match ops::sketch_one_step(&mut self.t, s) {
                        Ok(ns) => s = ns,
                        Err(e) => {
                            ok = Err(e);
                            break;
                        }
                    }
                }
                ok.map(|_| s)
            }
            CountFor::Boucle => ops::sketch_boucle(&mut self.t, self.sel, n as u32),
        };
        match res {
            Ok(s) => {
                self.sel = Sel::cell(s.top, s.left);
                self.anchor = (s.top, s.left);
            }
            Err(_) => self.message("Pas la place...."),
        }
    }

    // ------------------------------------------------------------------ UI

    fn menu(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu")
            .exact_height(MENU_H)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(1.0, 0.0)))
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.spacing_mut().button_padding = Vec2::new(6.0, 1.0);
                    top_menu(ui, "Fichier", |ui| {
                        ui.set_min_width(345.0);
                        if menu_item(ui, "Nouveau") {
                            ui.close_menu();
                            self.ask_then(After::New);
                        }
                        if menu_item(ui, "Sauvegarder sous...") {
                            ui.close_menu();
                            self.save_as();
                        }
                        if menu_item(ui, "Ouvrir ( ancien format : *.arh )...") {
                            ui.close_menu();
                            self.ask_then(After::OpenArh);
                        }
                        if menu_item(ui, "Ouvrir...") {
                            ui.close_menu();
                            self.ask_then(After::OpenG7t);
                        }
                        if menu_item(ui, "Modifier l'image avec MsPaint (N et B en .Bmp )") {
                            ui.close_menu();
                            self.export("mspaint");
                        }
                        if menu_item(ui, "Sauver l'image en N et B  .Jpg ( Bitmap 2000x2000)") {
                            ui.close_menu();
                            self.message(
                                "Attention la taille du bitmap de sortie est limitée à 2000x2000 : Ajuster la hauteur des caractères",
                            );
                            self.pending_jpg = true;
                        }
                        if menu_item(ui, "Sauver l'image en .EMF (Word....)") {
                            ui.close_menu();
                            self.export("emf");
                        }
                        if menu_item(ui, "Insérer un .EMF dans le Presse -Papier") {
                            ui.close_menu();
                            self.export("emfclip");
                        }
                        if menu_item(ui, "Insérer un .BMP dans le Presse -Papier") {
                            ui.close_menu();
                            self.export("bmpclip");
                        }
                        if menu_item(ui, "Sauver l'image en .SVG  (Inskape, Firefox...)") {
                            ui.close_menu();
                            self.export_svg(ui.ctx());
                        }
                        if menu_item(ui, "Quitter") {
                            ui.close_menu();
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    top_menu(ui, "Préférences", |ui| {
                        ui.set_min_width(320.0);
                        if check_item(ui, self.prefs.align_actions, "Aligner les actions sur la grille") {
                            self.prefs.align_actions = !self.prefs.align_actions;
                            ui.close_menu();
                        }
                        if check_item(ui, self.prefs.triangle_arrows, "Pointes de Flèche triangulaires") {
                            self.prefs.triangle_arrows = !self.prefs.triangle_arrows;
                            ui.close_menu();
                        }
                        if check_item(ui, false, "Fonte (Attention à la taille du bitmap de sortie)") {
                            ui.close_menu();
                            let f = self.font.clone();
                            self.open_dlg(Dlg::Font(f));
                        }
                        if check_item(ui, self.prefs.indent_recep, "Indenter les receptivités") {
                            self.prefs.indent_recep = !self.prefs.indent_recep;
                            ui.close_menu();
                        }
                    });
                    top_menu(ui, "Esquisse", |ui| {
                        ui.set_min_width(175.0);
                        if menu_item(ui, "1 étape") {
                            ui.close_menu();
                            self.sketch("1");
                        }
                        if menu_item(ui, "n étapes") {
                            ui.close_menu();
                            self.open_dlg(Dlg::Count { purpose: CountFor::NEtapes, text: "2".into() });
                        }
                        if menu_item(ui, "Aiguillage") {
                            ui.close_menu();
                            self.sketch("aig");
                        }
                        if menu_item(ui, "Paralèllisme") {
                            ui.close_menu();
                            self.sketch("par");
                        }
                        if menu_item(ui, "Boucle n étapes") {
                            ui.close_menu();
                            self.open_dlg(Dlg::Count { purpose: CountFor::Boucle, text: "2".into() });
                        }
                    });
                    if top_item(ui, "A propos") {
                        self.open_dlg(Dlg::About);
                    }
                });
            });
    }

    fn main_ui(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        let o = full.min;
        let wd = full.width();
        // Panel3: the hint line
        let p3 = at(o, 0.0, 0.0, wd, PANEL3_H);
        ui.painter().rect_filled(p3, 0.0, w::BTN_FACE);
        // raised top edge two rows down, as on the pictures
        ui.painter().line_segment(
            [Pos2::new(p3.left(), p3.top() + 2.5), Pos2::new(p3.right(), p3.top() + 2.5)],
            Stroke::new(1.0, Color32::WHITE),
        );
        crate::gdi_text::paint_on(
            ui.painter(),
            p3.center() + Vec2::new(0.0, 1.0),
            egui::Align2::CENTER_CENTER,
            &TFont::ui(11),
            "Un double click sur les cases non-vides permet de les modifier",
            Color32::BLACK,
            Some(w::BTN_FACE),
        );
        // Panel1 (left)
        // Panel1 starts below the dark line that runs along the grid's top border
        let p1 = Rect::from_min_max(o + Vec2::new(0.0, PANEL3_H + 1.0), Pos2::new(o.x + LEFT_W, full.max.y));
        w::panel(ui, p1);
        self.palette(ui, p1.min);
        // grid / Résultat area
        let a = Rect::from_min_max(Pos2::new(o.x + LEFT_W, o.y + PANEL3_H), full.max);
        {
            let p = ui.painter();
            p.rect_filled(a, 0.0, if self.resultat { w::BTN_FACE } else { CREAM });
            let s1 = Stroke::new(1.0, Color32::from_rgb(160, 160, 160));
            let s2 = Stroke::new(1.0, Color32::from_rgb(171, 173, 179));
            p.line_segment([a.left_top() + Vec2::new(0.0, 0.5), a.right_top() + Vec2::new(0.0, 0.5)], s1);
            p.line_segment([a.left_top() + Vec2::new(0.5, 0.0), a.left_bottom() + Vec2::new(0.5, 0.0)], s1);
            p.line_segment([a.left_top() + Vec2::new(1.0, 1.5), a.right_top() + Vec2::new(0.0, 1.5)], s2);
            p.line_segment([a.left_top() + Vec2::new(1.5, 1.0), a.left_bottom() + Vec2::new(1.5, 0.0)], s2);
            let s3 = Stroke::new(1.0, Color32::WHITE);
            p.line_segment([a.left_top() + Vec2::new(2.0, 2.5), a.right_top() + Vec2::new(0.0, 2.5)], s3);
            p.line_segment([a.left_top() + Vec2::new(2.5, 2.0), a.left_bottom() + Vec2::new(2.5, 0.0)], s3);
            // the same dark line runs along the top of the left panel
            p.line_segment([Pos2::new(o.x, a.top() + 0.5), Pos2::new(a.left(), a.top() + 0.5)], s1);
        }
        let inner = Rect::from_min_max(a.min + Vec2::new(3.0, 3.0), a.max);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner);
            if self.resultat {
                self.result_view(ui);
            } else {
                self.grid(ui);
            }
        });
    }

    fn palette(&mut self, ui: &mut egui::Ui, p1: Pos2) {
        let font_h = 11.0;
        let res_caption = if self.resultat { "Edition" } else { "Résultat" };
        if w::button(ui, at(p1, 0.0, 0.0, 113.0, 33.0), res_caption, w::CL_RED, self.coller.is_none(), font_h).clicked() {
            self.resultat = !self.resultat;
        }
        let o = p1 + Vec2::new(0.0, 32.0); // Panel2
        let p2 = at(o, 0.0, 0.0, 113.0, 561.0);
        w::panel(ui, p2);
        let en = !self.resultat && self.coller.is_none();
        let b = |ui: &mut egui::Ui, x: f32, y: f32, wd: f32, h: f32, s: &str, col: Color32, fh: f32, e: bool| {
            w::button(ui, at(o, x, y, wd, h), s, col, e, fh).clicked()
        };
        let g = |ui: &mut egui::Ui, x: f32, y: f32, wd: f32, gl: Glyph, e: bool| {
            w::glyph_button(ui, at(o, x, y, wd, 25.0), gl, e).clicked()
        };
        if b(ui, 0.0, 0.0, 57.0, 25.0, "+", w::CL_RED, 19.0, en) {
            self.font.px = (self.font.px + 1).min(50);
        }
        if b(ui, 56.0, 0.0, 57.0, 25.0, "-", w::CL_RED, 19.0, en) {
            self.font.px = (self.font.px - 1).max(8);
        }
        w::label(ui, o + Vec2::new(0.0, 24.0), &self.label1, w::CL_RED, false);
        w::label(ui, o + Vec2::new(3.0, 40.0), &self.label2, w::CL_RED, false);
        // red arrows: move the selected block
        if g(ui, 48.0, 56.0, 25.0, Glyph::RedUp, en) {
            self.move_block(-1, 0);
        }
        if g(ui, 16.0, 80.0, 25.0, Glyph::RedLeft, en) {
            self.move_block(0, -1);
        }
        if g(ui, 80.0, 80.0, 25.0, Glyph::RedRight, en) {
            self.move_block(0, 1);
        }
        if g(ui, 48.0, 96.0, 25.0, Glyph::RedDown, en) {
            self.move_block(1, 0);
        }
        if b(ui, 0.0, 128.0, 73.0, 25.0, "Copier/Coller", w::CL_RED, font_h, en) {
            self.coller = Some((self.t.clone(), self.sel));
            self.label1 = "Cliquez une cellule".into();
        }
        if b(ui, 72.0, 128.0, 41.0, 25.0, "Effacer", w::CL_RED, font_h, en) {
            self.push();
            ops::effacer(&mut self.t, self.sel);
        }
        let nu = self.undo.n_undo();
        let nr = self.undo.n_redo();
        if b(ui, 0.0, 152.0, 57.0, 25.0, &format!("Défaire {nu}"), w::CL_RED, font_h, en && nu > 0) {
            self.undo.undo(&mut self.t);
            self.modified = true;
        }
        if b(ui, 56.0, 152.0, 57.0, 25.0, &format!("Refaire {nr}"), w::CL_RED, font_h, en && nr > 0) {
            self.undo.redo(&mut self.t);
            self.modified = true;
        }
        if b(ui, 0.0, 192.0, 113.0, 33.0, "Etape complète", w::CL_GREEN, font_h, en) {
            self.etape_complete();
        }
        if b(ui, 0.0, 224.0, 113.0, 25.0, "Action supplémentaire", w::CL_GREEN, font_h, en) {
            self.form5(F5::Action);
        }
        if b(ui, 0.0, 248.0, 113.0, 25.0, "Condition d'action ", w::CL_GREEN, font_h, en) {
            self.condition();
        }
        if b(ui, 0.0, 272.0, 57.0, 25.0, "Transition", w::CL_GREEN, font_h, en) {
            self.transition();
        }
        if b(ui, 0.0, 296.0, 41.0, 25.0, "//", w::CL_GREEN, font_h, en) {
            self.push();
            ops::parallel_bar(&mut self.t, self.sel);
        }
        if b(ui, 0.0, 320.0, 65.0, 25.0, "Croisement", w::CL_TEAL, font_h, en) {
            self.single_code(60);
        }
        // green arrows: arrow heads on links
        if g(ui, 72.0, 272.0, 25.0, Glyph::GreenUp, en) {
            self.single_code(29);
        }
        if g(ui, 56.0, 296.0, 25.0, Glyph::GreenLeft, en) {
            self.single_code(30);
        }
        if g(ui, 88.0, 296.0, 25.0, Glyph::GreenRight, en) {
            self.single_code(58);
        }
        if g(ui, 72.0, 320.0, 25.0, Glyph::GreenDown, en) {
            self.single_code(57);
        }
        if b(ui, 0.0, 352.0, 113.0, 25.0, "Arc", w::CL_TEAL, font_h, en) {
            self.push();
            ops::arc(&mut self.t, self.sel);
        }
        if b(ui, 0.0, 384.0, 57.0, 25.0, "Boite", w::CL_BLUE, font_h, en) {
            self.input(InputFor::Boite);
        }
        if b(ui, 56.0, 384.0, 57.0, 25.0, "Texte", w::CL_BLUE, font_h, en) {
            self.form5(F5::Texte);
        }
        if b(ui, 0.0, 408.0, 113.0, 25.0, "Sommateur", w::CL_BLUE, font_h, en) {
            self.input(InputFor::Sommateur);
        }
        if b(ui, 0.0, 440.0, 113.0, 25.0, "Texte hors case", w::CL_PURPLE, font_h, en) {
            self.input(InputFor::HorsCase);
        }
        if b(ui, -8.0, 464.0, 81.0, 25.0, "Cadre", w::CL_PURPLE, font_h, en) {
            self.push();
            if !ops::cadre(&mut self.t, self.sel) {
                self.message("Sélection trop petite : au moins 3 x 3 !");
            }
        }
        if g(ui, 80.0, 464.0, 39.0, Glyph::DoubleArrow, en) && self.sel.single() {
            self.single_code(61);
        }
        if b(ui, -8.0, 504.0, 65.0, 25.0, "Bulle", w::CL_MAROON, font_h, en) {
            self.input(InputFor::Bulle);
        }
        if b(ui, 64.0, 504.0, 49.0, 25.0, "Masse", w::CL_MAROON, font_h, en) {
            self.single_code(63);
        }
    }

    fn grid(&mut self, ui: &mut egui::Ui) {
        let font = self.grid_font();
        let ctx = ui.ctx().clone();
        let lay = {
            let mut m = EguiCanvas::new(&ctx, None, Pos2::ZERO, font.clone());
            render::compute_layout(&self.t, &mut m)
        };
        let size = Vec2::new(lay.total_w() as f32, lay.total_h() as f32);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
            let origin = rect.min;
            // selection with the mouse (goRangeSelect)
            let hit = |p: Pos2| -> Option<(i32, i32)> {
                let x = (p.x - origin.x).floor() as i32;
                let y = (p.y - origin.y).floor() as i32;
                lay.hit(x, y)
            };
            if resp.is_pointer_button_down_on() {
                if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                    let pressed = ui.input(|i| i.pointer.primary_pressed());
                    if pressed {
                        if let Some((r, c)) = hit(p) {
                            self.anchor = (r, c);
                            self.sel = Sel::cell(r, c);
                            self.dragging = true;
                        }
                    } else if self.dragging {
                        if let Some((r, c)) = hit(clamp_pos(p, rect)) {
                            self.sel = range(self.anchor, (r, c));
                        }
                    }
                }
            } else {
                self.dragging = false;
            }
            // selecting near the edge makes the sheet grow, so there is always room further on
            // (the original grid stopped at 49 x 39)
            self.t.ensure(self.sel.bottom, self.sel.right);
            if resp.clicked() {
                self.grid_click();
            }
            if resp.double_clicked() {
                self.grid_dblclick();
            }
            self.paint_grid(ui, &lay, origin, font.clone());
        });
    }

    fn paint_grid(&self, ui: &egui::Ui, lay: &Layout, origin: Pos2, font: TFont) {
        let painter = ui.painter().clone();
        let clip = painter.clip_rect();
        let tw = lay.total_w() as f32;
        let th = lay.total_h() as f32;
        let sel_col = if self.coller.is_some() { RED } else { GREEN };
        // grid lines (black for the zero-size fixed row/column)
        for c in 0..lay.ncols() {
            let x = origin.x + (lay.colx[c] + lay.colw[c]) as f32 + 0.5;
            let col = if c == 0 { Color32::BLACK } else { GRID_LINE };
            painter.line_segment([Pos2::new(x, origin.y), Pos2::new(x, origin.y + th)], Stroke::new(1.0, col));
        }
        for r in 0..lay.nrows() {
            let y = origin.y + (lay.rowy[r] + lay.rowh[r]) as f32 + 0.5;
            let col = if r == 0 { Color32::BLACK } else { GRID_LINE };
            painter.line_segment([Pos2::new(origin.x, y), Pos2::new(origin.x + tw, y)], Stroke::new(1.0, col));
        }
        let mut cv = EguiCanvas::new(ui.ctx(), Some(painter.clone()), origin, font);
        let visible = |r: i32, c: i32| -> bool {
            let (l, t, rr, b) = lay.rect(r, c);
            let cr = Rect::from_min_max(
                origin + Vec2::new(l as f32 - 30.0, t as f32 - 30.0),
                origin + Vec2::new(rr as f32 + 30.0, b as f32 + 30.0),
            );
            cr.intersects(clip)
        };
        // backgrounds first, then the drawings (they reach 1 px into the neighbours)
        for r in 1..lay.nrows() as i32 {
            for c in 1..lay.ncols() as i32 {
                if !visible(r, c) {
                    continue;
                }
                let bg = if self.sel.contains(r, c) { sel_col } else { WHITE };
                let (l, t, rr, b) = lay.rect(r, c);
                painter.rect_filled(
                    Rect::from_min_max(origin + Vec2::new(l as f32, t as f32), origin + Vec2::new(rr as f32, b as f32)),
                    0.0,
                    crate::canvas_egui::rgb(bg),
                );
            }
        }
        for r in 1..lay.nrows() as i32 {
            for c in 1..lay.ncols() as i32 {
                if !visible(r, c) || self.t.q(r, c) == RIEN {
                    continue;
                }
                let bg = if self.sel.contains(r, c) { sel_col } else { WHITE };
                render::draw_cell(&mut cv, &self.t, lay, &self.prefs, r, c, bg, true);
            }
        }
        // focus rectangle (dotted) on the current cell
        let (fr, fc) = self.anchor;
        if (1..lay.nrows() as i32).contains(&fr) && (1..lay.ncols() as i32).contains(&fc) {
            let (l, t, rr, b) = lay.rect(fr, fc);
            let rect = Rect::from_min_max(
                origin + Vec2::new(l as f32 + 0.5, t as f32 + 0.5),
                origin + Vec2::new(rr as f32 - 0.5, b as f32 - 0.5),
            );
            dotted_rect(&painter, rect);
        }
    }

    fn result_view(&mut self, ui: &mut egui::Ui) {
        // BitBtn3Click 0x49145c: Image1 (1500 x 1500) inside ScrollBox1, white picture
        let font = self.grid_font();
        // a bigger drawing than the original's sheet gets a bigger picture
        let (pw, ph) = {
            let mut m = EguiCanvas::new(ui.ctx(), None, Pos2::ZERO, font.clone());
            let lay = render::compute_layout(&self.t, &mut m);
            let (w, h) = render::picture_size(&self.t, &lay);
            (w.max(1500), h.max(1500))
        };
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pw as f32, ph as f32), Sense::hover());
            let painter = ui.painter().clone();
            let mut cv = EguiCanvas::new(ui.ctx(), Some(painter), rect.min, font);
            render::draw_picture(&mut cv, &self.t, &self.prefs, pw, ph);
        });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.dlg.is_some() || self.resultat || ctx.wants_keyboard_input() {
            return;
        }
        let (dr, dc, shift) = ctx.input(|i| {
            let mut d = (0, 0);
            if i.key_pressed(egui::Key::ArrowUp) {
                d.0 -= 1;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                d.0 += 1;
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                d.1 -= 1;
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                d.1 += 1;
            }
            (d.0, d.1, i.modifiers.shift)
        });
        if dr == 0 && dc == 0 {
            return;
        }
        if shift {
            let far = if self.sel.top == self.anchor.0 { self.sel.bottom } else { self.sel.top };
            let farc = if self.sel.left == self.anchor.1 { self.sel.right } else { self.sel.left };
            let nr = (far + dr).max(1);
            let nc = (farc + dc).max(1);
            self.sel = range(self.anchor, (nr, nc));
        } else {
            let nr = (self.anchor.0 + dr).max(1);
            let nc = (self.anchor.1 + dc).max(1);
            self.anchor = (nr, nc);
            self.sel = Sel::cell(nr, nc);
        }
        // going towards the edge makes the sheet grow (the original's stopped at 49 x 39)
        self.t.ensure(self.sel.bottom, self.sel.right);
        self.grid_click();
    }

    // ------------------------------------------------------------------ dialogs

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.dlg.take() else { return };
        // modal: nothing behind the dialog reacts
        egui::Area::new(egui::Id::new("modal-blocker"))
            .order(Order::Middle)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                ui.allocate_rect(ctx.screen_rect(), Sense::click_and_drag());
            });
        let (title, cw, ch) = match &win.dlg {
            Dlg::Etape(_) => ("Etape".to_string(), 360.0, 436.0),
            Dlg::Transition { .. } => ("Transition".into(), 242.0, 281.0),
            Dlg::Form5 { mode: F5::Action, .. } => ("Action".into(), 397.0, 253.0),
            Dlg::Form5 { mode: F5::Texte, .. } => ("Texte".into(), 397.0, 253.0),
            Dlg::Condition { .. } => ("Condition".into(), 201.0, 91.0),
            Dlg::Input { prompt, .. } => {
                let wd = crate::gdi_text::measure(ctx, &TFont::ui(11), prompt).x;
                (String::new(), (wd + 24.0).max(260.0), 110.0)
            }
            Dlg::Count { .. } => ("Grafcet".into(), 173.0, 85.0),
            Dlg::Font(_) => ("Police".into(), 300.0, 150.0),
            // widened from the original's 152 px so the project's link fits (person's request)
            Dlg::About => {
                let lw = crate::gdi_text::measure(ctx, &TFont::ui(11), GITHUB_LABEL).x;
                ("A propos".into(), (lw + 34.0).max(152.0), 164.0)
            }
            Dlg::SaveAsk(_) => ("Confirmation".into(), 280.0, 100.0),
            Dlg::Message(m) => {
                let wd = crate::gdi_text::measure(ctx, &TFont::ui(11), m).x;
                ("Grafcet".into(), (wd + 40.0).clamp(160.0, 760.0), 96.0)
            }
        };
        let screen = ctx.screen_rect();
        let full = Vec2::new(cw + 2.0, ch + 32.0);
        let pos = *win.pos.get_or_insert_with(|| (screen.center() - full / 2.0).max(Pos2::ZERO));
        let mut close = false;
        let mut done = false;
        let mut new_pos = pos;
        egui::Area::new(egui::Id::new("dialog"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let outer = Rect::from_min_size(pos, full);
                ui.allocate_exact_size(full, Sense::hover());
                {
                    let p = ui.painter();
                    let shadow = egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 6.0),
                        blur: 18.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(60),
                    };
                    p.add(shadow.as_shape(outer, 6.0));
                    p.rect(outer, 6.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(150, 150, 150)));
                    let body = Rect::from_min_size(pos + Vec2::new(1.0, 31.0), Vec2::new(cw, ch));
                    p.rect_filled(body, egui::Rounding { nw: 0.0, ne: 0.0, sw: 5.0, se: 5.0 }, Color32::from_rgb(240, 240, 240));
                    crate::gdi_text::paint_on(
                        p,
                        pos + Vec2::new(10.0, 16.0),
                        egui::Align2::LEFT_CENTER,
                        &TFont::menu(),
                        &title,
                        Color32::BLACK,
                        Some(Color32::WHITE),
                    );
                }
                // title bar drag + close box
                let tb = Rect::from_min_size(pos, Vec2::new(full.x - 46.0, 31.0));
                let tr = ui.interact(tb, egui::Id::new("dlg-title"), Sense::drag());
                if tr.dragged() {
                    new_pos = pos + tr.drag_delta();
                }
                let xb = Rect::from_min_size(pos + Vec2::new(full.x - 46.0, 0.0), Vec2::new(46.0, 31.0));
                let xr = ui.interact(xb, egui::Id::new("dlg-close"), Sense::click());
                if xr.hovered() {
                    ui.painter().rect_filled(xb, egui::Rounding { ne: 6.0, ..Default::default() }, Color32::from_rgb(196, 43, 28));
                }
                let xc = if xr.hovered() { Color32::WHITE } else { Color32::BLACK };
                let c = xb.center();
                ui.painter().line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], Stroke::new(1.0, xc));
                ui.painter().line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, -5.0)], Stroke::new(1.0, xc));
                if xr.clicked() {
                    close = true;
                }
                let o = pos + Vec2::new(1.0, 31.0);
                done = self.dialog_body(ui, o, cw, &mut win.dlg);
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        win.pos = Some(new_pos);
        if self.cancel_dialog || (close && !done) {
            // closed without validating (any dialog the buttons opened stays)
            self.cancel_dialog = false;
            return;
        }
        if done {
            self.finish(win.dlg);
        } else if self.dlg.is_none() {
            self.dlg = Some(win);
        }
    }

    /// Draw one dialog's controls; returns true when it was validated.
    fn dialog_body(&mut self, ui: &mut egui::Ui, o: Pos2, cw: f32, d: &mut Dlg) -> bool {
        let fh = 11.0;
        let blk = Color32::BLACK;
        let lbl = |ui: &egui::Ui, x: f32, y: f32, s: &str| w::label(ui, o + Vec2::new(x, y), s, blk, false);
        let bold = |ui: &egui::Ui, x: f32, y: f32, s: &str| w::label(ui, o + Vec2::new(x, y), s, blk, true);
        match d {
            Dlg::Etape(e) => {
                bold(ui, 16.0, 8.0, "Numero ?");
                w::edit(ui, at(o, 16.0, 32.0, 49.0, 21.0), &mut e.num, egui::Id::new("e-num"));
                w::checkbox(ui, at(o, 16.0, 64.0, 57.0, 17.0), &mut e.active, "Active");
                let pr = at(o, 96.0, 8.0, 257.0, 89.0);
                w::panel(ui, pr);
                let po = pr.min;
                for (x, y, wd, k, s) in [
                    (16.0, 8.0, 81.0, 22u8, "Etape simple"),
                    (16.0, 32.0, 65.0, 24, "Initiale"),
                    (152.0, 8.0, 65.0, 25, "Macro"),
                    (152.0, 56.0, 89.0, 52, "Encapsulante"),
                    (16.0, 56.0, 121.0, 54, "Encapsulante initiale"),
                ] {
                    if w::radio(ui, at(po, x, y, wd + 10.0, 17.0), e.kind == k, s) {
                        e.kind = k;
                    }
                }
                bold(ui, 16.0, 88.0, "Action ?");
                lbl(ui, 16.0, 112.0, "Dans le cas de plusieurs actions, les séparer  par  :");
                lbl(ui, 16.0, 144.0, "Action  à la désactivation : 1er caractère   =   ");
                lbl(ui, 16.0, 176.0, "Action à l'activation          : 1er caractère   =     ");
                lbl(ui, 16.0, 208.0, "Action  sur événement     : 1er caractère   = ");
                lbl(ui, 16.0, 224.0, "puis placer un texte au dessus de l'action");
                let aid = egui::Id::new("e-action");
                for (y, ch) in [(104.0, '|'), (136.0, '_'), (168.0, '¯'), (200.0, '@')] {
                    if w::button(ui, at(o, 272.0, y, 33.0, 25.0), &ch.to_string(), blk, true, fh).clicked() {
                        w::insert_at(ui.ctx(), aid, &mut e.action, e.action_cur, ch);
                        e.action_cur += 1;
                    }
                }
                if let Some(c) = w::edit(ui, at(o, 16.0, 248.0, 193.0, 21.0), &mut e.action, aid) {
                    e.action_cur = c;
                }
                w::checkbox(ui, at(o, 272.0, 242.0, 73.0, 17.0), &mut e.forcage, "Forçage");
                bold(ui, 16.0, 280.0, "Transition ?");
                lbl(ui, 16.0, 304.0, "Front descendant");
                lbl(ui, 16.0, 336.0, "Front montant");
                lbl(ui, 16.0, 368.0, "Pour une réceptivité toujours vraie : placer 1");
                let rid = egui::Id::new("e-recep");
                for (y, ch) in [(296.0, '_'), (336.0, '¯')] {
                    if w::button(ui, at(o, 128.0, y, 33.0, 25.0), &ch.to_string(), blk, true, fh).clicked() {
                        w::insert_at(ui.ctx(), rid, &mut e.recep, e.recep_cur, ch);
                        e.recep_cur += 1;
                    }
                }
                if let Some(c) = w::edit(ui, at(o, 16.0, 392.0, 193.0, 21.0), &mut e.recep, rid) {
                    e.recep_cur = c;
                }
                let pt = at(o, 248.0, 288.0, 81.0, 57.0);
                w::panel(ui, pt);
                if w::radio(ui, at(pt.min, 16.0, 8.0, 57.0, 17.0), e.simple, "Simple") {
                    e.simple = true;
                    e.puits = false;
                }
                if w::radio(ui, at(pt.min, 16.0, 32.0, 57.0, 17.0), e.puits, "Puits") {
                    e.puits = true;
                    e.simple = false;
                }
                w::button(ui, at(o, 248.0, 360.0, 81.0, 49.0), "Valider", blk, true, fh).clicked()
            }
            Dlg::Transition { kind, text, cur, .. } => {
                for (y, k, s) in [(16.0, 23u8, "Transition simple"), (40.0, 28, "Puits"), (64.0, 27, "Source")] {
                    if w::radio(ui, at(o, 8.0, y, 113.0, 17.0), *kind == k, s) {
                        *kind = k;
                    }
                }
                bold(ui, 8.0, 96.0, "Condition ? ");
                lbl(ui, 8.0, 128.0, "Front descendant");
                lbl(ui, 8.0, 160.0, "Front montant");
                lbl(ui, 9.0, 180.0, "Pour une réceptivité toujours vraie : placer 1");
                let id = egui::Id::new("t-edit");
                for (y, ch) in [(120.0, '_'), (152.0, '¯')] {
                    if w::button(ui, at(o, 112.0, y, 33.0, 25.0), &ch.to_string(), blk, true, fh).clicked() {
                        w::insert_at(ui.ctx(), id, text, *cur, ch);
                        *cur += 1;
                    }
                }
                if let Some(c) = w::edit(ui, at(o, 8.0, 200.0, 209.0, 21.0), text, id) {
                    *cur = c;
                }
                w::button(ui, at(o, 80.0, 248.0, 83.0, 25.0), "Valider", blk, true, fh).clicked()
            }
            Dlg::Form5 { mode, text, cur, .. } => {
                let id = egui::Id::new("f5-edit");
                let buttons: &[(f32, char)] = if *mode == F5::Action {
                    let pr = at(o, 0.0, 0.0, 353.0, 193.0);
                    w::panel(ui, pr);
                    let po = pr.min;
                    for (x, y, s) in [
                        (2.0, 28.0, "Dans le cas de plusieurs actions, les séparer  par  :"),
                        (2.0, 52.0, "Action  à la désactivation : 1er caractère   =   "),
                        (1.0, 84.0, "Action à l'activation          : 1er caractère   =     "),
                        (1.0, 108.0, "Action  sur événement     : 1er caractère   = "),
                        (1.0, 124.0, "puis placer un texte au dessus de l'action"),
                        (1.0, 148.0, "Action au franchissement : 1er caractère ="),
                        (2.0, 164.0, "l'action doit être placée 2 case à droite  et une en dessous de la transition"),
                    ] {
                        w::label(ui, po + Vec2::new(x, y), s, blk, false);
                    }
                    &[(16.0, '|'), (48.0, '_'), (80.0, '¯'), (112.0, '@'), (152.0, '\\')]
                } else {
                    lbl(ui, 73.0, 104.0, "_ = Flèche bas , ¯ = Flèche haut");
                    &[(48.0, '_'), (80.0, '¯')]
                };
                for &(y, ch) in buttons {
                    if w::button(ui, at(o, 360.0, y, 33.0, 25.0), &ch.to_string(), blk, true, fh).clicked() {
                        w::insert_at(ui.ctx(), id, text, *cur, ch);
                        *cur += 1;
                    }
                }
                if let Some(c) = w::edit(ui, at(o, 8.0, 200.0, 353.0, 21.0), text, id) {
                    *cur = c;
                }
                w::button(ui, at(o, 144.0, 224.0, 75.0, 25.0), "Valider", blk, true, fh).clicked()
            }
            Dlg::Condition { text, cur, .. } => {
                let id = egui::Id::new("f4-edit");
                if w::button(ui, at(o, 8.0, 8.0, 33.0, 25.0), "|", blk, true, fh).clicked() {
                    w::insert_at(ui.ctx(), id, text, *cur, '|');
                    *cur += 1;
                }
                lbl(ui, 48.0, 16.0, "en premier caractère non-blanc");
                if let Some(c) = w::edit(ui, at(o, 8.0, 40.0, 185.0, 21.0), text, id) {
                    *cur = c;
                }
                w::button(ui, at(o, 72.0, 64.0, 65.0, 25.0), "Valider", blk, true, fh).clicked()
            }
            Dlg::Input { prompt, text, max, .. } => {
                lbl(ui, 8.0, 10.0, prompt);
                let id = egui::Id::new("iq-edit");
                w::edit(ui, at(o, 8.0, 32.0, cw - 16.0, 21.0), text, id);
                if text.chars().count() > *max {
                    *text = clip(text, *max);
                }
                let ok = w::button(ui, at(o, cw - 166.0, 72.0, 75.0, 25.0), "OK", blk, true, fh).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter));
                if w::button(ui, at(o, cw - 85.0, 72.0, 75.0, 25.0), "Annuler", blk, true, fh).clicked() {
                    self.cancel_dialog = true;
                }
                ok
            }
            Dlg::Count { text, .. } => {
                // the original SpinEdit allowed 2..10 with its arrows only; at the person's request
                // the number can also be typed and has no upper limit but COUNT_MAX
                lbl(ui, 16.0, 16.0, "Combien d'étapes ? :");
                let id = egui::Id::new("count-edit");
                if ui.memory(|m| m.focused().is_none()) {
                    ui.memory_mut(|m| m.request_focus(id));
                }
                w::edit(ui, at(o, 120.0, 8.0, 32.0, 22.0), text, id);
                text.retain(|c| c.is_ascii_digit());
                if text.len() > 3 {
                    text.truncate(3);
                }
                let n = count_value(text);
                let up = w::button(ui, at(o, 152.0, 9.0, 16.0, 10.0), "▲", blk, true, 7.0).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                let down = w::button(ui, at(o, 152.0, 19.0, 16.0, 10.0), "▼", blk, true, 7.0).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                if up {
                    *text = (n + 1).min(COUNT_MAX).to_string();
                }
                if down {
                    *text = (n - 1).max(2).to_string();
                }
                w::button(ui, at(o, 48.0, 48.0, 75.0, 25.0), "OK", blk, true, fh).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter))
            }
            Dlg::Font(f) => {
                lbl(ui, 12.0, 14.0, "Police :");
                let fams = self.fonts.families.clone();
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(at(o, 80.0, 8.0, 200.0, 24.0)), |ui| {
                    egui::ComboBox::from_id_salt("font-fam").width(190.0).selected_text(f.name.clone()).show_ui(ui, |ui| {
                        for fam in &fams {
                            ui.selectable_value(&mut f.name, fam.clone(), fam);
                        }
                    });
                });
                lbl(ui, 12.0, 48.0, "Hauteur (pixels) :");
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(at(o, 120.0, 44.0, 80.0, 24.0)), |ui| {
                    ui.add(egui::DragValue::new(&mut f.px).range(8..=50));
                });
                w::checkbox(ui, at(o, 12.0, 76.0, 100.0, 17.0), &mut f.bold, "Gras");
                let ok = w::button(ui, at(o, 128.0, 116.0, 75.0, 25.0), "OK", blk, true, fh).clicked();
                if w::button(ui, at(o, 212.0, 116.0, 75.0, 25.0), "Annuler", blk, true, fh).clicked() {
                    self.cancel_dialog = true;
                }
                ok
            }
            Dlg::About => {
                let pr = at(o, 8.0, 8.0, cw - 15.0, 125.0);
                w::panel(ui, pr);
                let ir = at(pr.min, 8.0, 8.0, 33.0, 33.0);
                ui.painter().rect(ir.shrink(3.0), 0.0, Color32::WHITE, Stroke::new(1.5, blk));
                crate::gdi_text::paint_on(ui.painter(), ir.center(), egui::Align2::CENTER_CENTER, &TFont::ui_bold(12), "00", blk, Some(Color32::WHITE));
                w::label(ui, pr.min + Vec2::new(48.0, 16.0), "Grafcet", blk, false);
                w::label(ui, pr.min + Vec2::new(8.0, 48.0), &format!("Version {}", env!("CARGO_PKG_VERSION")), blk, false);
                w::label(ui, pr.min + Vec2::new(8.0, 66.0), env!("GRAFCET_DATE"), blk, false);
                // link to the project's page (added at the person's request)
                let link_pos = pr.min + Vec2::new(8.0, 90.0);
                let size = crate::gdi_text::measure(ui.ctx(), &TFont::ui(11), GITHUB_LABEL);
                let link_rect = Rect::from_min_size(link_pos, size);
                let link = ui.interact(link_rect, egui::Id::new("about-github"), Sense::click());
                let link_col = if link.hovered() { Color32::from_rgb(0, 60, 200) } else { Color32::from_rgb(0, 102, 204) };
                crate::gdi_text::paint_on(ui.painter(), link_pos, egui::Align2::LEFT_TOP, &TFont::ui(11), GITHUB_LABEL, link_col, Some(w::BTN_FACE));
                ui.painter().line_segment(
                    [Pos2::new(link_rect.left(), link_rect.bottom() - 1.5), Pos2::new(link_rect.right(), link_rect.bottom() - 1.5)],
                    Stroke::new(1.0, link_col),
                );
                let link = link.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(GITHUB_URL);
                if link.clicked() {
                    open_url(GITHUB_URL);
                }
                w::button(ui, at(o, (cw - 75.0) / 2.0, 136.0, 75.0, 25.0), "OK", blk, true, fh).clicked()
            }
            Dlg::SaveAsk(after) => {
                let c = o + Vec2::new(28.0, 26.0);
                ui.painter().circle(c, 14.0, Color32::from_rgb(0, 95, 184), Stroke::NONE);
                crate::gdi_text::paint(ui.painter(), c, egui::Align2::CENTER_CENTER, &TFont::ui_bold(16), "?", Color32::WHITE);
                lbl(ui, 56.0, 20.0, "Sauver le fichier ?");
                let after = *after;
                if w::button(ui, at(o, 22.0, 66.0, 75.0, 25.0), "Oui", blk, true, fh).clicked() {
                    self.cancel_dialog = true;
                    if self.save_as() {
                        self.run_after(after);
                    }
                }
                if w::button(ui, at(o, 102.0, 66.0, 75.0, 25.0), "Non", blk, true, fh).clicked() {
                    self.cancel_dialog = true;
                    self.run_after(after);
                }
                if w::button(ui, at(o, 182.0, 66.0, 75.0, 25.0), "Annuler", blk, true, fh).clicked() {
                    self.cancel_dialog = true;
                }
                false
            }
            Dlg::Message(m) => {
                lbl(ui, 20.0, 22.0, m);
                w::button(ui, at(o, (cw - 75.0) / 2.0, 60.0, 75.0, 25.0), "OK", blk, true, fh).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter))
            }
        }
    }

    /// The dialog was validated: apply it.
    fn finish(&mut self, d: Dlg) {
        match d {
            Dlg::Etape(e) => self.apply_etape(e),
            Dlg::Transition { r, c, kind, text, .. } => {
                self.t.set_q(r, c, kind);
                if !text.is_empty() {
                    self.set_cell(r, c + 2, 26, Some(&text));
                }
            }
            Dlg::Form5 { mode, r, c, text, .. } => {
                let q = if mode == F5::Action { 50 } else { 26 };
                if !text.is_empty() {
                    self.set_cell(r, c, q, Some(&text));
                }
            }
            Dlg::Condition { r, c, text, .. } => {
                if !text.is_empty() {
                    self.set_cell(r, c, 53, Some(&text));
                }
            }
            Dlg::Input { purpose, r, c, text, .. } => self.apply_input(purpose, r, c, text),
            Dlg::Count { purpose, text } => self.apply_count(purpose, count_value(&text)),
            Dlg::Font(f) => self.font = f,
            Dlg::About | Dlg::SaveAsk(_) => {}
            Dlg::Message(_) => {
                if self.pending_jpg {
                    self.pending_jpg = false;
                    self.export("jpg");
                }
            }
        }
    }
}

/// Largest number of steps the "n étapes" / "Boucle n étapes" windows accept (3 digits).
const COUNT_MAX: i32 = 999;

/// The number typed in the step-count window: at least 2 (the original's minimum).
fn count_value(text: &str) -> i32 {
    text.parse::<i32>().unwrap_or(2).clamp(2, COUNT_MAX)
}

/// The project's page, shown in "A propos" (person's request).
const GITHUB_URL: &str = "https://github.com/Cissoubaka/grafcet";
const GITHUB_LABEL: &str = "github.com/Cissoubaka/grafcet";

/// Open a web page in the default browser.
fn open_url(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn range(a: (i32, i32), b: (i32, i32)) -> Sel {
    Sel { top: a.0.min(b.0), bottom: a.0.max(b.0), left: a.1.min(b.1), right: a.1.max(b.1) }
}

fn clamp_pos(p: Pos2, r: Rect) -> Pos2 {
    Pos2::new(p.x.clamp(r.min.x, r.max.x - 2.0), p.y.clamp(r.min.y, r.max.y - 2.0))
}

// Windows 11 menu colours, measured on reference/picture-5.png and picture-6.png
const MENU_BG: Color32 = Color32::from_rgb(249, 249, 249);
const MENU_HOVER: Color32 = Color32::from_rgb(240, 240, 240);

/// A menu entry whose text Windows draws (ClearType on the entry's colour), like the
/// original's menus: 22 px rows, text 28 px in, room for a check mark on the left.
fn menu_entry(ui: &mut egui::Ui, text: &str, checked: bool) -> egui::Response {
    let f = TFont::menu();
    let tw = crate::gdi_text::measure(ui.ctx(), &f, text).x;
    let w = (tw + 56.0).max(ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
    let bg = if resp.hovered() { MENU_HOVER } else { MENU_BG };
    let p = ui.painter();
    p.rect_filled(rect, 3.0, bg);
    if checked {
        let mark = TFont::new("Segoe UI Symbol", 12, false);
        crate::gdi_text::paint_on(p, Pos2::new(rect.left() + 14.0, rect.center().y), egui::Align2::CENTER_CENTER, &mark, "✓", Color32::BLACK, Some(bg));
    }
    crate::gdi_text::paint_on(p, Pos2::new(rect.left() + 28.0, rect.center().y), egui::Align2::LEFT_CENTER, &f, text, Color32::BLACK, Some(bg));
    resp
}

fn menu_item(ui: &mut egui::Ui, text: &str) -> bool {
    menu_entry(ui, text, false).clicked()
}

/// A top-level menu ("Fichier", ...) whose title Windows draws on the bar's colour.
fn top_menu(ui: &mut egui::Ui, text: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    let id = ui.id().with(("top-menu", text));
    let (was_hovered, was_open) = ui.ctx().data(|d| d.get_temp::<(bool, bool)>(id)).unwrap_or_default();
    let bg = if was_open { MENU_BG } else if was_hovered { MENU_HOVER } else { Color32::WHITE };
    let button = match crate::gdi_text::image_on(ui.ctx(), &TFont::menu(), text, Color32::BLACK, bg) {
        Some(img) => egui::Button::image(img).fill(bg).stroke(Stroke::NONE).frame(true),
        None => egui::Button::new(text),
    };
    let r = egui::menu::menu_custom_button(ui, button, add_contents);
    let now = (r.response.hovered(), r.inner.is_some());
    if now != (was_hovered, was_open) {
        ui.ctx().data_mut(|d| d.insert_temp(id, now));
        ui.ctx().request_repaint();
    }
}

/// A plain top-level entry ("A propos").
fn top_item(ui: &mut egui::Ui, text: &str) -> bool {
    let id = ui.id().with(("top-item", text));
    let was_hovered = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    let bg = if was_hovered { MENU_HOVER } else { Color32::WHITE };
    let resp = match crate::gdi_text::image_on(ui.ctx(), &TFont::menu(), text, Color32::BLACK, bg) {
        Some(img) => ui.add(egui::Button::image(img).fill(bg).stroke(Stroke::NONE).frame(true)),
        None => ui.button(text),
    };
    if resp.hovered() != was_hovered {
        ui.ctx().data_mut(|d| d.insert_temp(id, resp.hovered()));
        ui.ctx().request_repaint();
    }
    resp.clicked()
}

/// A menu item with the check mark column of a Windows menu.
fn check_item(ui: &mut egui::Ui, checked: bool, text: &str) -> bool {
    menu_entry(ui, text, checked).clicked()
}

fn dotted_rect(p: &egui::Painter, r: Rect) {
    let s = Stroke::new(1.0, Color32::BLACK);
    let mut x = r.left();
    while x < r.right() {
        p.line_segment([Pos2::new(x, r.top()), Pos2::new((x + 1.0).min(r.right()), r.top())], s);
        p.line_segment([Pos2::new(x, r.bottom()), Pos2::new((x + 1.0).min(r.right()), r.bottom())], s);
        x += 2.0;
    }
    let mut y = r.top();
    while y < r.bottom() {
        p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.left(), (y + 1.0).min(r.bottom()))], s);
        p.line_segment([Pos2::new(r.right(), y), Pos2::new(r.right(), (y + 1.0).min(r.bottom()))], s);
        y += 2.0;
    }
}

fn date_string() -> String {
    // dd/mm/yyyy hh:nn:ss (UTC)
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{d:02}/{m:02}/{y:04} {h:02}:{mi:02}:{s:02}")
}

impl eframe::App for GrafcetApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // --screenshot: draw about 120 frames, save the window picture, quit
        if let Some(path) = self.screenshot.clone() {
            self.frames += 1;
            ctx.request_repaint();
            if self.frames >= 120 && !self.shot_sent {
                self.shot_sent = true;
                // the whole window as Windows shows it (title bar included), like the
                // pictures of the original; the inside only when that is not possible
                #[cfg(windows)]
                {
                    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                    let hwnd = frame.window_handle().ok().and_then(|h| match h.as_raw() {
                        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                        _ => None,
                    });
                    if let Some(img) = hwnd.and_then(crate::gdi::capture_window) {
                        if let Some(dir) = std::path::Path::new(&path).parent() {
                            let _ = std::fs::create_dir_all(dir);
                        }
                        if img.save_with_format(&path, image::ImageFormat::Png).is_ok() {
                            self.quit_ok = true;
                            self.modified = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            return;
                        }
                    }
                }
                let _ = &frame;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let img = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = img {
                let [wd, ht] = img.size;
                let mut buf = image::RgbaImage::new(wd as u32, ht as u32);
                for (i, p) in buf.pixels_mut().enumerate() {
                    let c = img.pixels[i];
                    *p = image::Rgba([c.r(), c.g(), c.b(), 255]);
                }
                if let Some(dir) = std::path::Path::new(&path).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = buf.save_with_format(&path, image::ImageFormat::Png);
                self.quit_ok = true;
                self.modified = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.frames > 900 {
                std::process::exit(1);
            }
        }

        // FormCloseQuery 0x4907a0
        if ctx.input(|i| i.viewport().close_requested()) && self.modified && !self.quit_ok {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.dlg.is_none() {
                self.open_dlg(Dlg::SaveAsk(After::Quit));
            }
        }
        if self.close_now {
            self.close_now = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        self.keys(ctx);
        self.menu(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(w::BTN_FACE))
            .show(ctx, |ui| self.main_ui(ui));
        self.dialogs(ctx);
    }
}
