//! Écran « Réglages » de la carte : modèle, coffre, brief, projets, voix.
//! Chaque réglage reste un petit fichier de `~/.config/badrequest/` (voir `config`).

use eframe::egui::{self, RichText};

use crate::{brief, config, theme, vault, voice};

/// Modèles proposés en un clic ; tout autre nom se tape dans le champ.
const MODELS: [(&str, &str); 4] = [
    ("", "Par défaut"),
    ("opus", "Opus"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
];

/// Brouillon des réglages, enregistré seulement sur « Enregistrer ».
pub struct Settings {
    model: String,
    vault: String,
    hour: u32,
    projects: String,
    voice: String,
    error: Option<String>,
}

fn read(name: &str) -> String {
    config::read(name).unwrap_or_default().trim().to_string()
}

impl Settings {
    pub fn load() -> Self {
        Self {
            model: read("model"),
            vault: vault::dir().display().to_string(),
            hour: brief::hour(),
            projects: read("projects"),
            voice: read("voice"),
            error: None,
        }
    }

    fn save(&mut self) -> Result<(), String> {
        let vault = self.vault.trim();
        if !std::path::Path::new(vault).is_dir() {
            return Err(format!("Coffre introuvable : {vault}"));
        }
        let hour = self.hour.to_string();
        [
            ("model", self.model.trim()),
            ("vault", vault),
            ("brief_hour", &hour),
            ("projects", self.projects.trim()),
            ("voice", self.voice.trim()),
        ]
        .into_iter()
        .try_for_each(|(name, value)| config::write(name, value))
        .map_err(|e| format!("Réglages non enregistrés : {e}"))
    }

    /// Dessine l'écran ; `true` quand il faut le fermer (enregistré ou annulé).
    pub fn show(&mut self, ui: &mut egui::Ui) -> bool {
        let mut close = false;
        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 56.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                field(
                    ui,
                    "Modèle Claude",
                    "Utilisé pour les questions et le brief du matin.",
                );
                ui.horizontal(|ui| {
                    for (id, label) in MODELS {
                        if chip(ui, label, self.model == id).clicked() {
                            self.model = id.into();
                        }
                    }
                    ui.add_space(6.0);
                    text(ui, &mut self.model, "ou un nom complet");
                });

                field(
                    ui,
                    "Coffre Obsidian",
                    "Dossier où sont l'Inbox, le journal et la veille.",
                );
                text(ui, &mut self.vault, "/chemin/vers/le/coffre");

                field(ui, "Brief du matin", "Heure à partir de laquelle il est préparé.");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut self.hour).range(0..=23).suffix(" h"));
                });

                field(
                    ui,
                    "Projets",
                    "Dossiers de code que le brief peut lire, un par ligne.",
                );
                tile(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.projects)
                            .hint_text("~/dev/mon-projet")
                            .desired_rows(3)
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY),
                    );
                });

                field(
                    ui,
                    "Voix",
                    "Commande de synthèse vocale (texte sur l'entrée standard). Vide : muet.",
                );
                ui.horizontal(|ui| {
                    if chip(ui, "Écouter", false).clicked()
                        && let Some(mut s) = voice::say_with(&self.voice, "Salut, c'est Badrequest !")
                    {
                        std::thread::spawn(move || s.wait());
                    }
                    text(ui, &mut self.voice, "piper … | pw-play -");
                });
            });

        ui.add_space(10.0);
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).size(12.5).color(theme::RED));
        }
        ui.horizontal(|ui| {
            if chip(ui, "Enregistrer", true).clicked()
                || ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S))
            {
                match self.save() {
                    Ok(()) => close = true,
                    Err(e) => self.error = Some(e),
                }
            }
            if chip(ui, "Annuler", false).clicked() {
                close = true;
            }
        });
        close
    }
}

fn field(ui: &mut egui::Ui, title: &str, help: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(title).size(14.0).strong().color(theme::TEXT));
    ui.label(RichText::new(help).size(12.0).color(theme::SOFT));
    ui.add_space(4.0);
}

fn tile(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::TILE)
        .stroke(egui::Stroke::new(1.0, theme::BORDER))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, add);
}

fn text(ui: &mut egui::Ui, value: &mut String, hint: &str) {
    tile(ui, |ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(RichText::new(hint).color(theme::SOFT))
                .frame(egui::Frame::NONE)
                .desired_width(f32::INFINITY),
        );
    });
}

/// Pastille cliquable, allumée (accent) quand elle est choisie.
pub fn chip(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let (fill, stroke, text) = if on {
        (theme::ACCENT.gamma_multiply(0.22), theme::ACCENT, theme::TEXT)
    } else {
        (theme::TILE, theme::BORDER, theme::SOFT)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(text))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, stroke))
            .corner_radius(10.0),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}
