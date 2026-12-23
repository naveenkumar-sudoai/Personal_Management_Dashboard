//! Visual language, palette and egui style application.

use std::collections::BTreeMap;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, Style,
    TextStyle, Theme, Visuals, style::ScrollStyle,
};
use pcc_core::{Accent, AppearanceConfig, Density, ThemeMode};

/// Semantic colors used by custom-painted UI.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Whether this is the dark palette.
    pub dark: bool,
    /// Application background.
    pub bg: Color32,
    /// Sidebar background.
    pub sidebar: Color32,
    /// Card and popup background.
    pub card: Color32,
    /// Slightly raised control background.
    pub elevated: Color32,
    /// Hover background.
    pub hover: Color32,
    /// Text input background.
    pub input_bg: Color32,
    /// Standard border.
    pub border: Color32,
    /// Stronger border or focus-adjacent border.
    pub border_strong: Color32,
    /// Primary body text.
    pub text: Color32,
    /// Card-title text.
    pub title: Color32,
    /// Strong hero and numeric values.
    pub strong: Color32,
    /// Secondary text.
    pub muted: Color32,
    /// Micro-label and eyebrow text.
    pub faint: Color32,
    /// Semantic amber for timer/goal accents.
    pub amber: Color32,
    /// Semantic indigo for journal/AI accents.
    pub indigo: Color32,
    /// Semantic sky for calendar accents.
    pub sky: Color32,
    /// Semantic coral/orange for kitchen/pantry accents.
    pub coral: Color32,
    /// Semantic rose for wellness accents.
    pub rose: Color32,
    /// Selected accent used for primary buttons and text on the active theme.
    pub accent: Color32,
    /// Translucent accent for selected backgrounds.
    pub accent_soft: Color32,
    /// Text drawn on a solid accent fill.
    pub on_accent: Color32,
    /// Positive status color.
    pub success: Color32,
    /// Warning status color.
    pub warning: Color32,
    /// Error/destructive status color.
    pub danger: Color32,
}

impl Palette {
    /// Build the active palette from configuration.
    pub fn from_appearance(appearance: &AppearanceConfig) -> Self {
        match appearance.theme {
            ThemeMode::Dark => Self::dark(appearance.accent),
            ThemeMode::Light => Self::light(appearance.accent),
        }
    }

    /// Dark palette (default).
    pub fn dark(accent: Accent) -> Self {
        let (r, g, b) = dark_accent(accent);
        Self {
            dark: true,
            bg: Color32::from_rgb(6, 9, 14),
            sidebar: Color32::from_rgb(7, 11, 17),
            card: Color32::from_rgb(11, 17, 24),
            elevated: Color32::from_rgb(20, 29, 39),
            hover: Color32::from_rgb(27, 39, 52),
            input_bg: Color32::from_rgb(8, 14, 21),
            border: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
            border_strong: Color32::from_rgba_unmultiplied(255, 255, 255, 38),
            text: Color32::from_rgb(230, 237, 243),
            title: Color32::from_rgb(203, 213, 225),
            strong: Color32::from_rgb(248, 250, 252),
            muted: Color32::from_rgb(148, 163, 184),
            faint: Color32::from_rgb(100, 116, 139),
            amber: Color32::from_rgb(251, 191, 36),
            indigo: Color32::from_rgb(129, 140, 248),
            sky: Color32::from_rgb(56, 189, 248),
            coral: Color32::from_rgb(251, 146, 60),
            rose: Color32::from_rgb(251, 113, 133),
            accent: Color32::from_rgb(r, g, b),
            accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 34),
            on_accent: Color32::from_rgb(4, 17, 15),
            success: Color32::from_rgb(16, 185, 129),
            warning: Color32::from_rgb(251, 191, 36),
            danger: Color32::from_rgb(248, 113, 113),
        }
    }

    /// Light palette.
    pub fn light(accent: Accent) -> Self {
        let (r, g, b) = light_accent(accent);
        Self {
            dark: false,
            bg: Color32::from_rgb(245, 247, 250),
            sidebar: Color32::from_rgb(251, 252, 254),
            card: Color32::WHITE,
            elevated: Color32::from_rgb(241, 245, 249),
            hover: Color32::from_rgb(230, 237, 245),
            input_bg: Color32::WHITE,
            border: Color32::from_rgb(217, 226, 236),
            border_strong: Color32::from_rgb(188, 202, 217),
            text: Color32::from_rgb(31, 41, 55),
            title: Color32::from_rgb(30, 41, 59),
            strong: Color32::from_rgb(15, 23, 42),
            muted: Color32::from_rgb(100, 116, 139),
            faint: Color32::from_rgb(100, 116, 139),
            amber: Color32::from_rgb(180, 83, 9),
            indigo: Color32::from_rgb(79, 70, 229),
            sky: Color32::from_rgb(2, 132, 199),
            coral: Color32::from_rgb(194, 65, 12),
            rose: Color32::from_rgb(190, 18, 60),
            accent: Color32::from_rgb(r, g, b),
            accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 24),
            on_accent: Color32::WHITE,
            success: Color32::from_rgb(4, 120, 87),
            warning: Color32::from_rgb(180, 83, 9),
            danger: Color32::from_rgb(185, 28, 28),
        }
    }
}

