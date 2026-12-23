//! Reusable, theme-aware UI building blocks.

pub(crate) mod icons;

use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame,
    Label, Layout, Margin, Response, RichText, Sense, Shadow, Stroke, Ui,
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
        .shadow(Shadow {
            offset: [0, 5],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(if palette.dark { 38 } else { 14 }),
        })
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

/// Paint the quiet workspace backdrop behind the central panels.
///
/// The pattern is deliberately restrained: a 24px dot grid and a faint
/// localized aurora in the top-left corner. Cards and controls sit above it.
pub fn paint_workspace_backdrop(ui: &mut Ui, palette: &Palette) {
    let rect = ui.clip_rect();
    if !rect.is_positive() {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, palette.bg);

    let step = 24.0;
    let dot = with_alpha(palette.border, if palette.dark { 30 } else { 38 });
    let mut y = rect.top() + 12.0;
    while y < rect.bottom() {
        let mut x = rect.left() + 12.0;
        while x < rect.right() {
            painter.circle_filled(egui::pos2(x, y), 0.75, dot);
            x += step;
        }
        y += step;
    }

    let center = egui::pos2(rect.left() + 70.0, rect.top() + 28.0);
    for (radius, alpha) in [(460.0, 3.0), (320.0, 4.0), (200.0, 6.0)] {
        painter.circle_filled(center, radius, with_alpha(palette.accent, alpha as u8));
    }
    for (radius, alpha) in [(380.0, 3.0), (250.0, 4.0)] {
        painter.circle_filled(
            center + egui::vec2(80.0, 60.0),
            radius,
            with_alpha(palette.indigo, alpha as u8),
        );
    }

    // A faint top hairline keeps the workspace anchored without making a badge
    // out of the background.
    painter.line_segment(
        [
            egui::pos2(rect.left(), rect.top() + 1.0),
            egui::pos2(rect.right(), rect.top() + 1.0),
        ],
        Stroke::new(1.0, with_alpha(palette.accent, 20)),
    );
}

/// Blend two colours including their alpha.
pub fn mix_color(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        lerp(from.r(), to.r()),
        lerp(from.g(), to.g()),
        lerp(from.b(), to.b()),
        lerp(from.a(), to.a()),
    )
}

/// Replace a colour's alpha channel.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Smoothstep easing for short interface transitions.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Animated radar-style brand mark used in the sidebar.
pub fn brand_mark(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), Sense::hover());
    let time = ui.input(|input| input.time) as f32;
    let pulse = 0.5 + 0.5 * (time * 1.4).sin();
    let painter = ui.painter();
    painter.rect_filled(
        rect.expand(5.0),
        CornerRadius::same(15),
        with_alpha(palette.accent, (8.0 + 8.0 * pulse) as u8),
    );
    painter.rect_filled(rect, CornerRadius::same(11), palette.accent);
    let center = rect.center();
    painter.circle_stroke(
        center,
        10.5,
        Stroke::new(1.4, with_alpha(palette.on_accent, 210)),
    );
    painter.circle_filled(center, 2.0, palette.on_accent);
    let angle = time * 0.9;
    let direction = egui::vec2(angle.cos(), angle.sin());
    painter.line_segment(
        [center + direction * 5.0, center + direction * 11.0],
        Stroke::new(1.3, palette.on_accent),
    );
    for (dx, dy) in [(0.0, -14.0), (14.0, 0.0), (0.0, 14.0), (-14.0, 0.0)] {
        let edge = center + egui::vec2(dx, dy);
        let direction = egui::vec2(dx, dy).normalized();
        painter.line_segment(
            [edge - direction * 3.0, edge],
            Stroke::new(1.0, with_alpha(palette.on_accent, 170)),
        );
    }
    ui.ctx().request_repaint_after(Duration::from_millis(180));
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
            .size(9.5)
            .color(palette.faint)
            .family(FontFamily::Monospace)
            .strong(),
    );
}

/// One-line card title with optional glyph.
pub fn card_title(ui: &mut Ui, palette: &Palette, icon: &str, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        icons::icon_badge(ui, palette, icon, 24.0);
        ui.label(
            RichText::new(title)
                .size(13.0)
                .color(palette.title)
                .strong(),
        );
    });
}

