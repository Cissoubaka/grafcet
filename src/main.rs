#![windows_subsystem = "windows"]
#![allow(unknown_lints, float_literal_f32_fallback)]

mod app;
mod fonts;
mod gdi_text;
mod canvas_egui;
#[cfg(windows)]
mod gdi;
mod model;
mod ops;
mod render;
mod svg;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot: Option<String> = None;
    let mut open_file: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() {
            screenshot = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--resultat" {
            std::env::set_var("GRAFCET_RESULTAT", "1");
            i += 1;
        } else {
            open_file = Some(args[i].clone());
            i += 1;
        }
    }

    // Form1: Width 885 x Height 718 (outer), i.e. a client area of about 869 x 679.
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Grafcet")
        .with_inner_size([865.0, 677.0])
        .with_min_inner_size([400.0, 300.0])
        .with_icon(app::icon());
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native(
        "Grafcet",
        options,
        Box::new(move |cc| Ok(Box::new(app::GrafcetApp::new(cc, screenshot, open_file)))),
    )
}
