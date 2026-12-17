#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod icons;
mod mark;
mod model;
mod scan;
mod shell;
mod theme;
mod ui;

use eframe::egui::{IconData, ViewportBuilder};
use windows::{
    Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
    core::{HSTRING, w},
};

fn main() {
    let _com = shell::Apartment::init();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1180., 754.])
            .with_min_inner_size([820., 520.])
            .with_resizable(true)
            .with_drag_and_drop(true)
            .with_icon(IconData {
                rgba: mark::raster(64),
                width: 64,
                height: 64,
            }),
        vsync: false,
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    if let Err(err) = eframe::run_native(
        "Caldera",
        options,
        Box::new(|cc| Ok(Box::new(app::Explorer::new(&cc.egui_ctx)))),
    ) {
        unsafe {
            let _ = MessageBoxW(
                None,
                &HSTRING::from(err.to_string()),
                w!("Caldera could not start"),
                MB_ICONERROR,
            );
        }
    }
}
