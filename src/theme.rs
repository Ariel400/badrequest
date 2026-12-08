//! Palette et style : interface sobre façon menu de console (ardoise profonde, verre,
//! un seul accent), et couleurs de l'avatar.

use eframe::egui::{self, Color32};

/// Fond de la carte : ardoise profonde légèrement translucide, effet verre.
pub const GLASS: Color32 = Color32::from_rgba_premultiplied(12, 16, 26, 242);
/// Tuiles et champ de saisie posés sur la carte.
pub const TILE: Color32 = Color32::from_rgba_premultiplied(14, 14, 14, 14);
pub const TILE_HI: Color32 = Color32::from_rgba_premultiplied(24, 24, 24, 24);
/// Filets clairs très discrets.
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);

pub const TEXT: Color32 = Color32::from_rgb(241, 245, 249);
/// Corps des réponses, un ton sous `TEXT` pour que le gras (en blanc) ressorte.
pub const BODY: Color32 = Color32::from_rgb(203, 213, 225);
/// Texte secondaire (contraste > 4,5:1 sur la carte).
pub const SOFT: Color32 = Color32::from_rgb(148, 163, 184);
/// L'unique couleur d'accent : focus, sélection, liens, activité.
pub const ACCENT: Color32 = Color32::from_rgb(76, 141, 255);
pub const ONLINE: Color32 = Color32::from_rgb(34, 197, 94);
pub const RED: Color32 = Color32::from_rgb(248, 113, 113);

/// Corps de Badrequest.
pub const CORAL: Color32 = Color32::from_rgb(240, 153, 123);
/// Yeux et bouche.
pub const EYE: Color32 = Color32::from_rgb(30, 30, 36);
/// Contours et membres, façon cartoon rétro.
pub const INK: Color32 = Color32::from_rgb(28, 26, 30);
/// Liseré clair autour des membres : lisibles même sur un fond d'écran sombre.
pub const RIM: Color32 = Color32::from_rgb(250, 246, 238);
pub const WHITE: Color32 = Color32::WHITE;

/// Durée des transitions (focus, survol).
pub const TRANSITION: f32 = 0.2;

/// Applique le thème sombre « console » aux widgets egui (dont le rendu Markdown).
pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = GLASS;
    // texte normal en TEXT, texte en gras plus lumineux (egui n'a pas de graisse « bold »)
    v.widgets.noninteractive.fg_stroke.color = BODY;
    v.widgets.inactive.fg_stroke.color = BODY;
    v.widgets.active.fg_stroke.color = WHITE;
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.45);
    v.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    v.text_cursor.stroke = egui::Stroke::new(2.0, ACCENT);
    v.extreme_bg_color = TILE_HI; // blocs de code
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    ctx.set_visuals(v);
}