fn dark_accent(accent: Accent) -> (u8, u8, u8) {
    match accent {
        Accent::Teal => (45, 212, 191),
        Accent::Blue => (96, 165, 250),
        Accent::Violet => (167, 139, 250),
        Accent::Amber => (251, 191, 36),
        Accent::Rose => (251, 113, 133),
    }
}

fn light_accent(accent: Accent) -> (u8, u8, u8) {
    match accent {
        Accent::Teal => (15, 118, 110),
        Accent::Blue => (37, 99, 235),
        Accent::Violet => (109, 40, 217),
        Accent::Amber => (180, 83, 9),
        Accent::Rose => (190, 18, 60),
    }
}

/// Apply the complete theme to the egui context.
pub fn apply(ctx: &Context, appearance: &AppearanceConfig) {
    let dark = build_style(ThemeMode::Dark, appearance);
    let light = build_style(ThemeMode::Light, appearance);
    ctx.set_style_of(Theme::Dark, dark);
    ctx.set_style_of(Theme::Light, light);
    ctx.set_theme(match appearance.theme {
        ThemeMode::Dark => Theme::Dark,
        ThemeMode::Light => Theme::Light,
    });
}

fn build_style(theme: ThemeMode, appearance: &AppearanceConfig) -> Style {
    let palette = match theme {
        ThemeMode::Dark => Palette::dark(appearance.accent),
        ThemeMode::Light => Palette::light(appearance.accent),
    };
    let compact = appearance.density == Density::Compact;
    let dark = palette.dark;

    let mut style = Style {
        visuals: match theme {
            ThemeMode::Dark => Visuals::dark(),
            ThemeMode::Light => Visuals::light(),
        },
        animation_time: 0.16,
        ..Default::default()
    };
    style.spacing.item_spacing = if compact {
        egui::vec2(8.0, 6.0)
    } else {
        egui::vec2(10.0, 8.0)
    };
    style.spacing.button_padding = if compact {
        egui::vec2(9.0, 5.0)
    } else {
        egui::vec2(12.0, 7.0)
    };
    style.spacing.interact_size = if compact {
        egui::vec2(38.0, 28.0)
    } else {
        egui::vec2(40.0, 34.0)
    };
    style.spacing.window_margin = if compact {
        Margin::symmetric(12, 10)
    } else {
        Margin::symmetric(16, 14)
    };
    style.spacing.menu_margin = Margin::symmetric(8, 8);
    style.spacing.indent = if compact { 16.0 } else { 20.0 };
    let mut scroll = ScrollStyle::floating();
    scroll.bar_width = 8.0;
    scroll.floating_width = 4.0;
    scroll.floating_allocated_width = 4.0;
    scroll.handle_min_length = 28.0;
    scroll.bar_inner_margin = 6.0;
    scroll.dormant_background_opacity = 0.0;
    scroll.dormant_handle_opacity = 0.22;
    scroll.active_background_opacity = 0.0;
    scroll.active_handle_opacity = 0.55;
    scroll.interact_background_opacity = 0.10;
    scroll.interact_handle_opacity = 0.95;
    style.spacing.scroll = scroll;

    let body = if compact { 13.5 } else { 14.0 };
    let heading = if compact { 22.0 } else { 24.0 };
    style.text_styles = BTreeMap::from([
        (
            TextStyle::Heading,
            FontId::new(heading, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(body, FontFamily::Proportional)),
        (
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        ),
        (
            TextStyle::Button,
            FontId::new(body - 0.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        ),
    ]);

    let mut visuals = style.visuals;
    visuals.dark_mode = dark;
    visuals.override_text_color = Some(palette.text);
    visuals.weak_text_color = Some(palette.muted);
    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.card;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.window_shadow = Shadow {
        offset: [0, 6],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 75 } else { 30 }),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 55 } else { 22 }),
    };
    visuals.extreme_bg_color = palette.input_bg;
    visuals.faint_bg_color = palette.elevated;
    visuals.text_edit_bg_color = Some(palette.input_bg);
    visuals.selection.bg_fill = palette.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.danger;
    visuals.code.bg_color = palette.elevated;

    visuals.widgets.noninteractive.bg_fill = palette.card;
    visuals.widgets.noninteractive.weak_bg_fill = palette.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = palette.elevated;
    visuals.widgets.inactive.weak_bg_fill = palette.elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = palette.hover;
    visuals.widgets.hovered.weak_bg_fill = palette.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, palette.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, palette.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = palette.card;
    visuals.widgets.open.weak_bg_fill = palette.card;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette.border_strong);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);

    style.visuals = visuals;
    style
}

