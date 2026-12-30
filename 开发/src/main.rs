#![windows_subsystem = "windows"]
mod app;
mod notes;
mod storage;
mod transfer;
mod ui;
use chrono::{Local, TimeZone};
use eframe::egui;
fn stamp(t: i64) -> String {
    Local
        .timestamp_millis_opt(t)
        .single()
        .map(|v| v.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}
fn icon() -> egui::IconData {
    let mut rgba = Vec::new();
    for y in 0i32..64 {
        for x in 0i32..64 {
            let corner = (x - x.clamp(15, 48)).pow(2) + (y - y.clamp(15, 48)).pow(2) > 225;
            let plane = (14..51).contains(&x)
                && (y - 32).abs() * 2 <= 51 - x
                && (y - 32).abs() * 11 >= 48 - x;
            rgba.extend(if corner {
                [0, 0, 0, 0]
            } else if plane {
                [255, 255, 255, 255]
            } else {
                [42, 198, 122, 255]
            });
        }
    }
    egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
fn main() {
    let start = std::time::Instant::now();
    let dir = std::env::var_os("SLIP_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
                .join("Slip")
        });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon())
            .with_inner_size([1180., 780.])
            .with_min_inner_size([790., 530.]),
        persist_window: false,
        vsync: true,
        ..Default::default()
    };
    let result = eframe::run_native(
        "轻笺 · Slip",
        options,
        Box::new(move |cc| Ok(Box::new(app::Slip::new(cc, dir, start)?))),
    );
    if let Err(e) = result {
        rfd::MessageDialog::new()
            .set_title("轻笺启动失败")
            .set_description(e.to_string())
            .show();
    }
}
