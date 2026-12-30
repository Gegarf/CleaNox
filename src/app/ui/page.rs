use super::super::{
    CleaNoxApp, DeleteMode, MODE_LOAD_ERROR, MODE_SAVE_ERROR, THEME_LOAD_ERROR, THEME_SAVE_ERROR,
    days,
};
use crate::format::format_size;
use crate::logic::settings::{save_dark_mode, save_last_delete_mode};
use eframe::egui::{self, Color32, RichText};
use std::time::SystemTime;

use super::theme::ThemeColors;
use super::{action_button, cancel_task_button, stat_card};
use super::icons::{paint_about_icon, paint_gear_icon, paint_theme_icon};

impl CleaNoxApp {
    pub(super) fn show_page(
        &mut self,
        ui: &mut egui::Ui,
        colors: &ThemeColors,
        now: SystemTime,
        page_height: f32,
    ) {
        let page_top = ui.cursor().top();
        self.show_header(ui, colors);
        ui.add_space(14.0);
        self.show_scan_controls(ui, colors);
        ui.add_space(14.0);
        self.show_stats(ui, colors);
        ui.add_space(14.0);
        let footer_height = if self.scan_summary.is_some() {
            28.0
        } else {
            0.0
        };
        let results_height =
            (page_height - (ui.cursor().top() - page_top) - footer_height).max(212.0);
        self.show_results(ui, colors, now, results_height);

        if let Some(error) = &self.settings_error {
            ui.label(RichText::new(error).small().color(colors.error));
        }
        if let Some(summary) = &self.scan_summary {
            ui.label(summary);
        }
        for summary in &self.delete_summaries {
            ui.label(summary);
        }
        if !self.scan_errors.is_empty() {
            egui::CollapsingHeader::new(format!(
                "Détails des erreurs ({})",
                self.scan_errors.len()
            ))
            .show(ui, |ui| {
                for error in &self.scan_errors {
                    ui.label(RichText::new(error).small().color(colors.error));
                }
            });
        }
    }

