#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod app;
mod collection;
mod completion;
mod curl;
mod editor;
mod json;
mod model;
mod template;
mod theme;
mod variable_view;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PingPong")
            // macOS only: the app header doubles as the title bar.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_inner_size([1380.0, 900.0])
            .with_min_inner_size([960.0, 680.0])
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "PingPong",
        options,
        Box::new(|cc| Ok(Box::new(app::PingPong::new(cc)))),
    )
}

fn icon() -> egui::IconData {
    let size = 128;
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let xf = x as f32;
            let yf = y as f32;
            let paddle = (xf - 58.0).powi(2) + (yf - 56.0).powi(2) < 29.0_f32.powi(2);
            let handle =
                (69..88).contains(&x) && (73..102).contains(&y) && (xf - yf + 12.0).abs() < 9.0;
            let ball = (xf - 96.0).powi(2) + (yf - 27.0).powi(2) < 8.0_f32.powi(2);
            let color = if paddle || handle {
                [211, 233, 155, 255]
            } else if ball {
                [241, 242, 235, 255]
            } else {
                [20, 23, 22, 255]
            };
            rgba.extend_from_slice(&color);
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
