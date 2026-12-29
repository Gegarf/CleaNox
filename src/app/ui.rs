use super::{AudioNdbApp, DeleteMode, PatternAction, days, is_eligible};
use crate::delete::{Destination, SECONDS_PER_DAY};
use crate::path_display::display_path;
use crate::settings::{save_dark_mode, save_last_delete_mode};
use crate::theme::{ThemeColors, apply_theme, popup_frame};
use eframe::egui::{self, Color32, RichText};
use std::time::{Duration, SystemTime};

impl eframe::App for AudioNdbApp {
    /// Dessine l'interface et traite les interactions de l'utilisateur.
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        //       ctx.style_mut(|style| style.spacing.item_spacing.x = 22.0); //Taille entre les colonnes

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
                    .inner_margin(egui::Margin {
                        left: 20,
                        right: 20,
                        top: 20,
                        bottom: 20,
                    }),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    egui::Frame::new()
                        .fill(colors.header)
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    ui.label(
                                        RichText::new("CleaNox")
                                            .size(16.0)
                                            .strong()
                                            .color(colors.highlight),
                                    );
                                    ui.label(
                                        RichText::new(
                                            "Repère des médias volumineux comme les fichiers audio et vidéo puis vous aide à les supprimer.",
                                        )
                                        .color(colors.muted),
                                    );
                                });
                                ui.with_layout(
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
                                            apply_theme(ctx, self.dark_mode);
                                            match save_dark_mode(self.dark_mode) {
                                                Ok(()) => self.clear_settings_error("Impossible de charger le thème :"),
                                                Err(error) => {
                                                    self.settings_error = Some(format!(
                                                        "Impossible d'enregistrer le thème : {error}"
                                                    ));
                                                }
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
                                    },
                                );
                            });
                        });

                    ui.add_space(14.0);
                    egui::Frame::new()
                        .fill(colors.panel)
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("DOSSIER À ANALYSER")
                                    .size(11.0)
                                    .strong()
                                    .color(colors.muted),
                            );
                            ui.add_space(7.0);
                            ui.horizontal(|ui| {
                                let width = (ui.available_width()
                                    - 124.0
                                    - ui.spacing().item_spacing.x)
                                    .max(180.0);
                                let can_edit_folder = self.scan_task.is_none()
                                    && self.delete_task.is_none();
                                let response = ui.add_sized(
                                    [width, 36.0],
                                    egui::TextEdit::singleline(&mut self.folder)
                                        .interactive(can_edit_folder)
                                        .hint_text("Sélectionnez un dossier…")
                                        .vertical_align(egui::Align::Center),
                                );
                                if response.changed() {
                                    self.invalidate_results();
                                }
                                if ui
                                    .add_enabled(
                                        !self.is_busy(),
                                        action_button(
                                            "Parcourir…",
                                            colors.control,
                                            colors.button_text,
                                            124.0,
                                        ),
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
                                ui.add_space(8.0);
                                ui.label(RichText::new("Supprimer :").color(colors.muted));
                                let previous_mode = self.mode;
                                egui::ComboBox::from_id_salt("delete_mode")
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
                                            self.clear_settings_error(
                                                "Impossible d'enregistrer le dernier critère :",
                                            );
                                        }
                                        Err(error) => {
                                            self.settings_error = Some(format!(
                                                "Impossible d'enregistrer le dernier critère : {error}"
                                            ));
                                        }
                                    }
                                }
                                let eligible_count = self.stats.eligible_count;
                                if ui
                                    .add_enabled(
                                        !self.is_busy() && eligible_count > 0,
                                        action_button(
                                            &format!("Supprimer ({eligible_count})"),
                                            colors.danger,
                                            colors.button_text,
                                            150.0,
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.confirm_deletion();
                                }
                            });
                            if let Some(task) = &self.scan_task {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(format!(
                                        "Analyse · {} entrée(s) parcourue(s)",
                                        task.progress.processed(),
                                    ));
                                    cancel_task_button(ui, &task.progress);
                                });
                            }
                            if let Some(task) = &self.delete_task {
                                ui.horizontal(|ui| {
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

                    ui.add_space(14.0);
                    ui.columns(3, |columns| {
                        stat_card(
                            &mut columns[0],
                            "FICHIERS TROUVÉS",
                            self.files.len().to_string(),
                            "correspondances dans l'arborescence",
                            colors.accent,
                            &colors,
                        );
                        stat_card(
                            &mut columns[1],
                            "À SUPPRIMER",
                            self.stats.eligible_count.to_string(),
                            self.mode.label(),
                            colors.highlight,
                            &colors,
                        );
                        stat_card(
                            &mut columns[2],
                            "ESPACE OCCUPÉ",
                            format_size(self.stats.total_size),
                            &format!(
                                "{} récupérables après vidage de la corbeille",
                                format_size(self.stats.eligible_size),
                            ),
                            colors.accent,
                            &colors,
                        );
                    });

                    ui.add_space(14.0);
                    let summaries = self.delete_summaries.len() + usize::from(self.scan_summary.is_some());
                    let results_height = (ui.available_height() - 96.0 - 24.0 * summaries as f32).max(80.0);
                    egui::Frame::new()
                        .fill(colors.panel)
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.heading(RichText::new("Résultats").size(17.0).strong());
                                ui.label(
                                    RichText::new(format!("{} élément(s)", self.files.len()))
                                        .color(colors.muted),
                                );
                            });
                            ui.add_space(8.0);
                            egui::Frame::new()
                                .fill(colors.table_header)
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    file_table_header(ui, &colors);
                                });
                            const FILE_ROW_HEIGHT: f32 = 32.0;
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .max_height(results_height)
                                .show_rows(ui, FILE_ROW_HEIGHT, self.files.len().max(1), |ui, rows| {
                                    if self.files.is_empty() {
                                        ui.label(
                                            RichText::new(if self.scan_task.is_some() {
                                                "Analyse en cours…"
                                            } else {
                                                "Aucun résultat à afficher, lancez une analyse."
                                            })
                                            .color(colors.muted),
                                        );
                                    } else {
                                        for index in rows {
                                            let file = &self.files[index];
                                            let old = is_eligible(file.modified, self.mode, now);
                                            egui::Frame::new()
                                                .fill(if index % 2 == 0 { colors.row } else { colors.panel })
                                                .inner_margin(egui::Margin::symmetric(10, 7))
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().interact_size.y = 18.0;
                                                    ui.horizontal(|ui| {
                                                        let path = display_path(&file.path).into_owned();
                                                        let path_width = (
                                                            ui.available_width() - 265.0 - 2.0 * ui.spacing().item_spacing.x
                                                        ).max(0.0);
                                                        ui.add_sized(
                                                            [path_width, 18.0],
                                                            egui::Label::new(RichText::new(&path).color(colors.text))
                                                                .truncate(),
                                                        ).on_hover_text(path);
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(egui::Align::Center),
                                                            |ui| {
                                                                ui.add_sized(
                                                                    [110.0, 18.0],
                                                                    egui::Label::new(
                                                                        RichText::new(format_size(file.size))
                                                                            .color(colors.muted),
                                                                    ),
                                                                );
                                                                ui.add_sized(
                                                                    [155.0, 18.0],
                                                                    egui::Label::new(
                                                                        RichText::new(format_time(file.modified))
                                                                            .color(if old { colors.muted } else { colors.text }),
                                                                    ),
                                                                );
                                                            },
                                                        );
                                                    });
                                                });
                                        }
                                    }
                                });
                        });

                    if let Some(error) = &self.settings_error {
                        ui.label(
                            RichText::new(error)
                                .small()
                                .color(colors.error),
                        );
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
                                ui.label(
                                    RichText::new(error)
                                        .small()
                                        .color(colors.error),
                                );
                            }
                        });
                    }
                });
            });

        if let Some(confirmation) = &self.confirm_delete {
            let plan = &confirmation.plan;
            let permanent = plan.destination == Destination::Permanent;
            let response = egui::Modal::new(egui::Id::new("confirmation_suppression"))
                .frame(popup_frame(ctx, &colors, self.dark_mode))
                .show(ctx, |ui| {
                    ui.set_width(440.0);
                    ui.heading(RichText::new(if permanent {
                        "Confirmer la suppression définitive"
                    } else {
                        "Confirmer la mise à la corbeille"
                    }).color(colors.danger));
                    ui.label(format!("Dossier : {}", display_path(&plan.root)));
                    ui.label(format!(
                        "{} fichier(s) · {}",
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
                            ui, 18.0, plan.files.len(), |ui, rows| {
                                for index in rows {
                                    let file = &plan.files[index];
                                    let reason = confirmation.permanent_reasons[index];
                                    let path = display_path(&file.path);
                                    let name = file.path.file_name()
                                        .map_or_else(|| path.clone(), |name| name.to_string_lossy());
                                    ui.add(egui::Label::new(format!("{reason} · {name}")).truncate())
                                        .on_hover_text(format!("{path}\n{reason}"));
                                }
                            },
                        );
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let cancel = ui.add(action_button(
                            "Annuler", colors.control, colors.button_text, 120.0,
                        )).clicked();
                        let confirm = ui.add(action_button(
                            if permanent { "Supprimer définitivement" } else { "Mettre à la corbeille" },
                            colors.danger, colors.button_text, 210.0,
                        )).clicked();
                        (cancel, confirm)
                    }).inner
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

        if self.options_open {
            let mut is_open = self.options_open;
            egui::Window::new(RichText::new("Options").color(colors.muted))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .default_width(380.0)
                .default_height(300.0)
                .open(&mut is_open)
                .frame(popup_frame(ctx, &colors, self.dark_mode).fill(colors.background))
                .show(ctx, |ui| {
                    ui.set_min_width(348.0);
                    ui.label(
                        RichText::new("TYPES DE FICHIERS")
                            .size(11.0)
                            .strong()
                            .color(colors.accent),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Ajoutez des noms ou motifs de fichiers à détecter.")
                            .color(colors.muted),
                    );
                    ui.add_space(12.0);
                    let control_height = ui.spacing().interact_size.y;
                    let pattern_width = 120.0;
                    let action_width = 96.0;
                    let add_input_width =
                        pattern_width + action_width + ui.spacing().item_spacing.x;
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [add_input_width, control_height],
                            egui::TextEdit::singleline(&mut self.new_pattern)
                                .hint_text("ex: pneumotachographe.ndf")
                                .vertical_align(egui::Align::Center),
                        );
                        if ui
                            .add_sized(
                                [action_width, control_height],
                                action_button(
                                    "Ajouter",
                                    colors.accent,
                                    colors.accent_text,
                                    action_width,
                                ),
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
                            .auto_shrink([false, false])
                            .max_height(120.0)
                            .show(ui, |ui| {
                                for (index, pattern) in self.file_patterns.iter().enumerate() {
                                    let is_editing = self.editing_pattern == Some(index);
                                    ui.horizontal(|ui| {
                                        if is_editing {
                                            ui.add_sized(
                                                [pattern_width, control_height],
                                                egui::TextEdit::singleline(&mut self.pattern_draft)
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
                                self.editing_pattern = None;
                                self.pattern_draft.clear();
                                self.options_message = None;
                            }
                            Some(PatternAction::Remove(index)) => {
                                self.remove_file_pattern(index);
                            }
                            Some(PatternAction::Edit(index)) => {
                                self.editing_pattern = Some(index);
                                self.pattern_draft = self.file_patterns[index].clone();
                                self.options_message = None;
                            }
                            None => {}
                        }
                    }
                    if let Some((message, is_error)) = &self.options_message {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(message).color(if *is_error {
                                colors.error
                            } else {
                                colors.muted
                            }));
                        });
                    }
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
                    egui::Frame::new()
                        .fill(colors.background)
                        .stroke(egui::Stroke::new(1.0_f32, colors.control))
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(16)),
                )
                .show(ctx, |ui| {
                    let mut install_update = false;
                    ui.set_min_width(380.0);
                    ui.vertical_centered(|ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                        paint_about_icon(ui.painter(), icon_rect, colors.highlight);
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
            // Le passage d’un seuil d’âge justifie un réveil ponctuel.
            ctx.request_repaint_after(next.duration_since(SystemTime::now()).unwrap_or_default());
        }
    }
}

fn cancel_task_button(ui: &mut egui::Ui, progress: &crate::progress::Progress) {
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

fn stat_card(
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
            ui.set_min_height(94.0);
            ui.label(RichText::new(title).size(10.0).strong().color(colors.muted));
            ui.add_space(4.0);
            ui.label(RichText::new(value).size(23.0).strong().color(accent));
            ui.label(RichText::new(note).small().color(colors.muted));
        });
}

fn action_button(label: &str, fill: Color32, text_color: Color32, width: f32) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).strong().color(text_color))
        .fill(fill)
        .min_size(egui::vec2(width, 38.0))
}

