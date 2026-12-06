//! Reusable widgets built on top of the theme tokens.
//!
//! Phase 0 only provides a palette preview; the full component set lands in
//! Phase 5.

use egui::{Color32, RichText, Ui, vec2};

use crate::Palette;

/// Render a row of color swatches for the given palette.
pub fn palette_row(ui: &mut Ui, palette: Palette) {
    ui.horizontal_wrapped(|ui| {
        for (name, color) in [
            ("primary", palette.primary),
            ("primary container", palette.primary_container),
            ("surface", palette.surface),
            ("surface variant", palette.surface_variant),
            ("outline", palette.outline),
            ("error", palette.error),
            ("success", palette.success),
        ] {
            swatch(ui, name, color);
        }
    });
}

fn swatch(ui: &mut Ui, name: &str, color: Color32) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(72.0, 40.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(12), color);
        ui.label(RichText::new(name).size(11.0));
    });
}
