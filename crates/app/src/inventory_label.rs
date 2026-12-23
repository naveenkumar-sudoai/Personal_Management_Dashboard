//! QR label preview and printable SVG export for inventory items.

use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Sense, Ui, vec2};
use pcc_life::InventoryItem;
use qrcode::QrCode;

/// Draw a QR code preview using egui's painter.
pub(crate) fn qr_preview(ui: &mut Ui, payload: &str, size: f32) {
    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        ui.label("This label payload is too large for a QR code.");
        return;
    };
    let modules = code.width();
    let colors = code.to_colors();
    let quiet = 4usize;
    let total = modules + quiet * 2;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    let cell = size / total as f32;
    for (index, color) in colors.iter().enumerate() {
        if *color != qrcode::Color::Dark {
            continue;
        }
        let x = (index % modules) + quiet;
        let y = (index / modules) + quiet;
        let left = rect.left() + x as f32 * cell;
        let top = rect.top() + y as f32 * cell;
        // Slight overlap avoids hairline gaps at fractional zoom levels.
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(left, top), vec2(cell + 0.35, cell + 0.35)),
            0.0,
            Color32::BLACK,
        );
    }
}

/// Build a self-contained printable SVG label with the QR code and text.
pub(crate) fn label_svg(item: &InventoryItem) -> Result<String, String> {
    let payload = item.qr_payload();
    let code = QrCode::new(payload.as_bytes()).map_err(|error| {
        format!("The inventory label is too large to encode as a QR code: {error}")
    })?;
    let modules = code.width();
    let quiet = 4usize;
    let total = modules + quiet * 2;
    let width = 640.0_f64;
    let qr_size = 500.0_f64;
    let cell = qr_size / total as f64;
    let quiet_offset = quiet as f64 * cell;
    let qr_left = (width - qr_size) / 2.0;
    let qr_top = 28.0;
    let text_lines = wrap_label_text(&item.label_text(), 38);
    let height = qr_top + qr_size + 26.0 + text_lines.len() as f64 * 28.0 + 24.0;

    let mut svg = String::new();
    svg.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\">\n"
    ));
    svg.push_str("<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n");
    svg.push_str(&format!(
        "<rect x=\"{:.2}\" y=\"{qr_top:.2}\" width=\"{qr_size:.2}\" height=\"{qr_size:.2}\" fill=\"white\"/>\n",
        qr_left
    ));
    let dark_count = code
        .to_colors()
        .iter()
        .filter(|color| **color == qrcode::Color::Dark)
        .count();
    svg.push_str(&format!(
        "<g fill=\"#000000\" data-modules=\"{dark_count}\">\n"
    ));
    for (index, color) in code.to_colors().iter().enumerate() {
        if *color != qrcode::Color::Dark {
            continue;
        }
        let x = (index % modules) as f64 * cell;
        let y = (index / modules) as f64 * cell;
        svg.push_str(&format!(
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{cell:.3}\" height=\"{cell:.3}\"/>\n",
            qr_left + quiet_offset + x,
            qr_top + quiet_offset + y
        ));
    }
    svg.push_str("</g>\n");
    let mut y = qr_top + qr_size + 44.0;
    for (index, line) in text_lines.iter().enumerate() {
        let size = if index == 0 { 24 } else { 17 };
        let weight = if index == 0 { "600" } else { "400" };
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{y:.1}\" text-anchor=\"middle\" font-family=\"DejaVu Sans, Arial, sans-serif\" font-size=\"{size}\" font-weight=\"{weight}\" fill=\"#111827\">{}</text>\n",
            width / 2.0,
            escape_xml(line)
        ));
        y += 28.0;
    }
    svg.push_str("</svg>\n");
    Ok(svg)
}

/// Write an item label to the application export directory.
pub(crate) fn export_label(item: &InventoryItem, directory: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(directory)
        .map_err(|error| format!("Create label directory {}: {error}", directory.display()))?;
    let path = directory.join(format!("inventory-label-{}.svg", item.id));
    let svg = label_svg(item)?;
    fs::write(&path, svg).map_err(|error| format!("Write label {}: {error}", path.display()))?;
    Ok(path)
}

fn wrap_label_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for source in text.lines() {
        if source.chars().count() <= width {
            lines.push(source.to_owned());
            continue;
        }
        let mut current = String::new();
        for ch in source.chars() {
            if current.chars().count() >= width {
                lines.push(std::mem::take(&mut current));
            }
            current.push(ch);
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, TimeZone, Utc};
    use pcc_life::{InventoryItem, InventoryItemId, InventoryKind};

    use super::*;

    fn item() -> InventoryItem {
        InventoryItem {
            id: InventoryItemId::new(),
            name: "Resistor & capacitor".to_owned(),
            kind: InventoryKind::Component,
            category: "Passives".to_owned(),
            description: String::new(),
            quantity: 25.0,
            unit: "pcs".to_owned(),
            location: "Drawer A".to_owned(),
            min_quantity: 5.0,
            notes: String::new(),
            manufacturer: "Yageo".to_owned(),
            model: "CFR-25".to_owned(),
            part_number: "10K-0603".to_owned(),
            package: "0603".to_owned(),
            purchase_date: Some(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()),
            purchase_price: Some(0.02),
            purchase_source: "Local shop".to_owned(),
            datasheet_url: "https://example.com/part.pdf".to_owned(),
            created_at: Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap(),
        }
    }

    #[test]
    fn svg_label_contains_qr_modules_and_escaped_text() {
        let svg = label_svg(&item()).expect("label svg");
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg"));
        assert!(svg.contains("data-modules="));
        assert!(svg.contains("Resistor &amp; capacitor"));
        assert!(svg.contains("Location: Drawer A"));
        assert!(svg.contains("Quantity: 25 pcs"));
    }

    #[test]
    fn export_writes_a_label_file() {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("inventory-label-{}", uuid::Uuid::new_v4()));
        let path = export_label(&item(), &directory).expect("export");
        assert!(path.is_file());
        assert!(fs::read_to_string(&path).expect("read").contains("<svg"));
        let _ = fs::remove_dir_all(directory);
    }
}
