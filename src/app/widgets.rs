//! Small reusable egui widgets and card helpers shared by the app module.

use eframe::egui::{self, Color32, RichText, Stroke};

use super::ThemePalette;

pub(super) fn material_card(
    ui: &mut egui::Ui,
    colors: ThemePalette,
    title: &str,
    subtitle: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::group(ui.style())
        .fill(colors.card)
        .stroke(Stroke::new(1.0, colors.card_border))
        .rounding(egui::Rounding::same(16.0))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.label(RichText::new(title).size(24.0).strong().color(colors.title));
            ui.add_space(4.0);
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(13.0).color(colors.muted));
                ui.add_space(14.0);
            } else {
                ui.add_space(8.0);
            }
            add_contents(ui);
        });
}

pub(super) fn field(
    ui: &mut egui::Ui,
    colors: ThemePalette,
    label: &str,
    hint: &str,
    value: &mut String,
) {
    ui.label(RichText::new(label).size(13.0).strong().color(colors.text));
    ui.add_space(6.0);
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
}

pub(super) fn chip(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::group(ui.style())
        .fill(bg)
        .stroke(Stroke::NONE)
        .rounding(egui::Rounding::same(999.0))
        .inner_margin(egui::Margin::symmetric(12.0, 6.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).strong().color(fg));
        });
}

pub(super) fn primary_button(
    ui: &mut egui::Ui,
    colors: ThemePalette,
    text: &str,
) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
            .fill(colors.primary)
            .stroke(Stroke::NONE)
            .min_size(egui::vec2(132.0, 40.0)),
    )
}

pub(super) fn secondary_button(
    ui: &mut egui::Ui,
    colors: ThemePalette,
    text: &str,
) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).strong().color(colors.title))
            .fill(colors.primary_soft)
            .stroke(Stroke::NONE)
            .min_size(egui::vec2(132.0, 40.0)),
    )
}

pub(super) fn toolbar_primary_button(colors: ThemePalette, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
        .fill(colors.primary)
        .stroke(Stroke::NONE)
        .min_size(egui::vec2(110.0, 34.0))
}

pub(super) fn toolbar_secondary_button(colors: ThemePalette, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong().color(colors.title))
        .fill(colors.primary_soft)
        .stroke(Stroke::NONE)
        .min_size(egui::vec2(110.0, 34.0))
}

pub(super) fn drive_selector_button(
    colors: ThemePalette,
    text: &str,
    selected: bool,
) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong().color(if selected {
        Color32::WHITE
    } else {
        colors.title
    }))
    .fill(if selected {
        colors.primary
    } else {
        colors.surface
    })
    .stroke(Stroke::new(
        1.0,
        if selected {
            colors.primary
        } else {
            colors.card_border
        },
    ))
    .min_size(egui::vec2(54.0, 34.0))
}

pub(super) fn view_toggle_button(
    colors: ThemePalette,
    text: &str,
    selected: bool,
) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong().color(if selected {
        Color32::WHITE
    } else {
        colors.title
    }))
    .fill(if selected {
        colors.primary
    } else {
        colors.primary_soft
    })
    .stroke(Stroke::NONE)
    .min_size(egui::vec2(92.0, 34.0))
}