/// Card title where the title label is itself a click target for the card's primary action.
pub fn card_title_clickable(ui: &mut Ui, palette: &Palette, icon: &str, title: &str) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        icons::icon_badge(ui, palette, icon, 24.0);
        ui.add(
            Label::new(
                RichText::new(title)
                    .size(13.0)
                    .color(palette.title)
                    .strong(),
            )
            .sense(Sense::click()),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
    })
    .inner
}

/// Compact, low-contrast text action. The arrow sits muted and brightens on hover.
pub fn text_link(ui: &mut Ui, palette: &Palette, label: &str) -> Response {
    let font = FontId::proportional(11.0);
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), palette.muted)
        .size()
        .x;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(text_width + 18.0, 20.0), Sense::click());
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.15);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            font,
            mix_color(palette.muted, palette.text, hover),
        );
        let arrow = egui::Rect::from_center_size(rect.right_center(), egui::vec2(10.0, 10.0));
        icons::paint_name(
            painter,
            arrow,
            "arrow",
            with_alpha(palette.faint, (150.0 + 95.0 * hover) as u8),
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Compact icon + label button used in the top bar. The icon is a native badge,
/// not a Unicode glyph.
pub fn icon_text_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: &str,
    label: &str,
    shortcut: Option<&str>,
    active: bool,
) -> Response {
    let frame = Frame::new()
        .fill(if active {
            palette.accent_soft
        } else {
            palette.elevated
        })
        .stroke(Stroke::new(
            1.0,
            if active {
                palette.accent
            } else {
                palette.border
            },
        ))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                icons::icon_badge(ui, palette, icon, 22.0);
                ui.label(RichText::new(label).size(12.0).color(if active {
                    palette.text
                } else {
                    palette.muted
                }));
                if let Some(shortcut) = shortcut {
                    ui.label(
                        RichText::new(shortcut)
                            .size(9.5)
                            .color(palette.faint)
                            .family(FontFamily::Monospace),
                    );
                }
            });
        });
    let response = ui.interact(
        frame.response.rect,
        frame.response.id.with("icon_text_click"),
        Sense::click(),
    );
    if response.hovered() {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(8),
            Stroke::new(1.0, with_alpha(palette.accent, 110)),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// Small neutral action chip used for lightweight create/open actions.
pub fn chip_button(ui: &mut Ui, palette: &Palette, label: &str) -> Response {
    ui.add(
        Button::new(RichText::new(label).size(10.5).color(palette.muted))
            .fill(palette.elevated)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(6))
            .min_size(egui::vec2(0.0, 24.0)),
    )
}

/// Square icon action for the assistant composer and other compact controls.
pub fn icon_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: &str,
    tooltip: &str,
    active: bool,
    enabled: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(28.0, 28.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hover = if enabled && response.hovered() {
        1.0
    } else {
        0.0
    };
    let background = if active {
        palette.accent
    } else if hover > 0.5 {
        palette.hover
    } else {
        palette.elevated
    };
    let border = if active {
        palette.accent
    } else {
        palette.border
    };
    let tint = if active {
        palette.on_accent
    } else if enabled {
        palette.text
    } else {
        palette.faint
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), background);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    icons::paint_name(painter, rect.shrink(7.0), icon, tint);
    if enabled {
        response.on_hover_text(tooltip)
    } else {
        response
    }
}

/// Show a standard card and add a quiet animated accent border while hovered.
pub fn hover_card<R>(
    ui: &mut Ui,
    palette: &Palette,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let response = card(palette).show(ui, add_contents);
    let hover = ui.ctx().animate_bool_with_time(
        response.response.id.with("card_hover"),
        response.response.hovered(),
        0.15,
    );
    if hover > 0.01 {
        ui.painter().rect_stroke(
            response.response.rect,
            CornerRadius::same(12),
            Stroke::new(1.0, with_alpha(palette.accent, (112.0 * hover) as u8)),
            egui::StrokeKind::Inside,
        );
    }
    paint_card_highlight(ui, response.response.rect, palette);
    response
}

