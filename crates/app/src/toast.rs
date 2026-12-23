//! Transient operation messages.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Context, FontId, Frame, RichText};

use crate::app::PccApp;
use crate::sound::SoundEffect;
use crate::state::{Toast, ToastKind};

impl PccApp {
    pub(crate) fn tick_toast(&mut self, ctx: &Context) {
        let now = Instant::now();
        if let Some(toast) = &self.toast
            && let Some(expires_at) = toast.expires_at
            && now >= expires_at
        {
            self.toast = None;
        }
        if let Some(toast) = &self.toast
            && let Some(expires_at) = toast.expires_at
        {
            ctx.request_repaint_after(expires_at.saturating_duration_since(now));
        }
    }

    pub(crate) fn toast(&mut self, kind: ToastKind, message: impl Into<String>) {
        let seconds = match kind {
            ToastKind::Success => 4,
            ToastKind::Error => 9,
            ToastKind::Info => 5,
        };
        if matches!(kind, ToastKind::Error) {
            self.play_sound(SoundEffect::Error);
        }
        let now = Instant::now();
        self.toast = Some(Toast {
            kind,
            message: message.into(),
            shown_at: now,
            expires_at: Some(now + Duration::from_secs(seconds)),
        });
    }

    pub(crate) fn show_toast(&mut self, ctx: &Context) {
        let Some(toast) = self.toast.clone() else {
            return;
        };
        let palette = self.palette();
        let (foreground, background, icon) = match toast.kind {
            ToastKind::Success => (palette.success, palette.elevated, "✓"),
            ToastKind::Error => (palette.danger, palette.elevated, "!"),
            ToastKind::Info => (palette.accent, palette.elevated, "i"),
        };
        let now = Instant::now();
        let fade_in =
            ((now.saturating_duration_since(toast.shown_at)).as_secs_f32() / 0.18).clamp(0.0, 1.0);
        let fade_out = toast
            .expires_at
            .map(|expires| {
                (expires.saturating_duration_since(now).as_secs_f32() / 0.28).clamp(0.0, 1.0)
            })
            .unwrap_or(1.0);
        let alpha = fade_in.min(fade_out);
        let slide = (1.0 - fade_in) * 10.0;
        if alpha < 1.0 {
            ctx.request_repaint();
        }
        let mut dismiss = false;
        egui::Area::new(egui::Id::unique("pcc_toast"))
            .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -18.0 + slide))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                Frame::new()
                    .fill(background)
                    .stroke(egui::Stroke::new(1.0, palette.border_strong))
                    .corner_radius(egui::CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 26,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(if palette.dark { 70 } else { 25 }),
                    })
                    .show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.horizontal(|ui| {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                rect.center(),
                                10.0,
                                foreground.gamma_multiply(0.16),
                            );
                            ui.painter().text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                icon,
                                FontId::proportional(12.0),
                                foreground,
                            );
                            ui.label(RichText::new(&toast.message).size(12.0).color(palette.text));
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("✕").size(11.0).color(palette.muted),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    });
            });
        if dismiss {
            self.toast = None;
        }
    }
}
