//! Cross-platform, fully matte Nexyra dark theme (eframe/egui 0.37).
//! Montserrat static SemiBold/Bold faces are instantiated at BUILD TIME from
//! Google's OFL variable font. No fonts are fetched at application runtime.
//! A separate, owner-licensed Nexyra Display font can be supplied for headings;
//! otherwise static Montserrat Bold is used, never a faux branded font.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, TextStyle};
use std::sync::Arc;
include!(concat!(env!("OUT_DIR"), "/nexyra_embedded_fonts.rs"));

// Logical points, scaled by the OS; all text increased by three from v0.4.8.
pub const TITLE_PX: f32 = 29.0;
pub const BODY_PX: f32 = 21.0;
pub const BUTTON_PX: f32 = 20.0;
pub const SMALL_PX: f32 = 18.0;

// Solid matte surfaces. No glowing, translucent, textured or gradient layers.
pub const MATTE_BG: Color32 = Color32::from_rgb(19, 16, 30);
pub const MATTE_HEADER: Color32 = Color32::from_rgb(25, 20, 40);
pub const MATTE_PANEL: Color32 = Color32::from_rgb(34, 28, 51);
pub const MATTE_PANEL_ALT: Color32 = Color32::from_rgb(42, 34, 63);
pub const MATTE_INPUT: Color32 = Color32::from_rgb(48, 41, 68);
pub const MATTE_BORDER: Color32 = Color32::from_rgb(88, 81, 113);
pub const INK: Color32 = Color32::from_rgb(249, 249, 255);
pub const MUTED: Color32 = Color32::from_rgb(212, 216, 233);
pub const WARNING: Color32 = Color32::from_rgb(255, 180, 175);
pub const SUCCESS: Color32 = Color32::from_rgb(153, 241, 209);
pub const ACCENT: Color32 = Color32::from_rgb(26, 85, 200);
pub const CYAN: Color32 = Color32::from_rgb(52, 221, 231);

pub fn title_family() -> FontFamily { FontFamily::Name("NexyraDisplay".into()) }
pub fn title_font() -> FontId { FontId::new(TITLE_PX, title_family()) }
pub fn uppercase_title(text: &str) -> String { text.to_uppercase() }

pub fn heading(ui: &mut egui::Ui, text: &str) { title_label(ui, text, INK); }
pub fn title_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(RichText::new(uppercase_title(text)).font(title_font()).color(color));
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(semibold) = MONTSERRAT_SEMIBOLD_FONT {
        fonts.font_data.insert("montserrat-semibold".into(), Arc::new(FontData::from_static(semibold)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "montserrat-semibold".into());
    }
    if let Some(bold) = MONTSERRAT_BOLD_FONT {
        fonts.font_data.insert("montserrat-bold".into(), Arc::new(FontData::from_static(bold)));
    }
    let mut title_faces = Vec::<String>::new();
    if let Some(brand) = NEXYRA_DISPLAY_FONT {
        fonts.font_data.insert("nexyra-display".into(), Arc::new(FontData::from_static(brand)));
        title_faces.push("nexyra-display".into());
    }
    if MONTSERRAT_BOLD_FONT.is_some() { title_faces.push("montserrat-bold".into()); }
    if MONTSERRAT_SEMIBOLD_FONT.is_some() { title_faces.push("montserrat-semibold".into()); }
    for face in fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default() {
        if !title_faces.contains(&face) { title_faces.push(face); }
    }
    fonts.families.insert(title_family(), title_faces);
    ctx.set_fonts(fonts);

    let text_styles: std::collections::BTreeMap<TextStyle, FontId> = [
        (TextStyle::Heading, title_font()),
        (TextStyle::Body, FontId::new(BODY_PX, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(BUTTON_PX, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(SMALL_PX, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(BUTTON_PX, FontFamily::Monospace)),
    ].into();

    ctx.all_styles_mut(move |style| {
        style.text_styles = text_styles.clone();
        style.spacing.item_spacing = egui::vec2(13.0, 15.0);
        style.spacing.interact_size.y = 53.0;
        style.spacing.button_padding = egui::vec2(19.0, 12.0);
        let mut v = egui::Visuals::dark();
        v.panel_fill = MATTE_BG;
        v.window_fill = MATTE_PANEL;
        v.extreme_bg_color = MATTE_INPUT;
        v.faint_bg_color = MATTE_PANEL_ALT;
        v.weak_text_color = Some(MUTED);
        v.override_text_color = None; // preserve explicit white text on buttons.
        v.hyperlink_color = CYAN;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke.color = INK;
        v.widgets.noninteractive.bg_fill = MATTE_PANEL;
        v.widgets.noninteractive.fg_stroke.color = INK;
        v.widgets.noninteractive.bg_stroke.color = MATTE_BORDER;
        v.widgets.inactive.bg_fill = MATTE_INPUT;
        v.widgets.inactive.fg_stroke.color = INK;
        v.widgets.inactive.bg_stroke.color = MATTE_BORDER;
        v.widgets.hovered.bg_fill = MATTE_PANEL_ALT;
        v.widgets.hovered.fg_stroke.color = INK;
        v.widgets.hovered.bg_stroke.color = CYAN;
        v.widgets.active.bg_fill = ACCENT;
        v.widgets.active.fg_stroke.color = INK;
        v.widgets.active.bg_stroke.color = CYAN;
        style.visuals = v;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_are_always_uppercase() {
        assert_eq!(uppercase_title("Saved passwords"), "SAVED PASSWORDS");
        assert_eq!(uppercase_title("Nexyra Passw"), "NEXYRA PASSW");
    }
    #[test]
    fn v050_type_scale_and_contrast_surfaces() {
        assert_eq!((TITLE_PX, BODY_PX, BUTTON_PX, SMALL_PX), (29.0, 21.0, 20.0, 18.0));
        assert_ne!(MATTE_BG, MATTE_PANEL);
        assert_ne!(INK, MUTED);
    }
}