fn paint_about_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let center = rect.center();
    painter.circle_filled(center, 9.0, color.gamma_multiply(0.16));
    painter.circle_stroke(center, 8.0, egui::Stroke::new(1.6_f32, color));
    painter.circle_filled(center + egui::vec2(0.0, -3.2), 1.1, color);
    painter.line_segment(
        [
            center + egui::vec2(0.0, -0.5),
            center + egui::vec2(0.0, 4.0),
        ],
        egui::Stroke::new(1.8_f32, color),
    );
}

fn paint_gear_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    color: Color32,
    center_color: Color32,
) {
    let center = rect.center();
    let teeth: Vec<egui::Pos2> = (0..32)
        .map(|index| {
            let angle = std::f32::consts::TAU * index as f32 / 32.0;
            let radius = if index % 4 < 2 { 8.5 } else { 6.5 };
            center + egui::vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(
        teeth,
        color,
        egui::Stroke::NONE,
    ));
    painter.circle_filled(center, 3.0, center_color);
}

fn paint_theme_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    show_sun: bool,
    icon_color: Color32,
    cutout_color: Color32,
) {
    let center = rect.center();
    if show_sun {
        painter.circle_filled(center, 5.0, icon_color);
        for ray in 0..8 {
            let angle = std::f32::consts::TAU * ray as f32 / 8.0;
            let direction = egui::vec2(angle.cos(), angle.sin());
            painter.line_segment(
                [center + direction * 8.0, center + direction * 11.0],
                egui::Stroke::new(1.8_f32, icon_color),
            );
        }
    } else {
        painter.circle_filled(center, 7.0, icon_color);
        painter.circle_filled(center + egui::vec2(3.5, -2.5), 6.0, cutout_color);
    }
}