    fn show_header(&mut self, ui: &mut egui::Ui, colors: &ThemeColors) {
        egui::Frame::new()
            .fill(colors.header)
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 38.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        let update_available = self.available_update.is_some();
                        let help_response = ui
                            .add(
                                egui::Button::new("")
                                    .fill(if update_available {
                                        colors.highlight
                                    } else {
                                        colors.control
                                    })
                                    .min_size(egui::vec2(38.0, 38.0)),
                            )
                            .on_hover_text("À propos de");
                        paint_about_icon(
                            ui.painter(),
                            help_response.rect,
                            if update_available {
                                colors.background
                            } else {
                                colors.text
                            },
                        );
                        if help_response.clicked() {
                            self.help_open = true;
                        }
                        let (icon, tooltip) = if self.dark_mode {
                            (true, "Passer en mode clair")
                        } else {
                            (false, "Passer en mode sombre")
                        };
                        let response = ui
                            .add(
                                egui::Button::new("")
                                    .fill(colors.control)
                                    .min_size(egui::vec2(38.0, 38.0)),
                            )
                            .on_hover_text(tooltip);
                        paint_theme_icon(
                            ui.painter(),
                            response.rect,
                            icon,
                            if icon {
                                colors.highlight
                            } else {
                                colors.accent
                            },
                            colors.control,
                        );
                        if response.clicked() {
                            self.dark_mode = !self.dark_mode;
                            super::theme::apply_theme(ui.ctx(), self.dark_mode);
                            match save_dark_mode(self.dark_mode) {
                                Ok(()) => {
                                    self.clear_settings_error(THEME_LOAD_ERROR);
                                    self.clear_settings_error(THEME_SAVE_ERROR);
                                }
                                Err(error) => self.set_settings_error(
                                    THEME_SAVE_ERROR,
                                    format!("{THEME_SAVE_ERROR} {error}"),
                                ),
                            }
                        }
                        let options_response = ui
                            .add(
                                egui::Button::new("")
                                    .fill(colors.control)
                                    .min_size(egui::vec2(38.0, 38.0)),
                            )
                            .on_hover_text("Options des fichiers");
                        paint_gear_icon(
                            ui.painter(),
                            options_response.rect,
                            colors.text,
                            colors.control,
                        );
                        if options_response.clicked() && !self.is_busy() {
                            self.options_open = true;
                        }
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new("CleaNox")
                                    .size(16.0)
                                    .strong()
                                    .color(colors.highlight),
                            );
                            ui.label(
                                RichText::new("Repère des médias volumineux comme les fichiers audio et vidéo puis vous aide à les supprimer.")
                                    .color(colors.muted),
                            );
                        });
                    },
                );
            });
    }

    fn show_scan_controls(&mut self, ui: &mut egui::Ui, colors: &ThemeColors) {
        egui::Frame::new()
            .fill(colors.panel)
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("DOSSIER À ANALYSER")
                        .size(12.0)
                        .strong()
                        .color(colors.muted),
                );
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    let width =
                        (ui.available_width() - 124.0 - ui.spacing().item_spacing.x).max(0.0);
                    let can_edit_folder = self.scan_task.is_none() && self.delete_task.is_none();
                    let response = ui.add_sized(
                        [width, ui.spacing().interact_size.y],
                        egui::TextEdit::singleline(&mut self.folder)
                            .interactive(can_edit_folder)
                            .hint_text(
                                RichText::new("Sélectionnez un dossier…").color(colors.muted),
                            )
                            .vertical_align(egui::Align::Center),
                    );
                    if response.changed() {
                        self.invalidate_results();
                    }
                    if ui
                        .add_enabled(
                            !self.is_busy(),
                            action_button("Parcourir…", colors.control, colors.button_text, 124.0),
                        )
                        .clicked()
                    {
                        self.choose_folder();
                    }
                });
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !self.is_busy(),
                            action_button(
                                "Analyser le dossier",
                                colors.accent,
                                colors.accent_text,
                                180.0,
                            ),
                        )
                        .clicked()
                    {
                        self.start_scan();
                    }
                    ui.label(RichText::new("Critère").color(colors.muted));
                    let previous_mode = self.mode;
                    egui::ComboBox::from_id_salt("delete_mode")
                        .width(118.0)
                        .selected_text(self.mode.label())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.mode,
                                DeleteMode::OlderThan(days(180)),
                                "Plus de 6 mois",
                            );
                            ui.selectable_value(
                                &mut self.mode,
                                DeleteMode::OlderThan(days(90)),
                                "Plus de 3 mois",
                            );
                            ui.selectable_value(
                                &mut self.mode,
                                DeleteMode::OlderThan(days(30)),
                                "Plus d'un mois",
                            );
                            ui.selectable_value(
                                &mut self.mode,
                                DeleteMode::All,
                                "Tous les fichiers",
                            );
                        });
                    if self.mode != previous_mode {
                        self.refresh_stats(SystemTime::now());
                        match save_last_delete_mode(self.mode) {
                            Ok(()) => {
                                self.clear_settings_error(MODE_LOAD_ERROR);
                                self.clear_settings_error(MODE_SAVE_ERROR);
                            }
                            Err(error) => self.set_settings_error(
                                MODE_SAVE_ERROR,
                                format!("{MODE_SAVE_ERROR} {error}"),
                            ),
                        }
                    }
                    let eligible_count = self.stats.eligible_count;
                    if ui
                        .add_enabled(
                            !self.is_busy() && eligible_count > 0,
                            action_button(
                                &format!("Supprimer ({eligible_count})"),
                                colors.danger,
                                Color32::WHITE,
                                150.0,
                            ),
                        )
                        .clicked()
                    {
                        self.confirm_deletion();
                    }
                });
                if let Some(task) = &self.scan_task {
                    ui.horizontal_wrapped(|ui| {
                        ui.spinner();
                        ui.label(format!(
                            "Analyse · {} fichiers examinés",
                            task.progress.processed(),
                        ));
                        cancel_task_button(ui, &task.progress);
                    });
                }
                if let Some(task) = &self.delete_task {
                    ui.horizontal_wrapped(|ui| {
                        let processed = task.progress.processed();
                        ui.add(
                            egui::ProgressBar::new(processed as f32 / task.total as f32)
                                .text(format!("Suppression · {processed}/{}", task.total))
                                .desired_width(245.0),
                        );
                        cancel_task_button(ui, &task.progress);
                    });
                }
            });
    }

    fn show_stats(&self, ui: &mut egui::Ui, colors: &ThemeColors) {
        ui.columns(3, |columns| {
            stat_card(
                &mut columns[0],
                "FICHIERS TROUVÉS",
                self.files.len().to_string(),
                "Dans le dossier analysé",
                colors.accent_label,
                colors,
            );
            stat_card(
                &mut columns[1],
                "À SUPPRIMER",
                self.stats.eligible_count.to_string(),
                self.mode.label(),
                colors.highlight,
                colors,
            );
            stat_card(
                &mut columns[2],
                "ESPACE OCCUPÉ",
                format_size(self.stats.total_size),
                &format!("{} récupérables", format_size(self.stats.eligible_size)),
                colors.accent_label,
                colors,
            );
        });
    }
}
