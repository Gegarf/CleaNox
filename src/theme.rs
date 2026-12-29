use eframe::egui::{self, Color32};

pub(crate) struct ThemeColors {
    pub(crate) background: Color32,
    pub(crate) panel: Color32,
    pub(crate) header: Color32,
    pub(crate) accent: Color32,
    pub(crate) highlight: Color32,
    pub(crate) muted: Color32,
    pub(crate) danger: Color32,
    pub(crate) control: Color32,
    pub(crate) button_text: Color32,
    pub(crate) accent_text: Color32,
    pub(crate) text: Color32,
    pub(crate) table_header: Color32,
    pub(crate) row: Color32,
    pub(crate) error: Color32,
}

impl ThemeColors {
    pub(crate) fn new(dark: bool) -> Self {
        if dark {
            Self {
                background: Color32::from_rgb(14, 25, 35),
                panel: Color32::from_rgb(27, 45, 59),
                header: Color32::from_rgb(24, 40, 53),
                accent: Color32::from_rgb(112, 175, 216),
                highlight: Color32::from_rgb(255, 205, 91),
                muted: Color32::from_rgb(157, 180, 195),
                danger: Color32::from_rgb(220, 76, 80),
                control: Color32::from_rgb(44, 69, 91),
                button_text: Color32::WHITE,
                accent_text: Color32::from_rgb(14, 32, 45),
                text: Color32::from_rgb(226, 237, 244),
                table_header: Color32::from_rgb(19, 32, 44),
                row: Color32::from_rgb(34, 53, 68),
                error: Color32::from_rgb(252, 165, 165),
            }
        } else {
            Self {
                background: Color32::from_rgb(248, 248, 248),
                panel: Color32::WHITE,
                header: Color32::from_rgb(234, 244, 249),
                accent: Color32::from_rgb(112, 175, 216),
                highlight: Color32::from_rgb(39, 111, 148),
                muted: Color32::from_rgb(91, 107, 120),
                danger: Color32::from_rgb(190, 48, 54),
                control: Color32::from_rgb(226, 239, 246),
                button_text: Color32::from_rgb(31, 45, 57),
                accent_text: Color32::from_rgb(16, 43, 58),
                text: Color32::from_rgb(31, 45, 57),
                table_header: Color32::from_rgb(233, 242, 247),
                row: Color32::from_rgb(246, 249, 251),
                error: Color32::from_rgb(176, 38, 44),
            }
        }
    }
}

pub(crate) fn popup_frame(ctx: &egui::Context, colors: &ThemeColors, dark: bool) -> egui::Frame {
    let _ = ctx;
    egui::Frame::new()
        .fill(colors.panel)
        .stroke(egui::Stroke::new(1.0_f32, colors.control))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(12, 12))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 2,
            color: Color32::from_black_alpha(if dark { 110 } else { 45 }),
        })
}

pub(crate) fn apply_theme(ctx: &egui::Context, dark: bool) {
    let colors = ThemeColors::new(dark);
    let mut style = (*ctx.style()).clone();
    style.visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    style.visuals.panel_fill = colors.panel;
    style.visuals.window_fill = colors.panel;
    style.visuals.window_shadow = egui::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 2,
        color: Color32::from_black_alpha(if dark { 110 } else { 45 }),
    };
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);
    style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(8);
    style.visuals.widgets.noninteractive.bg_fill = colors.panel;
    style.visuals.widgets.inactive.bg_fill = colors.row;
    style.visuals.widgets.hovered.bg_fill = colors.control;
    style.visuals.widgets.active.bg_fill = colors.accent;
    style.visuals.selection.bg_fill = if dark {
        Color32::from_rgb(53, 100, 129)
    } else {
        Color32::from_rgb(188, 222, 239)
    };
    ctx.set_style(style);
}
