use eframe::egui::{self, Color32, Rounding};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub bg: Color32,
    pub terminal_bg: Color32,
    pub header: Color32,
    pub panel: Color32,
    pub widget_bg: Color32,
    pub field: Color32,
    pub fg: Color32,
    pub title: Color32,
    pub secondary: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub warning: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::nz_os()
    }
}

impl Theme {
    pub fn nz_os() -> Self {
        Self {
            bg: Color32::from_rgb(36, 38, 42),
            terminal_bg: Color32::from_rgb(8, 8, 10),
            header: Color32::from_rgb(24, 25, 28),
            panel: Color32::from_rgb(14, 15, 17),
            widget_bg: Color32::from_rgb(30, 32, 36),
            field: Color32::from_rgb(10, 10, 12),
            fg: Color32::from_rgb(236, 238, 242),
            title: Color32::from_rgb(255, 255, 255),
            secondary: Color32::from_rgb(162, 167, 176),
            accent: Color32::from_rgb(236, 238, 242),
            accent_text: Color32::from_rgb(10, 10, 12),
            hover: Color32::from_rgb(54, 57, 64),
            border: Color32::from_rgb(214, 218, 224),
            warning: Color32::from_rgb(255, 95, 95),
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.override_font_id = Some(egui::FontId::new(13.0, egui::FontFamily::Monospace));

        let mut visuals = egui::Visuals::dark();
        let r = Rounding::ZERO;

        visuals.window_rounding = r;
        visuals.menu_rounding = r;

        visuals.panel_fill = self.bg;
        visuals.window_fill = self.panel;
        visuals.extreme_bg_color = self.field;
        visuals.override_text_color = Some(self.fg);
        visuals.selection.bg_fill = self.accent;
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, self.accent_text);

        visuals.widgets.noninteractive.rounding = r;
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, self.border);

        visuals.widgets.inactive.rounding = r;
        visuals.widgets.inactive.bg_fill = self.widget_bg;
        visuals.widgets.inactive.weak_bg_fill = self.panel;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, self.border);

        visuals.widgets.hovered.rounding = r;
        visuals.widgets.hovered.bg_fill = self.hover;
        visuals.widgets.hovered.weak_bg_fill = self.hover;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, self.accent);

        visuals.widgets.active.rounding = r;
        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, self.accent);

        visuals.widgets.open.rounding = r;

        style.visuals = visuals;
        ctx.set_style(style);
    }
}