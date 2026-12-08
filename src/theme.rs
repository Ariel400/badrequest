//! Palette commune à l'avatar et à la fenêtre.

use eframe::egui::Color32;

/// Fond de la carte, et couleur des yeux / de la bouche de l'avatar.
pub const CARD: Color32 = Color32::from_rgb(30, 30, 36);
pub const CARD_BORDER: Color32 = Color32::from_rgb(64, 64, 76);
pub const TEXT: Color32 = Color32::from_rgb(225, 225, 232);
pub const SOFT: Color32 = Color32::from_rgb(150, 150, 165);
pub const DIM: Color32 = Color32::from_rgb(110, 110, 125);
pub const RED: Color32 = Color32::from_rgb(235, 110, 110);

/// Corps de Badrequest.
pub const CORAL: Color32 = Color32::from_rgb(240, 153, 123);
/// Contours et membres, façon cartoon rétro.
pub const INK: Color32 = Color32::from_rgb(28, 26, 30);
/// Liseré clair autour des membres : lisibles même sur un fond d'écran sombre.
pub const RIM: Color32 = Color32::from_rgb(250, 246, 238);
pub const WHITE: Color32 = Color32::WHITE;
