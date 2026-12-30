use eframe::egui::{self, Color32, Rect};

pub(super) fn paint_about_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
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

pub(super) fn paint_gear_icon(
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

pub(super) fn paint_theme_icon(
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

pub(super) fn paint_folder_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let points = [
        (2.0, 6.0),
        (13.0, 6.0),
        (17.0, 10.0),
        (32.0, 10.0),
        (32.0, 26.0),
        (2.0, 26.0),
    ]
    .map(|(x, y)| rect.min + egui::vec2(x, y));
    painter.add(egui::Shape::closed_line(
        points.to_vec(),
        egui::Stroke::new(1.6_f32, color),
    ));
}
