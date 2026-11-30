//! Sharp text: at the person's request ("le texte de l'interface est flou"), text is drawn by
//! Windows itself (GDI), the way the original's text is drawn, into a small picture that is
//! shown pixel for pixel (no smoothing). Measurements come from the same GDI calls
//! (GetTextExtentPoint32), so layouts match the original's metrics.
//!
//! * On a known plain background (buttons, panels, menus, dialog titles) the text is drawn with
//!   ClearType onto that colour, exactly like Windows draws the original's controls.
//! * Elsewhere (the grid, where texts can run over neighbouring cells) it is drawn with grey
//!   anti-aliasing as a transparent picture.
//!
//! Elsewhere than Windows it falls back to egui's own text.

use egui::{Align2, Color32, Context, Painter, Pos2, Rect, Vec2};

/// A font as Delphi describes it: face name, character height in pixels (Font.Height = -px),
/// bold or not.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TFont {
    pub face: String,
    pub px: i32,
    pub bold: bool,
}

impl TFont {
    pub fn new(face: &str, px: i32, bold: bool) -> Self {
        TFont { face: face.to_string(), px, bold }
    }
    /// Form1.Font / control fonts: Arial, 11 px unless given.
    pub fn ui(px: i32) -> Self {
        Self::new("Arial", px, false)
    }
    pub fn ui_bold(px: i32) -> Self {
        Self::new("Arial", px, true)
    }
    /// The Windows menu font (Segoe UI 9 pt = 12 px).
    pub fn menu() -> Self {
        Self::new("Segoe UI", 12, false)
    }
}

