//! Native vector icon painter and tinted icon badges.
//!
//! Short glyph keys in the module registry are never drawn as text. Every key
//! maps to a small Lucide-style drawing made from rounded strokes and shapes.

use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke, Ui};

use crate::theme::Palette;

use Painter as P;

/// Resolve a registry glyph or semantic name to a native icon name.
pub fn name_for(icon: &str) -> &str {
    match icon {
        "⌂" => "home",
        "✓" => "check",
        "▦" => "calendar",
        "♡" => "heart",
        "◉" => "kitchen",
        "◈" => "projects",
        "▣" => "inventory",
        "✎" => "journal",
        "✦" | "✧" => "sparkles",
        "⚙" => "settings",
        "◷" => "timer",
        "◎" | "⊙" => "goal",
        "!" => "pantry",
        "≡" => "activity",
        "▤" => "overview",
        "→" => "upcoming",
        "☰" => "list",
        "◇" => "focus",
        "⏰" => "bell",
        "✕" => "close",
        "➤" => "send",
        "🎙" => "mic",
        "■" => "stop",
        other => other,
    }
}

/// Semantic tint for an icon badge.
pub fn tint(icon: &str, palette: &Palette) -> Color32 {
    match name_for(icon) {
        "timer" | "goal" => palette.amber,
        "journal" | "sparkles" | "ai" => palette.indigo,
        "calendar" | "upcoming" | "inventory" => palette.sky,
        "meal" | "kitchen" | "pantry" | "alert" => palette.coral,
        "heart" | "wellness" | "rhythm" => palette.rose,
        "settings" => palette.muted,
        _ => palette.accent,
    }
}

/// Draw a tinted rounded badge with a native icon.
pub fn paint_badge(painter: &P, rect: Rect, icon: &str, palette: &Palette) {
    let name = name_for(icon);
    let tint = tint(icon, palette);
    let radius = (rect.height() * 0.33).round().clamp(0.0, 255.0) as u8;
    painter.rect_filled(
        rect,
        CornerRadius::same(radius),
        with_alpha(tint, if palette.dark { 28 } else { 20 }),
    );
    let inset = rect.height() * 0.26;
    paint_name(painter, rect.shrink(inset), name, tint);
}

/// Allocate and draw a badge in the current layout.
pub fn icon_badge(ui: &mut Ui, palette: &Palette, icon: &str, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    paint_badge(ui.painter(), rect, icon, palette);
    response
}