fn file_table_header(ui: &mut egui::Ui, colors: &ThemeColors) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("CHEMIN")
                .size(10.0)
                .strong()
                .color(colors.muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_sized(
                [110.0, 18.0],
                egui::Label::new(
                    RichText::new("TAILLE")
                        .size(10.0)
                        .strong()
                        .color(colors.muted),
                ),
            );
            ui.add_sized(
                [155.0, 18.0],
                egui::Label::new(
                    RichText::new("MODIFIÉ")
                        .size(10.0)
                        .strong()
                        .color(colors.muted),
                ),
            );
        });
    });
}

fn format_size(bytes: u64) -> String {
    const KO: u64 = 1024;
    const MO: u64 = KO * 1024;
    const GO: u64 = MO * 1024;
    const TO: u64 = GO * 1024;
    for (unit, label) in [(TO, "To"), (GO, "Go"), (MO, "Mo"), (KO, "Ko")] {
        if bytes >= unit {
            return format!("{:.1} {label}", bytes as f64 / unit as f64);
        }
    }
    format!("{bytes} octets")
}

fn format_time(time: SystemTime) -> String {
    let seconds = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()),
        Err(error) => i64::try_from(error.duration().as_secs())
            .map(|seconds| -seconds - i64::from(error.duration().subsec_nanos() != 0)),
    };
    let Ok(seconds) = seconds else {
        return "date inconnue".to_owned();
    };
    if let Some(utc) = chrono::DateTime::from_timestamp(seconds, 0) {
        let local = utc.with_timezone(&chrono::Local);
        if let Some(date) = utc.naive_utc().checked_add_offset(*local.offset()) {
            return date.format("%Y-%m-%d %H:%M").to_string();
        }
    }
    let day_seconds = seconds.rem_euclid(SECONDS_PER_DAY as i64);
    let (year, month, day) = civil_from_days(seconds.div_euclid(SECONDS_PER_DAY as i64));
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        day_seconds / 3_600,
        (day_seconds % 3_600) / 60,
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let shifted_days = days_since_epoch + 719_468;
    let era = if shifted_days >= 0 {
        shifted_days
    } else {
        shifted_days - 146_096
    } / 146_097;
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_days_across_epoch_and_leap_day() {
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
