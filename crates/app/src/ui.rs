//! Reusable, theme-aware UI building blocks.

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin,
    Response, RichText, Sense, Shadow, Stroke, Ui,
};
use pcc_core::ModuleStatus;

use crate::theme::Palette;

/// Standard card frame.
pub fn card(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 14))
}

/// Modal dialog frame with a little more elevation than a card.
pub fn modal_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.border_strong))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(20, 18))
        .shadow(Shadow {
            offset: [0, 8],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(if palette.dark { 90 } else { 35 }),
        })
}

/// Sidebar frame.
pub fn sidebar_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.sidebar)
        .inner_margin(Margin::symmetric(12, 14))
}

/// Top bar frame.
pub fn topbar_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.bg)
        .inner_margin(Margin::symmetric(22, 12))
}

/// Base central panel frame.
pub fn content_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.bg)
        .inner_margin(Margin::symmetric(24, 20))
}

/// Full-width primary action button.
pub fn primary_button(ui: &mut Ui, palette: &Palette, label: &str) -> Response {
    ui.add(
        Button::new(RichText::new(label).color(palette.on_accent).size(13.0))
            .fill(palette.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(egui::vec2(0.0, 34.0)),
    )
}

/// Destructive full-width action button.
pub fn danger_button(ui: &mut Ui, palette: &Palette, label: &str) -> Response {
    ui.add(
        Button::new(RichText::new(label).color(Color32::WHITE).size(13.0))
            .fill(palette.danger)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(egui::vec2(0.0, 34.0)),
    )
}

/// Secondary outlined button.
pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    ui.add(Button::new(RichText::new(label).size(13.0)).min_size(egui::vec2(0.0, 32.0)))
}

/// Uppercase section label used above groups of cards.
pub fn section_label(ui: &mut Ui, palette: &Palette, label: &str) {
    ui.label(
        RichText::new(label.to_ascii_uppercase())
            .size(10.5)
            .color(palette.muted)
            .strong(),
    );
}

/// One-line card title with optional glyph.
pub fn card_title(ui: &mut Ui, palette: &Palette, icon: &str, title: &str) {
    ui.label(
        RichText::new(format!("{icon}  {title}"))
            .size(15.0)
            .color(palette.text)
            .strong(),
    );
}

/// Small rounded metadata pill.
pub fn pill(ui: &mut Ui, text: &str, foreground: Color32, background: Color32) {
    Frame::new()
        .fill(background)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).color(foreground));
        });
}

/// Parse a stored `#RRGGBB` list color, returning a safe fallback on bad data.
pub fn parse_hex_color(value: &str, fallback: Color32) -> Color32 {
    let value = value.trim();
    if value.len() != 7 || !value.starts_with('#') {
        return fallback;
    }
    let Ok(red) = u8::from_str_radix(&value[1..3], 16) else {
        return fallback;
    };
    let Ok(green) = u8::from_str_radix(&value[3..5], 16) else {
        return fallback;
    };
    let Ok(blue) = u8::from_str_radix(&value[5..7], 16) else {
        return fallback;
    };
    Color32::from_rgb(red, green, blue)
}

/// Draw a checkable circle for a task.
pub fn task_checkbox(ui: &mut Ui, completed: bool, palette: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
    let center = rect.center();
    if completed {
        ui.painter()
            .circle_filled(center, 8.5, palette.accent);
        let check = Stroke::new(1.8, palette.on_accent);
        ui.painter().line_segment(
            [
                center + egui::vec2(-4.0, 0.2),
                center + egui::vec2(-1.2, 3.0),
            ],
            check,
        );
        ui.painter().line_segment(
            [
                center + egui::vec2(-1.2, 3.0),
                center + egui::vec2(4.2, -3.0),
            ],
            check,
        );
    } else {
        let color = if response.hovered() {
            palette.accent
        } else {
            palette.muted
        };
        ui.painter()
            .circle_stroke(center, 7.8, Stroke::new(1.4, color));
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if completed {
            "Reopen task"
        } else {
            "Complete task"
        })
}

