pub mod dialogs;
pub mod icons;
pub mod page;
pub mod table;
pub mod theme;

use super::CleaNoxApp;
use crate::logic::delete::Destination;
use eframe::egui::{self, Color32, RichText};
use std::time::{Duration, SystemTime};

use theme::{ThemeColors, popup_frame};

impl eframe::App for CleaNoxApp {
    /// Dessine l'interface et traite les interactions de l'utilisateur.
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.window_centered
            && let Some(command) = egui::ViewportCommand::center_on_screen(ctx)
        {
            ctx.send_viewport_cmd(command);
            self.window_centered = true;
        }

        self.poll_workers();
        if self.update_should_exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.update_download_receiver.is_some()
            && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let now = SystemTime::now();
        if self.stats.computed_at.is_none_or(|computed| computed > now)
            || self.stats.next_eligible.is_some_and(|next| next <= now)
        {
            self.refresh_stats(now);
        }
        let colors = ThemeColors::new(self.dark_mode);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.background)
                    .inner_margin(egui::Margin::symmetric(0, 20)),
            )
            .show(ctx, |ui| {
                let page_height = ui.available_height();
                egui::ScrollArea::vertical()
                    .id_salt("page")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(20, 0))
                            .show(ui, |ui| self.show_page(ui, &colors, now, page_height));
                    });
            });

        if let Some(confirmation) = &self.confirm_delete {
            let plan = &confirmation.plan;
            let permanent = plan.destination == Destination::Permanent;
            let response = egui::Modal::new(egui::Id::new("confirmation_suppression"))
                .frame(popup_frame(ctx, &colors, self.dark_mode))
                .show(ctx, |ui| {
                    ui.set_width(440.0_f32.min(ctx.screen_rect().width() - 48.0));
                    egui::ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() - 136.0).max(100.0))
                        .show(ui, |ui| {
                            dialogs::delete_confirmation_details(ui, confirmation, &colors);
                        });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let cancel = ui
                            .add(action_button(
                                "Annuler",
                                colors.control,
                                colors.button_text,
                                120.0,
                            ))
                            .clicked();
                        let confirm = ui
                            .add(action_button(
                                if permanent {
                                    "Supprimer définitivement"
                                } else {
                                    "Mettre à la corbeille"
                                },
                                colors.danger,
                                Color32::WHITE,
                                210.0,
                            ))
                            .clicked();
                        (cancel, confirm)
                    })
                    .inner
                });
            let (cancel, confirm) = response.inner;
            if confirm {
                if let Some(confirmation) = self.confirm_delete.take() {
                    self.start_delete(confirmation.plan);
                }
            } else if cancel || response.should_close() {
                self.confirm_delete = None;
            }
        }

        let window_margin = egui::Margin::same(16);

        if self.options_open {
            let mut is_open = self.options_open;
            egui::Window::new(RichText::new("Options").color(colors.muted))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .open(&mut is_open)
                .frame(
                    popup_frame(ctx, &colors, self.dark_mode)
                        .fill(colors.background)
                        .inner_margin(window_margin),
                )
                .show(ctx, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        self.show_file_options(ui, &colors);
                    });
                });
            self.options_open = is_open;
        }

        if self.help_open {
            let mut is_open = self.help_open;
            egui::Window::new(RichText::new("À propos de CleaNox").color(colors.muted))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .default_width(440.0)
                .open(&mut is_open)
                .frame(
                    popup_frame(ctx, &colors, self.dark_mode)
                        .fill(colors.background)
                        .inner_margin(window_margin),
                )
                .show(ctx, |ui| {
                    let mut install_update = false;
                    ui.set_min_width(380.0);
                    ui.vertical_centered(|ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                        icons::paint_about_icon(ui.painter(), icon_rect, colors.highlight);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("CleaNox")
                                .size(25.0)
                                .strong()
                                .color(colors.highlight),
                        );
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new("Repérez et supprimez les fichiers inutiles.")
                                .size(13.0)
                                .color(colors.muted),
                        );
                        ui.add_space(16.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!("VERSION {}", env!("CARGO_PKG_VERSION")))
                                .size(11.0)
                                .strong()
                                .color(colors.highlight),
                        );
                        ui.add_space(14.0);
                        let downloading = self.update_download_receiver.is_some();
                        if let Some(update) = &self.available_update {
                            ui.label(format!("La version {} est disponible.", update.version));
                            install_update = ui
                                .add_enabled(
                                    !self.is_busy(),
                                    action_button(
                                        if downloading {
                                            "Téléchargement…"
                                        } else {
                                            "Installer la mise à jour"
                                        },
                                        colors.accent,
                                        colors.accent_text,
                                        250.0,
                                    ),
                                )
                                .clicked();
                        }
                        if let Some(status) = &self.update_status {
                            ui.add_space(8.0);
                            ui.label(RichText::new(status).color(colors.muted));
                        }
                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.hyperlink_to(
                            "Découvrir le projet sur GitHub",
                            "https://github.com/Gegarf/CleaNox",
                        );
                    });
                    if install_update {
                        self.download_update();
                    }
                });
            if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
                is_open = false;
            }
            self.help_open = is_open;
        }
        if self.scan_task.is_some()
            || self.delete_task.is_some()
            || self.update_check_receiver.is_some()
            || self.update_download_receiver.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(next) = self.stats.next_eligible {
            // Le passage d’un seuil d'âge justifie un réveil ponctuel.
            ctx.request_repaint_after(next.duration_since(SystemTime::now()).unwrap_or_default());
        }
    }
}

pub(super) fn cancel_task_button(ui: &mut egui::Ui, progress: &crate::logic::progress::Progress) {
    let cancelling = progress.is_cancelled();
    let label = if cancelling {
        "Annulation en cours…"
    } else {
        "Annuler"
    };
    if ui
        .add_enabled(!cancelling, egui::Button::new(label))
        .clicked()
    {
        progress.cancel();
    }
}

pub(super) fn stat_card(
    ui: &mut egui::Ui,
    title: &str,
    value: String,
    note: &str,
    accent: Color32,
    colors: &ThemeColors,
) {
    egui::Frame::new()
        .fill(colors.panel)
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(15))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(94.0);
            ui.label(RichText::new(title).size(12.0).strong().color(colors.muted));
            ui.add_space(4.0);
            ui.label(RichText::new(value).size(23.0).strong().color(accent));
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new(note).small().color(colors.muted));
            });
        });
}

pub(super) fn action_button(
    label: &str,
    fill: Color32,
    text_color: Color32,
    width: f32,
) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).strong().color(text_color))
        .fill(fill)
        .min_size(egui::vec2(width, 38.0))
}

pub(super) fn popup_heading(ui: &mut egui::Ui, title: &str, subtitle: &str, colors: &ThemeColors) {
    ui.label(RichText::new(title).size(22.0).strong().color(colors.text));
    ui.add_space(3.0);
    ui.label(RichText::new(subtitle).size(12.0).color(colors.muted));
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(10.0);
}

pub(super) fn popup_section(ui: &mut egui::Ui, title: &str, colors: &ThemeColors) {
    ui.label(
        RichText::new(title)
            .size(11.0)
            .strong()
            .color(colors.accent_label),
    );
    ui.add_space(8.0);
}