/// Draw a native icon into a rect, without a badge background.
pub fn paint_name(painter: &P, rect: Rect, name: &str, color: Color32) {
    let stroke = 1.75;
    let line = |a: (f32, f32), b: (f32, f32)| line(painter, rect, a, b, color, stroke);
    let rect_stroke = |x: f32, y: f32, w: f32, h: f32| {
        painter.rect_stroke(
            rect_from(rect, x, y, w, h),
            CornerRadius::same(2),
            Stroke::new(stroke, color),
            egui::StrokeKind::Inside,
        );
    };
    let circle = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(
            rect_pos(rect, x, y),
            r * rect.width(),
            Stroke::new(stroke, color),
        );
    };
    let dot = |x: f32, y: f32, r: f32| {
        painter.circle_filled(rect_pos(rect, x, y), r * rect.width(), color);
    };

    match name {
        "home" => {
            line((0.14, 0.46), (0.50, 0.14));
            line((0.50, 0.14), (0.86, 0.46));
            line((0.24, 0.44), (0.24, 0.85));
            line((0.76, 0.44), (0.76, 0.85));
            line((0.24, 0.85), (0.76, 0.85));
            line((0.44, 0.85), (0.44, 0.62));
            line((0.56, 0.85), (0.56, 0.62));
            line((0.44, 0.62), (0.56, 0.62));
        }
        "check" => {
            line((0.18, 0.53), (0.42, 0.77));
            line((0.42, 0.77), (0.83, 0.24));
        }
        "calendar" => {
            rect_stroke(0.15, 0.23, 0.70, 0.64);
            line((0.15, 0.38), (0.85, 0.38));
            line((0.32, 0.12), (0.32, 0.30));
            line((0.68, 0.12), (0.68, 0.30));
            dot(0.34, 0.55, 0.035);
            dot(0.58, 0.55, 0.035);
            dot(0.34, 0.72, 0.035);
        }
        "heart" => {
            circle(0.34, 0.38, 0.18);
            circle(0.66, 0.38, 0.18);
            line((0.19, 0.46), (0.50, 0.83));
            line((0.81, 0.46), (0.50, 0.83));
        }
        "kitchen" | "meal" => {
            line((0.32, 0.16), (0.32, 0.84));
            line((0.20, 0.16), (0.20, 0.36));
            line((0.44, 0.16), (0.44, 0.36));
            line((0.20, 0.36), (0.44, 0.36));
            line((0.70, 0.16), (0.70, 0.84));
            line((0.70, 0.16), (0.82, 0.34));
            line((0.82, 0.34), (0.70, 0.44));
        }
        "projects" => {
            line((0.14, 0.35), (0.40, 0.35));
            line((0.40, 0.35), (0.48, 0.24));
            line((0.48, 0.24), (0.85, 0.24));
            line((0.85, 0.24), (0.85, 0.82));
            line((0.85, 0.82), (0.14, 0.82));
            line((0.14, 0.82), (0.14, 0.35));
        }
        "inventory" => {
            rect_stroke(0.14, 0.28, 0.72, 0.58);
            line((0.14, 0.44), (0.86, 0.44));
            line((0.50, 0.28), (0.50, 0.37));
            line((0.34, 0.58), (0.66, 0.58));
        }
        "journal" => {
            rect_stroke(0.22, 0.15, 0.56, 0.70);
            line((0.35, 0.15), (0.35, 0.85));
            line((0.45, 0.52), (0.68, 0.52));
            line((0.45, 0.64), (0.68, 0.64));
        }
        "sparkles" => {
            line((0.50, 0.14), (0.50, 0.44));
            line((0.36, 0.29), (0.64, 0.29));
            line((0.50, 0.58), (0.50, 0.86));
            line((0.38, 0.72), (0.62, 0.72));
            dot(0.78, 0.18, 0.035);
            dot(0.22, 0.76, 0.028);
        }
        "settings" => {
            line((0.16, 0.33), (0.84, 0.33));
            line((0.16, 0.50), (0.84, 0.50));
            line((0.16, 0.67), (0.84, 0.67));
            circle(0.35, 0.33, 0.055);
            circle(0.66, 0.50, 0.055);
            circle(0.46, 0.67, 0.055);
        }
        "timer" => {
            circle(0.50, 0.56, 0.32);
            line((0.50, 0.56), (0.50, 0.36));
            line((0.50, 0.56), (0.65, 0.64));
            line((0.42, 0.12), (0.58, 0.12));
            line((0.50, 0.12), (0.50, 0.24));
        }
        "goal" => {
            circle(0.50, 0.50, 0.34);
            circle(0.50, 0.50, 0.20);
            dot(0.50, 0.50, 0.065);
        }
        "focus" => {
            circle(0.50, 0.50, 0.26);
            line((0.50, 0.12), (0.50, 0.30));
            line((0.50, 0.70), (0.50, 0.88));
            line((0.12, 0.50), (0.30, 0.50));
            line((0.70, 0.50), (0.88, 0.50));
            dot(0.50, 0.50, 0.05);
        }
        "tasks" => {
            rect_stroke(0.16, 0.18, 0.68, 0.64);
            line((0.32, 0.50), (0.46, 0.64));
            line((0.46, 0.64), (0.70, 0.34));
        }
        "upcoming" => {
            line((0.14, 0.50), (0.82, 0.50));
            line((0.82, 0.50), (0.20, 0.20));
            line((0.82, 0.50), (0.20, 0.80));
        }
        "overview" | "list" => {
            dot(0.18, 0.30, 0.035);
            dot(0.18, 0.50, 0.035);
            dot(0.18, 0.70, 0.035);
            line((0.34, 0.30), (0.84, 0.30));
            line((0.34, 0.50), (0.84, 0.50));
            line((0.34, 0.70), (0.84, 0.70));
        }
        "activity" | "rhythm" => {
            line((0.12, 0.55), (0.30, 0.55));
            line((0.30, 0.55), (0.40, 0.25));
            line((0.40, 0.25), (0.55, 0.76));
            line((0.55, 0.76), (0.65, 0.55));
            line((0.65, 0.55), (0.88, 0.55));
        }
        "pantry" | "alert" => {
            rect_stroke(0.16, 0.24, 0.68, 0.62);
            line((0.16, 0.24), (0.50, 0.42));
            line((0.84, 0.24), (0.50, 0.42));
            line((0.50, 0.42), (0.50, 0.86));
        }
        "capture" => {
            line((0.50, 0.18), (0.50, 0.82));
            line((0.18, 0.50), (0.82, 0.50));
        }
        "send" => {
            line((0.18, 0.52), (0.82, 0.18));
            line((0.82, 0.18), (0.55, 0.84));
            line((0.55, 0.84), (0.42, 0.56));
            line((0.42, 0.56), (0.18, 0.52));
        }
        "mic" => {
            rect_stroke(0.40, 0.14, 0.20, 0.40);
            line((0.30, 0.54), (0.50, 0.74));
            line((0.70, 0.54), (0.50, 0.74));
            line((0.50, 0.74), (0.50, 0.86));
            line((0.34, 0.86), (0.66, 0.86));
        }
        "stop" => {
            rect_stroke(0.28, 0.28, 0.44, 0.44);
        }
        "search" => {
            circle(0.44, 0.44, 0.28);
            line((0.65, 0.65), (0.86, 0.86));
        }
        "arrow" => {
            line((0.18, 0.50), (0.82, 0.50));
            line((0.55, 0.26), (0.82, 0.50));
            line((0.55, 0.74), (0.82, 0.50));
        }
        "bell" => {
            line((0.18, 0.70), (0.30, 0.58));
            line((0.30, 0.58), (0.30, 0.40));
            line((0.30, 0.40), (0.40, 0.24));
            line((0.40, 0.24), (0.60, 0.24));
            line((0.60, 0.24), (0.70, 0.40));
            line((0.70, 0.40), (0.70, 0.58));
            line((0.70, 0.58), (0.82, 0.70));
            line((0.82, 0.70), (0.82, 0.78));
            line((0.18, 0.78), (0.82, 0.78));
            line((0.18, 0.78), (0.18, 0.70));
            line((0.40, 0.88), (0.60, 0.88));
        }
        "close" => {
            line((0.22, 0.22), (0.78, 0.78));
            line((0.78, 0.22), (0.22, 0.78));
        }
        _ => {
            circle(0.50, 0.50, 0.25);
            dot(0.50, 0.50, 0.06);
        }
    }
}

fn line(painter: &P, rect: Rect, a: (f32, f32), b: (f32, f32), color: Color32, width: f32) {
    let start = rect_pos(rect, a.0, a.1);
    let end = rect_pos(rect, b.0, b.1);
    painter.line_segment([start, end], Stroke::new(width, color));
    // A tiny cap makes the stroke read as rounded at this display scale.
    painter.circle_filled(start, width * 0.5, color);
    painter.circle_filled(end, width * 0.5, color);
}

fn rect_pos(rect: Rect, x: f32, y: f32) -> Pos2 {
    egui::pos2(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

fn rect_from(rect: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_max(rect_pos(rect, x, y), rect_pos(rect, x + w, y + h))
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}