/// Generate a small application icon without an external asset pipeline.
pub fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    let mut rgba = vec![0_u8; (SIZE * SIZE * 4) as usize];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut red = 0.0_f32;
            let mut green = 0.0_f32;
            let mut blue = 0.0_f32;
            let mut alpha = 0.0_f32;

            for sample_y in 0..2 {
                for sample_x in 0..2 {
                    let px = (x as f32 + (sample_x as f32 + 0.5) / 2.0) / SIZE as f32 * 2.0 - 1.0;
                    let py = (y as f32 + (sample_y as f32 + 0.5) / 2.0) / SIZE as f32 * 2.0 - 1.0;
                    let (sample_r, sample_g, sample_b, sample_a) = icon_pixel(px, py);
                    red += sample_r * sample_a;
                    green += sample_g * sample_a;
                    blue += sample_b * sample_a;
                    alpha += sample_a;
                }
            }

            alpha /= 4.0;
            if alpha > 0.001 {
                red /= alpha * 4.0;
                green /= alpha * 4.0;
                blue /= alpha * 4.0;
            }

            let index = ((y * SIZE + x) * 4) as usize;
            rgba[index] = (red.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[index + 1] = (green.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[index + 2] = (blue.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[index + 3] = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }

    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

fn icon_pixel(x: f32, y: f32) -> (f32, f32, f32, f32) {
    // Rounded dark square backdrop.
    let rounded = rounded_square_sdf(x, y, 0.82, 0.26);
    if rounded > 0.015 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let mut color = (0.055, 0.085, 0.122, 1.0);
    let ring_distance = ((x * x + y * y).sqrt() - 0.48).abs();
    if ring_distance < 0.075 {
        color = (0.176, 0.83, 0.75, 1.0);
    }
    if x.abs() + y.abs() < 0.26 {
        color = (0.91, 0.97, 0.95, 1.0);
    }
    color
}

fn rounded_square_sdf(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let qx = x.abs() - (half - radius);
    let qy = y.abs() - (half - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}
