//! Système de design : interface sobre façon menu de console (ardoise profonde, verre,
//! un seul accent). Trois couches : couleurs, mesures (texte, rayons, espaces), puis
//! les composants partagés par la carte et les réglages. Aucune autre partie de
//! l'interface ne choisit ses couleurs ou ses tailles elle-même.

use eframe::egui::{self, Color32, RichText};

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

// Texte
pub const SIZE_TITLE: f32 = 17.0;
pub const SIZE_HEADING: f32 = 20.0;
pub const SIZE_LABEL: f32 = 14.0;
pub const SIZE_INPUT: f32 = 18.0;
pub const SIZE_FIELD: f32 = 14.0;
pub const SIZE_SMALL: f32 = 12.5;
pub const SIZE_KEY: f32 = 12.0;

// Rayons : carte > champs et tuiles > pastilles > touches
pub const RADIUS_CARD: u8 = 20;
pub const RADIUS_TILE: u8 = 12;
pub const RADIUS_CHIP: u8 = 10;
pub const RADIUS_KEY: u8 = 6;

/// Hauteurs maximales des zones qui défilent (au-delà, la carte ne grandit plus).
pub const CHAT_SCROLL: f32 = 380.0;
pub const SETTINGS_SCROLL: f32 = 640.0;

/// Hauteur commune des pastilles et des champs compacts.
pub const CONTROL_HEIGHT: f32 = 32.0;

// Espaces
pub const GAP_S: f32 = 6.0;
pub const GAP_M: f32 = 12.0;
pub const GAP_L: f32 = 18.0;

/// La carte elle-même : verre, filet, grand rayon.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(GLASS)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(RADIUS_CARD)
        .inner_margin(egui::Margin::symmetric(22, 18))
}

/// Tuile posée sur la carte (réponses, champs).
pub fn tile(fill: Color32, stroke: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(RADIUS_TILE)
        .inner_margin(egui::Margin::symmetric(14, 10))
}

/// Champ de texte dans sa tuile, dont le filet s'allume (accent) au focus.
/// `rows` > 1 : champ multiligne.
pub fn text_field(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut String,
    hint: &str,
    size: f32,
    rows: usize,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let focus = ctx.animate_bool_with_time(id, ctx.memory(|m| m.has_focus(id)), TRANSITION);
    let stroke = lerp_color(BORDER, ACCENT, focus);
    let mut frame = tile(TILE, stroke);
    frame.stroke.width = 1.0 + focus * 0.5;
    if size < SIZE_INPUT {
        frame.inner_margin.top = 7; // champ compact : même hauteur que les pastilles
        frame.inner_margin.bottom = 7;
    }
    frame
        .show(ui, |ui| {
            let edit = if rows > 1 {
                egui::TextEdit::multiline(value).desired_rows(rows)
            } else {
                egui::TextEdit::singleline(value)
            };
            ui.add(
                edit.id(id)
                    .hint_text(RichText::new(hint).color(SOFT))
                    .font(egui::FontId::proportional(size))
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner
}

/// Pastille cliquable, allumée (accent) quand elle est choisie.
pub fn chip(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let (fill, stroke, text) = if on {
        (ACCENT.gamma_multiply(0.22), ACCENT, TEXT)
    } else {
        (TILE, BORDER, SOFT)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(SIZE_SMALL).color(text))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, stroke))
            .corner_radius(RADIUS_CHIP)
            .min_size(egui::vec2(0.0, CONTROL_HEIGHT)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Titre de section avec une ligne d'aide dessous.
pub fn section(ui: &mut egui::Ui, title: &str, help: &str) {
    ui.add_space(GAP_L);
    ui.label(RichText::new(title).size(SIZE_LABEL).strong().color(TEXT));
    ui.label(RichText::new(help).size(SIZE_SMALL).color(SOFT));
    ui.add_space(GAP_S);
}

/// Poids d'une entrée de la barre d'actions.
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Normal,
    /// L'action principale du moment : touche allumée (accent).
    Primary,
    /// Indisponible pour l'instant (rien à envoyer…) : estompée, sans effet.
    Off,
}

/// Touche de clavier dessinée, comme les invites de bouton des menus de console.
pub fn keycap(ui: &mut egui::Ui, key: &str, tone: Tone) {
    let (fill, stroke, text) = match tone {
        Tone::Primary => (ACCENT, ACCENT, WHITE),
        Tone::Normal => (TILE_HI, BORDER, TEXT),
        Tone::Off => (TILE, BORDER, SOFT.gamma_multiply(0.6)),
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(RADIUS_KEY)
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(key).size(SIZE_KEY).strong().color(text));
        });
}

/// Barre d'actions façon console : « touche + action », chaque entrée est cliquable et
/// nommée pour les lecteurs d'écran. Renvoie l'indice de l'entrée cliquée.
pub fn legend(ui: &mut egui::Ui, items: &[(&str, &str, Tone)]) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        // `available_width` ne diminue pas dans une ligne qui se replie : on compte nous-mêmes
        let row = ui.available_width();
        let mut used = 0.0;
        for (i, &(key, action, tone)) in items.iter().enumerate() {
            // une entrée ne se coupe pas : on passe à la ligne si elle ne tient plus
            let width = |text: &str, size| {
                ui.painter()
                    .layout_no_wrap(text.into(), egui::FontId::proportional(size), TEXT)
                    .size()
                    .x
            };
            let need = width(key, SIZE_KEY + 0.5) + 14.0 + GAP_S + width(action, SIZE_SMALL) + 2.0;
            if i > 0 && used + GAP_M + need > row {
                ui.end_row();
                used = 0.0;
            } else if i > 0 {
                ui.add_space(GAP_M);
                used += GAP_M;
            }
            used += need;
            let label = if tone == Tone::Off {
                SOFT.gamma_multiply(0.6)
            } else if tone == Tone::Primary {
                TEXT
            } else {
                SOFT
            };
            let r = ui
                .scope(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP_S;
                    ui.horizontal(|ui| {
                        keycap(ui, key, tone);
                        ui.label(RichText::new(action).size(SIZE_SMALL).color(label));
                    })
                    .response
                })
                .inner
                .interact(if tone == Tone::Off {
                    egui::Sense::hover()
                } else {
                    egui::Sense::click()
                });
            r.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, tone != Tone::Off, format!("{action} ({key})"))
            });
            if tone != Tone::Off && r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                ui.painter().rect_stroke(
                    r.rect.expand(3.0),
                    RADIUS_KEY,
                    egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.6)),
                    egui::StrokeKind::Outside,
                );
            }
            if r.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    Color32::from(egui::Rgba::from(a) * (1.0 - t) + egui::Rgba::from(b) * t)
}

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