#[cfg(windows)]
mod imp {
    use super::TFont;
    use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::{Arc, Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{RECT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::*;

    pub struct Entry {
        /// None for an empty or zero-width text.
        pub tex: Option<TextureHandle>,
        /// Size in physical pixels.
        pub w: usize,
        pub h: usize,
    }

    /// (font, text, scale, Some((text colour, background)) for ClearType on a plain colour)
    type Key = (TFont, String, u32, Option<([u8; 4], [u8; 4])>);

    fn cache() -> &'static Mutex<HashMap<Key, Arc<Entry>>> {
        static C: OnceLock<Mutex<HashMap<Key, Arc<Entry>>>> = OnceLock::new();
        C.get_or_init(|| Mutex::new(HashMap::new()))
    }

    /// Text rendered by GDI at the current scale (cached). With `on`, it is drawn opaque in
    /// ClearType with that (text colour, background); otherwise as white coverage to tint.
    pub fn entry(ctx: &Context, f: &TFont, s: &str, on: Option<(Color32, Color32)>) -> Arc<Entry> {
        let ppp = ctx.pixels_per_point();
        let key = (f.clone(), s.to_string(), ppp.to_bits(), on.map(|(c, b)| (c.to_array(), b.to_array())));
        if let Some(e) = cache().lock().unwrap().get(&key) {
            return e.clone();
        }
        let e = Arc::new(render(ctx, f, s, ppp, on));
        let mut c = cache().lock().unwrap();
        if c.len() > 4000 {
            c.clear();
        }
        c.insert(key, e.clone());
        e
    }

    fn colorref(c: Color32) -> u32 {
        (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
    }

    fn render(ctx: &Context, f: &TFont, s: &str, ppp: f32, on: Option<(Color32, Color32)>) -> Entry {
        let wide: Vec<u16> = s.encode_utf16().collect();
        let face: Vec<u16> = f.face.encode_utf16().chain(std::iter::once(0)).collect();
        let height = ((f.px as f32) * ppp).round().max(1.0) as i32;
        // CLEARTYPE_QUALITY (5) on a known colour, ANTIALIASED_QUALITY (4) otherwise
        let quality = if on.is_some() { 5 } else { 4 };
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let font = CreateFontW(
                -height,
                0,
                0,
                0,
                if f.bold { 700 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                quality,
                0,
                face.as_ptr(),
            );
            let old_font = SelectObject(dc, font as HGDIOBJ);
            let mut sz = SIZE { cx: 0, cy: 0 };
            if !wide.is_empty() {
                GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut sz);
            } else {
                // height of an empty text, for measuring
                let a = [b'A' as u16];
                GetTextExtentPoint32W(dc, a.as_ptr(), 1, &mut sz);
                sz.cx = 0;
            }
            let (w, h) = (sz.cx.max(0) as usize, sz.cy.max(0) as usize);
            let mut tex = None;
            if w > 0 && h > 0 {
                let mut bmi: BITMAPINFO = std::mem::zeroed();
                bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = w as i32;
                bmi.bmiHeader.biHeight = -(h as i32);
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                let mut bits: *mut c_void = std::ptr::null_mut();
                let bmp = CreateDIBSection(dc, &bmi, 0, &mut bits, std::ptr::null_mut(), 0);
                if !bmp.is_null() && !bits.is_null() {
                    let old_bmp = SelectObject(dc, bmp as HGDIOBJ);
                    let (fg, bg) = on.unwrap_or((Color32::WHITE, Color32::BLACK));
                    let brush = CreateSolidBrush(colorref(bg));
                    let rc = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
                    FillRect(dc, &rc, brush);
                    DeleteObject(brush as HGDIOBJ);
                    SetBkMode(dc, 1);
                    SetTextColor(dc, colorref(fg));
                    TextOutW(dc, 0, 0, wide.as_ptr(), wide.len() as i32);
                    GdiFlush();
                    let px = std::slice::from_raw_parts(bits as *const u8, w * h * 4);
                    let pixels: Vec<Color32> = (0..w * h)
                        .map(|i| {
                            let (b, g, r) = (px[i * 4], px[i * 4 + 1], px[i * 4 + 2]);
                            if on.is_some() {
                                Color32::from_rgb(r, g, b)
                            } else {
                                // white text on black: the brightness is the text's coverage
                                let c = r.max(g).max(b);
                                Color32::from_rgba_premultiplied(c, c, c, c)
                            }
                        })
                        .collect();
                    let img = ColorImage { size: [w, h], pixels };
                    tex = Some(ctx.load_texture(format!("gdi-text:{s}"), img, TextureOptions::NEAREST));
                    SelectObject(dc, old_bmp);
                    DeleteObject(bmp as HGDIOBJ);
                }
            }
            SelectObject(dc, old_font);
            DeleteObject(font as HGDIOBJ);
            DeleteDC(dc);
            Entry { tex, w, h }
        }
    }
}

/// Size of a text in points (width, and GDI's text height even for an empty text).
pub fn measure(ctx: &Context, f: &TFont, s: &str) -> Vec2 {
    #[cfg(windows)]
    {
        let e = imp::entry(ctx, f, s, None);
        let ppp = ctx.pixels_per_point();
        Vec2::new(e.w as f32 / ppp, e.h as f32 / ppp)
    }
    #[cfg(not(windows))]
    {
        let id = egui::FontId::proportional(f.px as f32);
        let w = ctx.fonts(|fo| fo.layout_no_wrap(s.to_owned(), id, Color32::BLACK).size().x);
        Vec2::new(w, (f.px as f32 * 1.117).round())
    }
}

/// Draw a text; `pos` is placed at `align` of the text's box. With `bg` (the plain colour
/// behind it) the text is drawn in ClearType on that colour; without, as a transparent
/// grey-smoothed picture. Returns the text's box.
pub fn paint_on(
    painter: &Painter,
    pos: Pos2,
    align: Align2,
    f: &TFont,
    s: &str,
    color: Color32,
    bg: Option<Color32>,
) -> Rect {
    let ctx = painter.ctx();
    let size = measure(ctx, f, s);
    let rect = align.anchor_size(pos, size);
    let ppp = ctx.pixels_per_point();
    // on whole pixels, so the picture of the text is shown pixel for pixel
    let min = Pos2::new((rect.min.x * ppp).round() / ppp, (rect.min.y * ppp).round() / ppp);
    let rect = Rect::from_min_size(min, size);
    if s.is_empty() {
        return rect;
    }
    #[cfg(windows)]
    {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        match bg {
            Some(b) => {
                let e = imp::entry(ctx, f, s, Some((color, b)));
                if let Some(tex) = &e.tex {
                    painter.image(tex.id(), rect, uv, Color32::WHITE);
                }
            }
            None => {
                let e = imp::entry(ctx, f, s, None);
                if let Some(tex) = &e.tex {
                    painter.image(tex.id(), rect, uv, color);
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = bg;
        painter.text(rect.min, Align2::LEFT_TOP, s, egui::FontId::proportional(f.px as f32), color);
    }
    rect
}

/// Transparent text (grey smoothing), for texts that can run over different backgrounds.
pub fn paint(painter: &Painter, pos: Pos2, align: Align2, f: &TFont, s: &str, color: Color32) -> Rect {
    paint_on(painter, pos, align, f, s, color, None)
}

/// The text drawn in ClearType on a plain colour, as an image (for egui buttons).
#[cfg(windows)]
pub fn image_on(ctx: &Context, f: &TFont, s: &str, color: Color32, bg: Color32) -> Option<egui::Image<'static>> {
    let e = imp::entry(ctx, f, s, Some((color, bg)));
    let tex = e.tex.as_ref()?;
    let ppp = ctx.pixels_per_point();
    let size = Vec2::new(e.w as f32 / ppp, e.h as f32 / ppp);
    Some(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), size)))
}

#[cfg(not(windows))]
pub fn image_on(_ctx: &Context, _f: &TFont, _s: &str, _color: Color32, _bg: Color32) -> Option<egui::Image<'static>> {
    None
}
