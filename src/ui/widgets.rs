use super::themes::Theme;
use eframe::egui::{self, Color32, Rounding, Vec2};

pub fn titlebar_button(
    ui: &mut egui::Ui,
    size: Vec2,
    theme: &Theme,
    is_close: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if is_close {
            if response.is_pointer_button_down_on() {
                Color32::from_rgb(190, 20, 35)
            } else if response.hovered() {
                Color32::from_rgb(232, 17, 35)
            } else {
                Color32::TRANSPARENT
            }
        } else if response.hovered() || response.is_pointer_button_down_on() {
            theme.accent
        } else {
            Color32::TRANSPARENT
        };

        let fg = if is_close && (response.hovered() || response.is_pointer_button_down_on()) {
            Color32::WHITE
        } else if !is_close && (response.hovered() || response.is_pointer_button_down_on()) {
            theme.accent_text
        } else {
            theme.secondary
        };

        let painter = ui.painter();
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, Rounding::ZERO, bg);
        }

        let c = rect.center();
        let stroke = egui::Stroke::new(1.2_f32, fg);
        if is_close {
            let d = 4.5;
            painter.line_segment(
                [egui::Pos2::new(c.x - d, c.y - d), egui::Pos2::new(c.x + d, c.y + d)],
                stroke,
            );
            painter.line_segment(
                [egui::Pos2::new(c.x + d, c.y - d), egui::Pos2::new(c.x - d, c.y + d)],
                stroke,
            );
        } else {
            painter.line_segment(
                [egui::Pos2::new(c.x - 5.0, c.y), egui::Pos2::new(c.x + 5.0, c.y)],
                stroke,
            );
        }
    }
    response
}

pub fn archive_pick_button(ui: &mut egui::Ui, size: Vec2, theme: &Theme) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let inverted = response.hovered() || response.is_pointer_button_down_on();
        let bg = if inverted { theme.accent } else { theme.panel };
        let icon_color = if inverted {
            theme.accent_text
        } else {
            theme.secondary
        };

        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::ZERO, bg);
        painter.rect_stroke(
            rect,
            Rounding::ZERO,
            egui::Stroke::new(1.0_f32, theme.border),
        );

        let c = rect.center();
        let box_rect = egui::Rect::from_center_size(c, Vec2::new(14.0, 13.0));
        painter.rect_stroke(
            box_rect,
            Rounding::ZERO,
            egui::Stroke::new(1.4_f32, icon_color),
        );
        painter.line_segment(
            [egui::Pos2::new(c.x - 7.0, c.y - 2.0), egui::Pos2::new(c.x + 7.0, c.y - 2.0)],
            egui::Stroke::new(1.2_f32, icon_color),
        );
        painter.rect_filled(
            egui::Rect::from_center_size(egui::Pos2::new(c.x, c.y + 2.0), Vec2::new(3.0, 4.0)),
            Rounding::ZERO,
            icon_color,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn folder_button(ui: &mut egui::Ui, size: Vec2, theme: &Theme) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let inverted = response.hovered() || response.is_pointer_button_down_on();
        let bg = if inverted { theme.accent } else { theme.panel };
        let icon_color = if inverted {
            theme.accent_text
        } else {
            theme.secondary
        };

        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::ZERO, bg);
        painter.rect_stroke(
            rect,
            Rounding::ZERO,
            egui::Stroke::new(1.0_f32, theme.border),
        );

        let c = rect.center();
        let tab = egui::Rect::from_min_max(
            egui::Pos2::new(c.x - 8.0, c.y - 6.5),
            egui::Pos2::new(c.x - 1.0, c.y - 3.0),
        );
        let body = egui::Rect::from_min_max(
            egui::Pos2::new(c.x - 8.0, c.y - 4.0),
            egui::Pos2::new(c.x + 8.0, c.y + 6.5),
        );
        painter.rect_filled(tab, Rounding::ZERO, icon_color);
        painter.rect_filled(body, Rounding::ZERO, icon_color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
