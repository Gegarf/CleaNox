use super::super::{CleaNoxApp, is_eligible};
use crate::format::{display_path, format_size, format_time};
use crate::logic::scan::FileMatch;
use eframe::egui::{self, Rect, RichText};
use std::path::Path;
use std::time::SystemTime;

use super::icons::paint_folder_icon;
use super::theme::ThemeColors;

pub(super) const FILE_ROW_HEIGHT: f32 = 38.0;

impl CleaNoxApp {
    pub(super) fn show_results(
        &self,
        ui: &mut egui::Ui,
        colors: &ThemeColors,
        now: SystemTime,
        height: f32,
    ) {
        let frame = egui::Frame::new()
            .fill(colors.panel)
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(10, 8));
        frame.show(ui, |ui| {
            let top = ui.cursor().top();
            let file_list_width = ui.available_width();

            if self.files.is_empty() {
                let message = if self.scan_task.is_some() {
                    "Analyse en cours"
                } else if self.scan_cancelled {
                    "Analyse annulée"
                } else if self.scanned_root.is_none() {
                    "Choisissez un dossier pour commencer"
                } else if self.scan_summary.is_none() {
                    "Analyse interrompue"
                } else if !self.delete_summaries.is_empty() {
                    "Aucun fichier restant"
                } else {
                    "Aucun fichier trouvé"
                };
                let remaining = height - frame.inner_margin.sum().y - (ui.cursor().top() - top);
                let (body, _) = ui.allocate_exact_size(
                    egui::vec2(file_list_width, remaining.max(54.0)),
                    egui::Sense::hover(),
                );
                let awaiting_folder = self.scanned_root.is_none();
                let content = Rect::from_center_size(
                    body.center(),
                    egui::vec2(body.width(), if awaiting_folder { 52.0 } else { 18.0 }),
                );
                let mut empty = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content)
                        .layout(egui::Layout::top_down(egui::Align::Center)),
                );
                empty.spacing_mut().item_spacing.y = 4.0;
                if awaiting_folder {
                    let (rect, _) =
                        empty.allocate_exact_size(egui::vec2(34.0, 30.0), egui::Sense::hover());
                    paint_folder_icon(empty.painter(), rect, colors.highlight);
                }
                empty.label(RichText::new(message).color(colors.muted));
                return;
            }

            ui.add_space(4.0);
            let (header, _) =
                ui.allocate_exact_size(egui::vec2(file_list_width, 40.0), egui::Sense::hover());
            ui.painter().rect_filled(header, 8, colors.table_header);
            let columns = FileColumns::new(header);
            for (rect, title, align) in [
                (columns.name, "Fichier", egui::Align::Min),
                (columns.modified, "Modifié", egui::Align::Min),
                (columns.size, "Taille", egui::Align::Max),
            ] {
                table_label(
                    ui,
                    rect,
                    RichText::new(title).size(12.0).strong().color(colors.muted),
                    align,
                );
            }

            ui.spacing_mut().item_spacing.y = 1.0;
            let list_height = height - frame.inner_margin.sum().y - (ui.cursor().top() - top);
            egui::ScrollArea::vertical()
                .id_salt("fichiers")
                .auto_shrink([false, false])
                .max_height(list_height.max(FILE_ROW_HEIGHT * 2.0))
                .show_rows(ui, FILE_ROW_HEIGHT, self.files.len(), |ui, rows| {
                    for index in rows {
                        let file = &self.files[index];
                        let eligible = is_eligible(file.modified, self.mode, now);
                        let (row, response) = ui.allocate_exact_size(
                            egui::vec2(file_list_width, FILE_ROW_HEIGHT),
                            egui::Sense::hover(),
                        );
                        if index % 2 == 0 {
                            ui.painter().rect_filled(row, 0, colors.row);
                        }
                        file_table_row(
                            ui,
                            row,
                            file,
                            self.scanned_root.as_deref(),
                            eligible,
                            colors,
                        );

                        response.on_hover_ui(|ui| {
                            ui.set_max_width(ui.spacing().tooltip_width);
                            if eligible {
                                ui.label(
                                    RichText::new("À supprimer selon le critère choisi")
                                        .color(colors.highlight),
                                );
                            }
                            ui.label(display_path(&file.path));
                        });
                    }
                });
        });
    }
}

struct FileColumns {
    name: Rect,
    modified: Rect,
    size: Rect,
}

impl FileColumns {
    fn new(row: Rect) -> Self {
        // La marge droite réserve la place de la barre de défilement dans l'en-tête et les lignes.
        let mut size = row;
        size.max.x -= 18.0;
        size.min.x = size.max.x - 100.0;
        let mut modified = row;
        modified.max.x = size.min.x - 12.0;
        modified.min.x = modified.max.x - 136.0;
        let mut name = row;
        name.min.x += 32.0;
        name.max.x = modified.min.x - 12.0;
        Self {
            name,
            modified,
            size,
        }
    }
}

fn table_label(ui: &mut egui::Ui, rect: Rect, text: RichText, align: egui::Align) {
    // Le sous-UI place le texte sans modifier la hauteur allouée par show_rows.
    let layout = match align {
        egui::Align::Max => egui::Layout::right_to_left(egui::Align::Center),
        _ => egui::Layout::left_to_right(egui::Align::Center),
    };
    let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
    cell.set_clip_rect(ui.clip_rect().intersect(rect));
    cell.add(egui::Label::new(text).truncate().selectable(false));
}

fn file_table_row(
    ui: &mut egui::Ui,
    row: Rect,
    file: &FileMatch,
    root: Option<&Path>,
    eligible: bool,
    colors: &ThemeColors,
) {
    let columns = FileColumns::new(row);
    let name = file.path.file_name().unwrap_or(file.path.as_os_str());
    let parent = file.path.parent().unwrap_or(&file.path);
    let folder = root
        .and_then(|root| parent.strip_prefix(root).ok())
        .unwrap_or(parent);
    let folder = if folder.as_os_str().is_empty() {
        "Dossier analysé".into()
    } else {
        display_path(folder)
    };
    let mut name_rect = columns.name;
    name_rect.min.y += 2.0;
    name_rect.max.y = row.center().y + 1.0;
    let mut folder_rect = columns.name;
    folder_rect.min.y = name_rect.max.y;
    folder_rect.max.y -= 2.0;
    table_label(
        ui,
        name_rect,
        RichText::new(name.to_string_lossy())
            .size(14.0)
            .strong()
            .color(colors.text),
        egui::Align::Min,
    );
    table_label(
        ui,
        folder_rect,
        RichText::new(folder).size(11.0).color(colors.muted),
        egui::Align::Min,
    );
    table_label(
        ui,
        columns.modified,
        RichText::new(format_time(file.modified)).color(colors.text),
        egui::Align::Min,
    );
    table_label(
        ui,
        columns.size,
        RichText::new(format_size(file.size)).color(colors.text),
        egui::Align::Max,
    );

    if eligible {
        let center = egui::pos2(row.left() + 16.0, row.center().y);
        ui.painter().circle_filled(center, 8.0, colors.marker);
        ui.painter().line_segment(
            [center - egui::vec2(0.0, 4.0), center + egui::vec2(0.0, 0.7)],
            egui::Stroke::new(1.8_f32, colors.accent_text),
        );
        ui.painter()
            .circle_filled(center + egui::vec2(0.0, 3.5), 1.0, colors.accent_text);
    }
}
