//! Material 3-inspired design tokens and widgets for m18c.
//!
//! This is deliberately small for Phase 0. It establishes the token layer and
//! a few primitives; the full component set grows in Phase 5.

#![forbid(unsafe_code)]

use egui::{
    Color32, CornerRadius, Response, RichText, Stroke, Ui, WidgetText, style::WidgetVisuals, vec2,
};

pub mod widgets;

/// Theme mode for the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
}

impl ThemeMode {
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

/// Material 3 color roles used by the app.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub surface: Color32,
    pub surface_variant: Color32,
    pub on_surface: Color32,
    pub outline: Color32,
    pub error: Color32,
    pub success: Color32,
}

impl Palette {
    #[must_use]
    pub const fn light() -> Self {
        Self {
            primary: Color32::from_rgb(0x67, 0x50, 0xA4),
            on_primary: Color32::WHITE,
            primary_container: Color32::from_rgb(0xEA, 0xDD, 0xFF),
            on_primary_container: Color32::from_rgb(0x21, 0x00, 0x5D),
            surface: Color32::from_rgb(0xFE, 0xF7, 0xFF),
            surface_variant: Color32::from_rgb(0xE7, 0xE0, 0xEC),
            on_surface: Color32::from_rgb(0x1D, 0x1B, 0x20),
            outline: Color32::from_rgb(0x79, 0x74, 0x7E),
            error: Color32::from_rgb(0xB3, 0x26, 0x1E),
            success: Color32::from_rgb(0x2E, 0x7D, 0x32),
        }
    }

    #[must_use]
    pub const fn dark() -> Self {
        Self {
            primary: Color32::from_rgb(0xD0, 0xBC, 0xFF),
            on_primary: Color32::from_rgb(0x38, 0x1E, 0x72),
            primary_container: Color32::from_rgb(0x4F, 0x37, 0x8B),
            on_primary_container: Color32::from_rgb(0xEA, 0xDD, 0xFF),
            surface: Color32::from_rgb(0x14, 0x12, 0x18),
            surface_variant: Color32::from_rgb(0x49, 0x45, 0x4F),
            on_surface: Color32::from_rgb(0xE6, 0xE1, 0xE9),
            outline: Color32::from_rgb(0x93, 0x8F, 0x99),
            error: Color32::from_rgb(0xF2, 0xB8, 0xB4),
            success: Color32::from_rgb(0x9C, 0xD6, 0x9E),
        }
    }

    #[must_use]
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }
}

/// Apply the M3-inspired theme to an egui context.
pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    let palette = Palette::for_mode(mode);
    let mut visuals = if mode.is_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = palette.surface;
    visuals.window_fill = palette.surface;
    visuals.extreme_bg_color = palette.surface_variant;
    visuals.faint_bg_color = palette.surface_variant;
    visuals.override_text_color = Some(palette.on_surface);
    visuals.hyperlink_color = palette.primary;
    visuals.selection.bg_fill = palette.primary;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_primary);

    style_widget(
        &mut visuals.widgets.noninteractive,
        palette,
        palette.surface,
    );
    style_widget(
        &mut visuals.widgets.inactive,
        palette,
        palette.surface_variant,
    );
    style_widget(
        &mut visuals.widgets.hovered,
        palette,
        palette.primary_container,
    );
    style_widget(&mut visuals.widgets.active, palette, palette.primary);
    style_widget(
        &mut visuals.widgets.open,
        palette,
        palette.primary_container,
    );

    ctx.set_theme(match mode {
        ThemeMode::Light => egui::ThemePreference::Light,
        ThemeMode::Dark => egui::ThemePreference::Dark,
    });
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(16.0, 8.0);
        // Touch-friendly default target, following the 48dp guideline.
        style.spacing.interact_size = vec2(48.0, 40.0);
    });
}

fn style_widget(widget: &mut WidgetVisuals, palette: Palette, fill: Color32) {
    widget.bg_fill = fill;
    widget.weak_bg_fill = fill;
    widget.bg_stroke = Stroke::new(1.0, palette.outline);
    widget.corner_radius = CornerRadius::same(12);
    widget.fg_stroke = Stroke::new(1.0, palette.on_surface);
}

/// Primary color of the current theme.
#[must_use]
pub fn primary(ui: &Ui) -> Color32 {
    ui.visuals().selection.bg_fill
}

/// Surface variant color of the current theme.
#[must_use]
pub fn surface_variant(ui: &Ui) -> Color32 {
    ui.visuals().faint_bg_color
}

/// A filled, pill-shaped primary button.
pub fn filled_button(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    let primary = primary(ui);
    ui.add(
        egui::Button::new(text.into().color(Color32::WHITE))
            .fill(primary)
            .corner_radius(CornerRadius::same(20))
            .min_size(vec2(120.0, 40.0)),
    )
}

/// An outlined button.
pub fn outlined_button(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    let outline = ui.visuals().widgets.noninteractive.bg_stroke.color;
    ui.add(
        egui::Button::new(text)
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, outline))
            .corner_radius(CornerRadius::same(20))
            .min_size(vec2(112.0, 40.0)),
    )
}

/// A tonal chip.
pub fn chip(ui: &mut Ui, text: impl Into<String>) -> Response {
    let fill = surface_variant(ui);
    ui.add(
        egui::Button::new(RichText::new(text.into()).size(13.0))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(0.0, 32.0)),
    )
}

/// A card-like frame.
pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::new()
        .fill(surface_variant(ui))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(16))
        .show(ui, add_contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_toggle_round_trip() {
        assert_eq!(ThemeMode::Light.toggled(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.toggled(), ThemeMode::Light);
    }

    #[test]
    fn palettes_are_opaque() {
        for palette in [Palette::light(), Palette::dark()] {
            assert_eq!(palette.surface.a(), 255);
            assert_eq!(palette.primary.a(), 255);
        }
    }
}