/// A subtle inner top highlight used on all cards.
pub(crate) fn paint_card_highlight(ui: &Ui, rect: egui::Rect, palette: &Palette) {
    // A very quiet top-down lift over the solid card fill approximates the
    // 0E1620 -> 0A1017 material without adding a gradient-shader dependency.
    let top = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 14.0));
    ui.painter().rect_filled(
        top,
        CornerRadius {
            nw: 12,
            ne: 12,
            sw: 0,
            se: 0,
        },
        Color32::from_white_alpha(6),
    );
    for (offset, height, alpha) in [(14.0, 16.0, 4u8), (30.0, 16.0, 2u8), (46.0, 14.0, 1u8)] {
        let band = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + offset),
            egui::pos2(rect.right(), rect.top() + offset + height),
        );
        ui.painter()
            .rect_filled(band, 0, Color32::from_white_alpha(alpha));
    }
    let alpha = if palette.dark { 20 } else { 10 };
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 12.0, rect.top() + 1.0),
            egui::pos2(rect.right() - 12.0, rect.top() + 1.0),
        ],
        Stroke::new(1.0, with_alpha(palette.text, alpha)),
    );
}

/// Small rounded metadata pill.
pub fn pill(ui: &mut Ui, text: &str, foreground: Color32, background: Color32) {
    Frame::new()
        .fill(background)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).color(foreground));
        });
}

/// Add a whole-card click target on top of a hover card. Used only where every
/// inner action already has the same destination.
pub fn card_click(ui: &mut Ui, response: &Response, palette: &Palette) -> bool {
    let click = ui.interact(
        response.rect,
        response.id.with("card_click"),
        Sense::click(),
    );
    let hover =
        ui.ctx()
            .animate_bool_with_time(click.id.with("card_hover_click"), click.hovered(), 0.15);
    if hover > 0.01 {
        ui.painter().rect_stroke(
            response.rect,
            CornerRadius::same(12),
            Stroke::new(1.0, with_alpha(palette.accent, (112.0 * hover) as u8)),
            egui::StrokeKind::Inside,
        );
    }
    click.clicked()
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

/// Slim 6px progress track with no leading knob or minimum-fill artefact.
pub fn slim_progress(ui: &mut Ui, palette: &Palette, ratio: f32, color: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), palette.elevated);
    let ratio = ratio.clamp(0.0, 1.0);
    if ratio > 0.0 {
        let fill =
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * ratio, rect.height()));
        painter.rect_filled(fill, CornerRadius::same(3), color);
    }
}

/// Slim track with one muted/active dot per milestone. A 0/1 project shows one
/// muted dot, never the default ProgressBar's large leading cap.
pub fn milestone_track(
    ui: &mut Ui,
    palette: &Palette,
    completed: usize,
    total: usize,
    color: Color32,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), Sense::hover());
    let track = egui::Rect::from_center_size(rect.center(), egui::vec2(width, 6.0));
    let painter = ui.painter();
    painter.rect_filled(track, CornerRadius::same(3), palette.elevated);
    let ratio = if total == 0 {
        0.0
    } else {
        (completed.min(total) as f32) / (total as f32)
    };
    if ratio > 0.0 {
        let fill =
            egui::Rect::from_min_size(track.min, egui::vec2(track.width() * ratio, track.height()));
        painter.rect_filled(fill, CornerRadius::same(3), color);
    }
    if total > 0 {
        for index in 0..total {
            let x = track.left() + track.width() * (index as f32 + 0.5) / (total as f32);
            let center = egui::pos2(x, track.center().y);
            let active = index < completed;
            painter.circle_filled(center, 3.6, if active { color } else { palette.elevated });
            painter.circle_stroke(
                center,
                3.6,
                Stroke::new(1.0, if active { color } else { palette.border_strong }),
            );
        }
    }
}

