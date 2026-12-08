//! System fonts (Windows' own TrueType files) so the grid text has the same metrics as the
//! original's GDI text: Arial Bold 21 px by default (Drawgrid1.Font, TFORM1 resource).

use ab_glyph::Font;
use egui::{FontData, FontDefinitions, FontFamily, FontId};
use std::collections::BTreeMap;

/// Families offered by Préférences > Fonte: (name, regular file, bold file).
const FAMILIES: &[(&str, &str, &str)] = &[
    ("Arial", "arial.ttf", "arialbd.ttf"),
    ("Times New Roman", "times.ttf", "timesbd.ttf"),
    ("Courier New", "cour.ttf", "courbd.ttf"),
    ("Verdana", "verdana.ttf", "verdanab.ttf"),
    ("Tahoma", "tahoma.ttf", "tahomabd.ttf"),
    ("Comic Sans MS", "comic.ttf", "comicbd.ttf"),
    ("Segoe UI", "segoeui.ttf", "segoeuib.ttf"),
    ("Microsoft Sans Serif", "micross.ttf", "micross.ttf"),
];

/// Ratio between egui's font size (ascent - descent) and the em size Delphi's Font.Height uses.
#[derive(Clone, Default)]
pub struct FontTable {
    pub families: Vec<String>,
    ratio: BTreeMap<String, f32>,
}

impl FontTable {
    pub fn family(name: &str, bold: bool) -> FontFamily {
        FontFamily::Name(if bold { format!("{name} bold") } else { name.to_string() }.into())
    }
    /// FontId for a Delphi font of `px` pixels em height (Font.Height = -px). egui's font size
    /// is the em size too (it scales by height_unscaled / units_per_em itself).
    pub fn font(&self, name: &str, px: f32, bold: bool) -> FontId {
        let key = if bold { format!("{name} bold") } else { name.to_string() };
        if self.ratio.contains_key(&key) {
            FontId::new(px, Self::family(name, bold))
        } else {
            FontId::new(px, FontFamily::Proportional)
        }
    }
    /// What GDI's TextExtent reports as the text height (tmHeight = ascent + descent).
    pub fn text_h(&self, name: &str, px: f32, bold: bool) -> i32 {
        let key = if bold { format!("{name} bold") } else { name.to_string() };
        let r = self.ratio.get(&key).copied().unwrap_or(1.117);
        (px * r).round() as i32
    }
}

#[cfg(windows)]
fn fonts_dir() -> std::path::PathBuf {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    std::path::Path::new(&win).join("Fonts")
}

/// Bytes of a font of FAMILIES, read from Windows' Fonts folder.
#[cfg(windows)]
fn read_font(file: &str) -> Option<Vec<u8>> {
    std::fs::read(fonts_dir().join(file)).ok()
}

/// Bytes of a font of FAMILIES. Outside Windows the Liberation fonts stand in: they have the
/// same metrics as Arial, Times New Roman and Courier New (the other families are left out).
#[cfg(not(windows))]
fn read_font(file: &str) -> Option<Vec<u8>> {
    let sub = match file {
        "arial.ttf" => "LiberationSans-Regular.ttf",
        "arialbd.ttf" => "LiberationSans-Bold.ttf",
        "times.ttf" => "LiberationSerif-Regular.ttf",
        "timesbd.ttf" => "LiberationSerif-Bold.ttf",
        "cour.ttf" => "LiberationMono-Regular.ttf",
        "courbd.ttf" => "LiberationMono-Bold.ttf",
        _ => return None,
    };
    // Debian/Ubuntu/Raspberry Pi OS, Arch, Fedora
    const DIRS: &[&str] = &[
        "/usr/share/fonts/truetype/liberation",
        "/usr/share/fonts/truetype/liberation2",
        "/usr/share/fonts/liberation",
        "/usr/share/fonts/liberation-sans",
        "/usr/share/fonts/liberation-serif",
        "/usr/share/fonts/liberation-mono",
    ];
    DIRS.iter().find_map(|d| std::fs::read(std::path::Path::new(d).join(sub)).ok())
}

#[cfg(test)]
mod tests {
    #[test]
    fn arial_metrics() {
        use ab_glyph::{Font, ScaleFont};
        let bytes = super::read_font("arial.ttf").unwrap();
        let f = ab_glyph::FontRef::try_from_slice(&bytes).unwrap();
        println!("h_unscaled {} upem {:?} asc {} desc {}", f.height_unscaled(), f.units_per_em(), f.ascent_unscaled(), f.descent_unscaled());
        let s = f.as_scaled(12.0);
        let w: f32 = "Action supplémentaire".chars().map(|c| s.h_advance(f.glyph_id(c))).sum();
        println!("width at 12: {w}");
        let ctx = egui::Context::default();
        let _t = super::install(&ctx);
        let mut wd = 0.0;
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| {
                wd = ctx.fonts(|fo| fo.layout_no_wrap("Action supplémentaire".into(), crate::widgets::ui_font(11.0), egui::Color32::BLACK).size().x);
            });
            println!("egui width {wd}");
        }
    }
}

pub fn install(ctx: &egui::Context) -> FontTable {
    let mut defs = FontDefinitions::default();
    let mut table = FontTable::default();
    let fallback: Vec<String> = defs.families[&FontFamily::Proportional].clone();
    for &(name, reg, bold) in FAMILIES {
        let mut ok = false;
        for (file, key) in [(reg, name.to_string()), (bold, format!("{name} bold"))] {
            let Some(bytes) = read_font(file) else { continue };
            let ratio = match ab_glyph::FontRef::try_from_slice(&bytes) {
                Ok(f) => f.height_unscaled() / f.units_per_em().unwrap_or(2048.0),
                Err(_) => continue,
            };
            defs.font_data.insert(key.clone(), FontData::from_owned(bytes));
            let mut fam = vec![key.clone()];
            fam.extend(fallback.iter().cloned());
            defs.families.insert(FontFamily::Name(key.clone().into()), fam);
            table.ratio.insert(key, ratio);
            ok = true;
        }
        if ok {
            table.families.push(name.to_string());
        }
    }
    // Arial for every ordinary text of the window (Form1.Font = Arial 11 px).
    if table.ratio.contains_key("Arial") {
        defs.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "Arial".into());
    }
    // the "bold" family the widgets use
    let bold_src = if table.ratio.contains_key("Arial bold") { "Arial bold" } else { "" };
    let mut fam = vec![];
    if !bold_src.is_empty() {
        fam.push(bold_src.to_string());
    }
    fam.extend(fallback.iter().cloned());
    defs.families.insert(FontFamily::Name("bold".into()), fam);
    // menus use the system menu font (Segoe UI 9 pt)
    let mut menu = vec![];
    if table.ratio.contains_key("Segoe UI") {
        menu.push("Segoe UI".to_string());
    }
    menu.extend(defs.families[&FontFamily::Proportional].iter().cloned());
    defs.families.insert(FontFamily::Name("menu".into()), menu);
    ctx.set_fonts(defs);
    table
}
