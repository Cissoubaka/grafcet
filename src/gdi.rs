//! Windows GDI canvas: the black-and-white bitmap (JPG / BMP / MsPaint / clipboard) and the
//! enhanced metafile (.EMF file and clipboard), drawn with the same GDI calls the original makes.

#![cfg(windows)]

use crate::model::Tableau;
use crate::render::{self, Canvas, Prefs, Rgb};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, Debug)]
pub struct FontSpec {
    pub name: String,
    /// Character height in pixels (Font.Height = -px).
    pub px: i32,
    pub bold: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn colorref(c: Rgb) -> u32 {
    (c[0] as u32) | ((c[1] as u32) << 8) | ((c[2] as u32) << 16)
}

struct GdiCanvas {
    dc: HDC,
    brush: HGDIOBJ,
    own_brush: bool,
    font: HGDIOBJ,
    old_font: HGDIOBJ,
    pen: HGDIOBJ,
    old_pen: HGDIOBJ,
    old_brush: HGDIOBJ,
}

impl GdiCanvas {
    unsafe fn new(dc: HDC, f: &FontSpec, antialias: bool) -> Self {
        let name = wide(&f.name);
        let font = CreateFontW(
            -f.px,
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
            if antialias { 4 } else { 3 },
            0,
            name.as_ptr(),
        );
        let old_font = SelectObject(dc, font as HGDIOBJ);
        let pen = CreatePen(0, 1, 0);
        let old_pen = SelectObject(dc, pen as HGDIOBJ);
        let nb = GetStockObject(NULL_BRUSH);
        let old_brush = SelectObject(dc, nb);
        SetBkMode(dc, 1); // TRANSPARENT
        SetTextColor(dc, 0);
        GdiCanvas {
            dc,
            brush: nb,
            own_brush: false,
            font: font as HGDIOBJ,
            old_font,
            pen: pen as HGDIOBJ,
            old_pen,
            old_brush,
        }
    }
    unsafe fn release(&mut self) {
        SelectObject(self.dc, self.old_font);
        SelectObject(self.dc, self.old_pen);
        SelectObject(self.dc, self.old_brush);
        if self.own_brush {
            DeleteObject(self.brush);
        }
        DeleteObject(self.font);
        DeleteObject(self.pen);
    }
}

impl Canvas for GdiCanvas {
    fn set_brush(&mut self, rgb: Option<Rgb>) {
        unsafe {
            let nb = match rgb {
                Some(c) => CreateSolidBrush(colorref(c)) as HGDIOBJ,
                None => GetStockObject(NULL_BRUSH),
            };
            SelectObject(self.dc, nb);
            if self.own_brush {
                DeleteObject(self.brush);
            }
            self.brush = nb;
            self.own_brush = rgb.is_some();
        }
    }
    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        unsafe {
            MoveToEx(self.dc, x1, y1, std::ptr::null_mut());
            LineTo(self.dc, x2, y2);
        }
    }
    fn rect(&mut self, l: i32, t: i32, r: i32, b: i32) {
        unsafe {
            Rectangle(self.dc, l, t, r, b);
        }
    }
    fn round_rect(&mut self, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) {
        unsafe {
            RoundRect(self.dc, l, t, r, b, w, h);
        }
    }
    fn ellipse(&mut self, l: i32, t: i32, r: i32, b: i32) {
        unsafe {
            Ellipse(self.dc, l, t, r, b);
        }
    }
    fn polygon(&mut self, pts: &[(i32, i32)]) {
        unsafe {
            let p: Vec<POINT> = pts.iter().map(|&(x, y)| POINT { x, y }).collect();
            let old = SelectObject(self.dc, GetStockObject(BLACK_BRUSH));
            Polygon(self.dc, p.as_ptr(), p.len() as i32);
            SelectObject(self.dc, old);
        }
    }
    fn polyline(&mut self, pts: &[(i32, i32)]) {
        unsafe {
            let p: Vec<POINT> = pts.iter().map(|&(x, y)| POINT { x, y }).collect();
            Polyline(self.dc, p.as_ptr(), p.len() as i32);
        }
    }
    fn fill(&mut self, l: i32, t: i32, r: i32, b: i32, c: Rgb) {
        unsafe {
            let br = CreateSolidBrush(colorref(c));
            let rc = RECT { left: l, top: t, right: r, bottom: b };
            FillRect(self.dc, &rc, br);
            DeleteObject(br as HGDIOBJ);
        }
    }
    fn text(&mut self, x: i32, y: i32, s: &str) {
        if s.is_empty() {
            return;
        }
        let w: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            TextOutW(self.dc, x, y, w.as_ptr(), w.len() as i32);
        }
    }
    fn text_size(&mut self, s: &str) -> (i32, i32) {
        if s.is_empty() {
            return (0, 0);
        }
        let w: Vec<u16> = s.encode_utf16().collect();
        let mut sz = SIZE { cx: 0, cy: 0 };
        unsafe {
            GetTextExtentPoint32W(self.dc, w.as_ptr(), w.len() as i32, &mut sz);
        }
        (sz.cx, sz.cy)
    }
}

/// Layout and picture size measured with GDI.
fn measure(t: &Tableau, font: &FontSpec) -> (i32, i32) {
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut cv = GdiCanvas::new(dc, font, false);
        let lay = render::compute_layout(t, &mut cv);
        let size = render::picture_size(t, &lay);
        cv.release();
        DeleteDC(dc);
        size
    }
}

