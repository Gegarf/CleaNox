use super::super::{CleaNoxApp, PatternAction};
use crate::format::{display_path, format_size};
use crate::logic::delete::Destination;
use eframe::egui::{self, RichText};

use super::theme::ThemeColors;
use super::{action_button, popup_heading, popup_section};

impl CleaNoxApp {
    pub(super) fn show_file_options(&mut self, ui: &mut egui::Ui, colors: &ThemeColors) {
        popup_heading(
            ui,
            "Préférences",
            "Ajoutez des noms ou motifs de fichiers à détecter.",
            colors,
        );
        popup_section(ui, "TYPES DE FICHIERS", colors);
        let control_height = ui.spacing().interact_size.y;
        let action_width = 96.0;
        let action_space = action_width + ui.spacing().item_spacing.x;
        let add_input_width = ui.available_width() - action_space;
        ui.horizontal(|ui| {
            ui.add_sized(
                [add_input_width, control_height],
                egui::TextEdit::singleline(&mut self.options.new_pattern)
                    .hint_text(RichText::new("Ex. : pneumotachographe.ndf").color(colors.muted))
                    .vertical_align(egui::Align::Center),
            );
            if ui
                .add_sized(
                    [action_width, control_height],
                    action_button("Ajouter", colors.accent, colors.accent_text, action_width),
                )
                .clicked()
            {
                self.add_file_pattern();
            }
        });

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Motifs enregistrés")
                    .strong()
                    .color(colors.text),
            );
        });
        ui.add_space(6.0);

        if self.file_patterns.is_empty() {
            ui.label(RichText::new("Aucun motif configuré.").color(colors.muted));
        } else {
            let mut action = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(120.0)
                .show(ui, |ui| {
                    let pattern_width = ui.available_width() - 2.0 * action_space;
                    for (index, pattern) in self.file_patterns.iter().enumerate() {
                        let is_editing = self.options.editing_pattern == Some(index);
                        ui.horizontal(|ui| {
                            if is_editing {
                                ui.add_sized(
                                    [pattern_width, control_height],
                                    egui::TextEdit::singleline(&mut self.options.pattern_draft)
                                        .vertical_align(egui::Align::Center),
                                );
                                if ui
                                    .add_sized(
                                        [action_width, control_height],
                                        action_button(
                                            "Enregistrer",
                                            colors.accent,
                                            colors.accent_text,
                                            action_width,
                                        ),
                                    )
                                    .clicked()
                                {
                                    action = Some(PatternAction::Save);
                                }
                                if ui
                                    .add_sized(
                                        [action_width, control_height],
                                        action_button(
                                            "Annuler",
                                            colors.control,
                                            colors.button_text,
                                            action_width,
                                        ),
                                    )
                                    .clicked()
                                {
                                    action = Some(PatternAction::Cancel);
                                }
                            } else {
                                egui::Frame::new()
                                    .fill(colors.control.gamma_multiply(0.28))
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .inner_margin(egui::Margin::symmetric(10, 7))
                                    .show(ui, |ui| {
                                        ui.set_width(pattern_width - 20.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(pattern)
                                                    .monospace()
                                                    .color(colors.text),
                                            )
                                            .truncate(),
                                        );
                                    });
                                if ui
                                    .add_sized(
                                        [action_width, control_height],
                                        action_button(
                                            "Modifier",
                                            colors.control,
                                            colors.button_text,
                                            action_width,
                                        ),
                                    )
                                    .clicked()
                                {
                                    action = Some(PatternAction::Edit(index));
                                }
                                if ui
                                    .add_sized(
                                        [action_width, control_height],
                                        action_button(
                                            "Retirer",
                                            colors.control,
                                            colors.button_text,
                                            action_width,
                                        ),
                                    )
                                    .clicked()
                                {
                                    action = Some(PatternAction::Remove(index));
                                }
                            }
                        });
                    }
                });
            match action {
                Some(PatternAction::Save) => self.save_file_pattern_edit(),
                Some(PatternAction::Cancel) => {
                    self.options.editing_pattern = None;
                    self.options.pattern_draft.clear();
                    self.options.message = None;
                }
                Some(PatternAction::Remove(index)) => {
                    self.remove_file_pattern(index);
                }
                Some(PatternAction::Edit(index)) => {
                    self.options.editing_pattern = Some(index);
                    self.options.pattern_draft = self.file_patterns[index].clone();
                    self.options.message = None;
                }
                None => {}
            }
        }
        if let Some((message, is_error)) = &self.options.message {
            ui.add_space(4.0);
            ui.label(RichText::new(message).color(if *is_error {
                colors.error
            } else {
                colors.muted
            }));
        }
    }
}

pub(super) fn delete_confirmation_details(
    ui: &mut egui::Ui,
    confirmation: &super::super::DeleteConfirmation,
    colors: &ThemeColors,
) {
    let plan = &confirmation.plan;
    let permanent = plan.destination == Destination::Permanent;
    ui.heading(
        RichText::new(if permanent {
            "Confirmer la suppression définitive"
        } else {
            "Confirmer la mise à la corbeille"
        })
        .color(colors.error),
    );
    ui.label(format!("Dossier : {}", display_path(&plan.root)));
    ui.label(format!(
        "{} fichiers · {}",
        plan.files.len(),
        format_size(confirmation.total_size),
    ));
    ui.label(format!("Critère : {}", plan.mode.description()));
    for warning in &confirmation.warnings {
        ui.label(RichText::new(*warning).strong().color(colors.error));
    }
    if permanent {
        ui.label(RichText::new(
            "La corbeille est indisponible pour ces fichiers. Leur suppression définitive est irréversible."
        ).strong().color(colors.error));
        ui.label(RichText::new("Fichiers concernés").strong());
        egui::ScrollArea::vertical().max_height(140.0).show_rows(
            ui,
            18.0,
            plan.files.len(),
            |ui, rows| {
                for index in rows {
                    let file = &plan.files[index];
                    let reason = confirmation.permanent_reasons[index];
                    let path = display_path(&file.path);
                    let name = file
                        .path
                        .file_name()
                        .map_or_else(|| path.clone(), |name| name.to_string_lossy());
                    ui.add(egui::Label::new(format!("{reason} · {name}")).truncate())
                        .on_hover_text(format!("{path}\n{reason}"));
                }
            },
        );
    }
}