/// Draw a checkable circle for a task.
pub fn task_checkbox(ui: &mut Ui, completed: bool, palette: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
    let center = rect.center();
    if completed {
        ui.painter().circle_filled(center, 8.5, palette.accent);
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
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), Sense::click());
    let selected_t = ui.ctx().animate_bool_with_time(
        ui.scope_id().with(("nav_selected", label)),
        selected,
        0.20,
    );
    let hover_t = ui.ctx().animate_bool_with_time(
        ui.scope_id().with(("nav_hover", label)),
        response.hovered(),
        0.14,
    );

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if hover_t > 0.01 {
            painter.rect_filled(
                rect,
                CornerRadius::same(10),
                with_alpha(palette.elevated, (255.0 * hover_t) as u8),
            );
        }
        if selected_t > 0.01 {
            painter.rect_filled(
                rect,
                CornerRadius::same(10),
                with_alpha(
                    palette.accent,
                    (palette.accent_soft.a() as f32 * selected_t) as u8,
                ),
            );
        }

        let bar_height = 20.0 * selected_t;
        if bar_height > 0.5 {
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(rect.left() + 3.5, rect.center().y - bar_height / 2.0),
                    egui::vec2(3.0, bar_height),
                ),
                CornerRadius::same(2),
                with_alpha(palette.accent, (255.0 * selected_t) as u8),
            );
        }

        let shift = 1.2 * hover_t;
        let badge = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 7.0 + shift, rect.center().y - 12.0),
            egui::vec2(24.0, 24.0),
        );
        icons::paint_badge(painter, badge, icon, palette);
        let label_color = mix_color(palette.muted, palette.text, selected_t.max(hover_t));
        painter.text(
            rect.left_center() + egui::vec2(42.0 + shift, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.5),
            label_color,
        );

        if let Some(marker_color) = marker {
            painter.circle_filled(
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
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::click());
    let selected_t = ui.ctx().animate_bool_with_time(
        ui.scope_id().with(("filter_selected", label)),
        selected,
        0.18,
    );
    let hover_t = ui.ctx().animate_bool_with_time(
        ui.scope_id().with(("filter_hover", label)),
        response.hovered(),
        0.12,
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if hover_t > 0.01 {
            painter.rect_filled(
                rect,
                CornerRadius::same(8),
                with_alpha(palette.elevated, (255.0 * hover_t) as u8),
            );
        }
        if selected_t > 0.01 {
            painter.rect_filled(
                rect,
                CornerRadius::same(8),
                with_alpha(
                    palette.accent,
                    (palette.accent_soft.a() as f32 * selected_t) as u8,
                ),
            );
            let bar_height = 16.0 * selected_t;
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(rect.left() + 3.0, rect.center().y - bar_height / 2.0),
                    egui::vec2(2.5, bar_height),
                ),
                CornerRadius::same(2),
                with_alpha(palette.accent, (255.0 * selected_t) as u8),
            );
        }
        let color = mix_color(palette.muted, palette.text, selected_t.max(hover_t));
        if let Some(dot) = dot {
            painter.circle_filled(rect.left_center() + egui::vec2(13.0, 0.0), 3.2, dot);
        }
        let left_padding = if dot.is_some() { 23.0 } else { 10.0 };
        painter.text(
            rect.left_center() + egui::vec2(left_padding, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.8),
            color,
        );
        if let Some(count) = count {
            painter.text(
                rect.right_center() - egui::vec2(9.0, 0.0),
                Align2::RIGHT_CENTER,
                count.to_string(),
                FontId::proportional(11.0),
                mix_color(palette.muted, palette.accent, selected_t),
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
        icons::icon_badge(ui, palette, icon, 48.0);
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(15.0).color(palette.text).strong());
        ui.add_space(2.0);
        ui.label(RichText::new(body).size(12.5).color(palette.muted));
    });
    ui.add_space(18.0);
}

/// Small muted label above a form field.
pub fn field_label(ui: &mut Ui, palette: &Palette, label: &str) {
    ui.label(RichText::new(label).size(12.0).color(palette.muted));
}

/// Header used inside modal dialogs. Returns a close-button response.
pub fn modal_header(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    subtitle: Option<&str>,
) -> Response {
    let mut close_response = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(18.0).color(palette.text).strong());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_mix_and_alpha_is_preserved() {
        let mixed = mix_color(
            Color32::from_rgb(0, 0, 0),
            Color32::from_rgb(255, 255, 255),
            0.5,
        );
        assert_eq!((mixed.r(), mixed.g(), mixed.b()), (128, 128, 128));
        let solid = with_alpha(Color32::from_rgb(10, 20, 30), 255);
        assert_eq!(solid.to_srgba_unmultiplied(), [10, 20, 30, 255]);
        let transparent = with_alpha(Color32::from_rgb(10, 20, 30), 44);
        assert_eq!(transparent.a(), 44);
    }

    #[test]
    fn ease_in_out_is_bounded_and_centred() {
        assert_eq!(ease_in_out(-1.0), 0.0);
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert_eq!(ease_in_out(2.0), 1.0);
        assert!((ease_in_out(0.5) - 0.5).abs() < f32::EPSILON);
    }
}