/// Black-and-white bitmap of the drawing (SauverlimageJpg1Click 0x4908ec: at most 2000x2000).
pub fn render_bitmap(t: &Tableau, prefs: &Prefs, font: &FontSpec, limit: i32) -> Result<image::RgbImage, String> {
    let (w, h) = measure(t, font);
    if w > limit || h > limit {
        return Err(
            "Attention la taille du bitmap de sortie est limitée à 2000x2000 : Ajuster la hauteur des caractères"
                .into(),
        );
    }
    let (w, h) = (w.max(1), h.max(1));
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = 0;
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bmi, 0, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            return Err("Impossible de créer l'image".into());
        }
        let old = SelectObject(dc, bmp as HGDIOBJ);
        let mut cv = GdiCanvas::new(dc, font, false);
        render::draw_picture(&mut cv, t, prefs, w, h);
        cv.release();
        GdiFlush();
        let n = (w * h) as usize;
        let px = std::slice::from_raw_parts(bits as *const u8, n * 4);
        let mut img = image::RgbImage::new(w as u32, h as u32);
        for (i, p) in img.pixels_mut().enumerate() {
            let (b, g, r) = (px[i * 4], px[i * 4 + 1], px[i * 4 + 2]);
            // N et B
            let v = if (r as u32 + g as u32 + b as u32) / 3 > 127 { 255 } else { 0 };
            *p = image::Rgb([v, v, v]);
        }
        SelectObject(dc, old);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(dc);
        Ok(img)
    }
}

unsafe fn record_emf(t: &Tableau, prefs: &Prefs, font: &FontSpec, path: Option<&str>) -> Result<HENHMETAFILE, String> {
    let (w, h) = measure(t, font);
    let wpath = path.map(wide);
    let desc = wide("Grafcet\0Grafcet\0");
    let dc = CreateEnhMetaFileW(
        std::ptr::null_mut(),
        wpath.as_ref().map(|p| p.as_ptr()).unwrap_or(std::ptr::null()),
        std::ptr::null(),
        desc.as_ptr(),
    );
    if dc.is_null() {
        return Err("Impossible d'accéder au fichier".into());
    }
    let mut cv = GdiCanvas::new(dc, font, true);
    render::draw_picture(&mut cv, t, prefs, w, h);
    cv.release();
    let emf = CloseEnhMetaFile(dc);
    if emf.is_null() {
        return Err("Impossible d'accéder au fichier".into());
    }
    Ok(emf)
}

/// Picture of the whole top-level window (title bar included), as Windows composes it,
/// even when the window is behind others (PrintWindow with PW_RENDERFULLCONTENT).
pub fn capture_window(hwnd: isize) -> Option<image::RgbaImage> {
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
    unsafe {
        let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut rc) == 0 {
            return None;
        }
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bmi, 0, &mut bits, std::ptr::null_mut(), 0);
        ReleaseDC(std::ptr::null_mut(), screen);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp as HGDIOBJ);
        let ok = PrintWindow(hwnd, dc, 2) != 0;
        GdiFlush();
        let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        let mut img = image::RgbaImage::new(w as u32, h as u32);
        let mut distinct = std::collections::HashSet::new();
        for (i, p) in img.pixels_mut().enumerate() {
            let (b, g, r) = (px[i * 4], px[i * 4 + 1], px[i * 4 + 2]);
            if distinct.len() < 8 {
                distinct.insert((r, g, b));
            }
            *p = image::Rgba([r, g, b, 255]);
        }
        SelectObject(dc, old);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(dc);
        // a blank capture (driver without full-content support) is no use
        if !ok || distinct.len() < 4 {
            return None;
        }
        // keep only the visible frame (Windows 10/11 add invisible resize borders)
        let mut vis = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let hr = windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
            hwnd,
            windows_sys::Win32::Graphics::Dwm::DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut vis as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        );
        if hr == 0 {
            // framed like the person's pictures of the original, which start 4 px below the
            // window's top edge (their title-bar icon is at y = 3)
            // window's top edge (their title-bar icon is at y = 3) and its left edge (1 px)
            const TOP_TRIM: i32 = 4;
            const LEFT_TRIM: i32 = 1;
            let x = (vis.left - rc.left + LEFT_TRIM).clamp(0, w - 1);
            let y = (vis.top - rc.top + TOP_TRIM).clamp(0, h - 1);
            let cw = (vis.right - vis.left - LEFT_TRIM).min(w - x);
            let ch = (vis.bottom - vis.top - TOP_TRIM).min(h - y);
            if cw > 0 && ch > 0 {
                return Some(image::imageops::crop_imm(&img, x as u32, y as u32, cw as u32, ch as u32).to_image());
            }
        }
        Some(img)
    }
}

/// "Sauver l'image en .EMF" (0x490de8).
pub fn save_emf(t: &Tableau, prefs: &Prefs, font: &FontSpec, path: &str) -> Result<(), String> {
    unsafe {
        let emf = record_emf(t, prefs, font, Some(path))?;
        DeleteEnhMetaFile(emf);
    }
    Ok(())
}

/// "Insérer un .EMF dans le Presse-Papier" (0x494504).
pub fn emf_to_clipboard(t: &Tableau, prefs: &Prefs, font: &FontSpec) -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::*;
    unsafe {
        let emf = record_emf(t, prefs, font, None)?;
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            DeleteEnhMetaFile(emf);
            return Err("Presse-papier indisponible".into());
        }
        EmptyClipboard();
        // CF_ENHMETAFILE = 14; the clipboard owns the handle afterwards
        SetClipboardData(14, emf as _);
        CloseClipboard();
    }
    Ok(())
}
