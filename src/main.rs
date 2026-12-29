#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod delete;
mod path_display;
mod progress;
mod scan;
mod settings;
mod theme;
mod update;

use crate::{app::AudioNdbApp, theme::apply_theme};
use eframe::egui;

/// Configure puis démarre la fenêtre native de CleaNox.
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 760.0])
            .with_clamp_size_to_monitor_size(true)
            .with_min_inner_size([800.0, 600.0])
            .with_title("CleaNox"),
        ..Default::default()
    };
    eframe::run_native(
        "CleaNox",
        options,
        Box::new(|creation_context| {
            let mut style = egui::Style::default();
            style.spacing.item_spacing = egui::vec2(10.0, 10.0);
            style.spacing.button_padding = egui::vec2(12.0, 8.0);
            style.spacing.interact_size = egui::vec2(40.0, 38.0);
            creation_context.egui_ctx.set_style(style);
            let mut app = AudioNdbApp::default();
            apply_theme(&creation_context.egui_ctx, app.dark_mode());
            app.check_for_updates();
            Ok(Box::new(app))
        }),
    )
}