/// Sidebar navigation item. The returned response can receive a tooltip.
pub fn nav_item(
    ui: &mut Ui,
    palette: &Palette,
    icon: &str,
    label: &str,
    selected: bool,
    marker: Option<Color32>,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let fill = if selected {
            palette.accent_soft
        } else if response.hovered() {
            palette.elevated
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(9), fill);
        }

        let text_color = if selected {
            palette.accent
        } else if response.hovered() {
            palette.text
        } else {
            palette.muted
        };
        ui.painter().text(
            rect.left_center() + egui::vec2(16.0, 0.0),
            Align2::LEFT_CENTER,
            icon,
            FontId::proportional(14.5),
            text_color,
        );
        ui.painter().text(
            rect.left_center() + egui::vec2(44.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.5),
            if selected { palette.text } else { text_color },
        );

        if let Some(marker_color) = marker {
            ui.painter().circle_filled(
                rect.right_center() - egui::vec2(14.0, 0.0),
                2.4,
                marker_color,
            );
        }
    }

    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Compact navigation row used inside the Planning view switcher.
pub fn filter_item(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    count: Option<u32>,
    selected: bool,
) -> Response {
    filter_item_with_dot(ui, palette, label, count, selected, None)
}

/// Compact navigation row with an optional color dot.
pub fn filter_item_with_dot(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    count: Option<u32>,
    selected: bool,
    dot: Option<Color32>,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 31.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            palette.accent_soft
        } else if response.hovered() {
            palette.elevated
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(7), fill);
        }
        let color = if selected {
            palette.accent
        } else if response.hovered() {
            palette.text
        } else {
            palette.muted
        };
        if let Some(dot) = dot {
            ui.painter().circle_filled(
                rect.left_center() + egui::vec2(13.0, 0.0),
                3.2,
                dot,
            );
        }
        let left_padding = if dot.is_some() { 23.0 } else { 9.0 };
        ui.painter().text(
            rect.left_center() + egui::vec2(left_padding, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.8),
            color,
        );
        if let Some(count) = count {
            ui.painter().text(
                rect.right_center() - egui::vec2(9.0, 0.0),
                Align2::RIGHT_CENTER,
                count.to_string(),
                FontId::proportional(11.0),
                if selected { palette.accent } else { palette.muted },
            );
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// An honest status marker color for a module.
pub fn status_marker_color(status: ModuleStatus, palette: &Palette) -> Option<Color32> {
    match status {
        ModuleStatus::Available => None,
        ModuleStatus::Partial => Some(palette.accent),
        ModuleStatus::Planned => Some(palette.muted),
    }
}

/// Centered empty state.
pub fn empty_state(ui: &mut Ui, palette: &Palette, icon: &str, title: &str, body: &str) {
    ui.add_space(18.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 23.0, palette.elevated);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(20.0),
            palette.accent,
        );
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(15.0).color(palette.text).strong());
        ui.add_space(2.0);
        ui.label(
            RichText::new(body)
                .size(12.5)
                .color(palette.muted),
        );
    });
    ui.add_space(18.0);
}

/// Small muted label above a form field.
pub fn field_label(ui: &mut Ui, palette: &Palette, label: &str) {
    ui.label(RichText::new(label).size(12.0).color(palette.muted));
}

/// Header used inside modal dialogs. Returns a close-button response.
pub fn modal_header(ui: &mut Ui, palette: &Palette, title: &str, subtitle: Option<&str>) -> Response {
    let mut close_response = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(18.0)
                    .color(palette.text)
                    .strong(),
            );
            if let Some(subtitle) = subtitle {
                ui.label(RichText::new(subtitle).size(12.0).color(palette.muted));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let response = ui.add(
                Button::new(RichText::new("✕").size(14.0).color(palette.muted))
                    .frame(false)
                    .corner_radius(CornerRadius::same(6)),
            );
            close_response = Some(response);
        });
    });
    close_response.unwrap_or_else(|| ui.allocate_response(egui::Vec2::ZERO, Sense::hover()))
}
