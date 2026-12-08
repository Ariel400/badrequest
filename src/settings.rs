//! Écran « Réglages » de la carte : assistant, coffre, brief, projets, voix.
//! Chaque réglage reste un petit fichier de `~/.config/badrequest/` (voir `config`).

use eframe::egui::{self, Key, RichText};

use crate::{
    agent, brief, config,
    theme::{self, chip, section, text_field},
    vault, voice,
};

/// Modèles Claude proposés en un clic ; tout autre nom se tape dans le champ.
const MODELS: [(&str, &str); 4] = [
    ("", "Par défaut"),
    ("opus", "Opus"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
];

#[derive(Clone, Copy, PartialEq)]
enum Provider {
    Claude,
    Gemini,
    Codex,
    Other,
}

const PROVIDERS: [(Provider, &str); 4] = [
    (Provider::Claude, "Claude"),
    (Provider::Gemini, "Gemini"),
    (Provider::Codex, "Codex · GPT"),
    (Provider::Other, "Autre commande"),
];

impl Provider {
    fn of(command: &str) -> Self {
        match command {
            "" => Self::Claude,
            agent::GEMINI => Self::Gemini,
            agent::CODEX => Self::Codex,
            _ => Self::Other,
        }
    }
}

/// Brouillon des réglages, enregistré seulement sur « Enregistrer ».
pub struct Settings {
    provider: Provider,
    model: String,
    command: String,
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
        let command = read("agent");
        Self {
            provider: Provider::of(&command),
            model: read("model"),
            command,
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
        let command = match self.provider {
            Provider::Claude => "",
            _ if self.command.trim().is_empty() => return Err("Indique la commande de l'assistant.".into()),
            _ => self.command.trim(),
        };
        let hour = self.hour.to_string();
        [
            ("agent", command),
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
        let id = egui::Id::unique("settings");
        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 44.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = theme::GAP_S;
                section(
                    ui,
                    "Assistant",
                    "Qui répond à tes questions et prépare le brief du matin.",
                );
                ui.horizontal(|ui| {
                    for (p, label) in PROVIDERS {
                        if chip(ui, label, self.provider == p).clicked() && self.provider != p {
                            self.provider = p;
                            match p {
                                Provider::Gemini => self.command = agent::GEMINI.into(),
                                Provider::Codex => self.command = agent::CODEX.into(),
                                _ => {}
                            }
                        }
                    }
                });
                ui.add_space(theme::GAP_S);
                if self.provider == Provider::Claude {
                    ui.horizontal(|ui| {
                        for (m, label) in MODELS {
                            if chip(ui, label, self.model == m).clicked() {
                                self.model = m.into();
                            }
                        }
                        ui.add_space(theme::GAP_S);
                        text_field(
                            ui,
                            id.with("model"),
                            &mut self.model,
                            "ou un nom complet",
                            theme::SIZE_FIELD,
                            1,
                        );
                    });
                } else {
                    text_field(
                        ui,
                        id.with("agent"),
                        &mut self.command,
                        "commande",
                        theme::SIZE_FIELD,
                        1,
                    );
                    ui.add_space(theme::GAP_S);
                    ui.label(
                        RichText::new(
                            "Reçoit la question sur l'entrée standard, répond sur la sortie. \
                             Le modèle se choisit dans la commande (ex. -m gemini-2.5-pro).",
                        )
                        .size(theme::SIZE_SMALL)
                        .color(theme::SOFT),
                    );
                }

                section(
                    ui,
                    "Coffre Obsidian",
                    "Dossier où sont l'Inbox, le journal et la veille.",
                );
                text_field(
                    ui,
                    id.with("vault"),
                    &mut self.vault,
                    "/chemin/vers/le/coffre",
                    theme::SIZE_FIELD,
                    1,
                );

                section(ui, "Brief du matin", "Heure à partir de laquelle il est préparé.");
                ui.horizontal(|ui| {
                    if chip(ui, "  −  ", false).clicked() {
                        self.hour = (self.hour + 23) % 24;
                    }
                    ui.label(
                        RichText::new(format!("{:02} h", self.hour))
                            .size(theme::SIZE_LABEL)
                            .color(theme::TEXT),
                    );
                    if chip(ui, "  +  ", false).clicked() {
                        self.hour = (self.hour + 1) % 24;
                    }
                });

                section(
                    ui,
                    "Projets",
                    "Dossiers de code que le brief peut lire, un par ligne.",
                );
                text_field(
                    ui,
                    id.with("projects"),
                    &mut self.projects,
                    "~/dev/mon-projet",
                    theme::SIZE_FIELD,
                    3,
                );

                section(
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
                    text_field(
                        ui,
                        id.with("voice"),
                        &mut self.voice,
                        "piper … | pw-play -",
                        theme::SIZE_FIELD,
                        1,
                    );
                });
            });

        if let Some(e) = &self.error {
            ui.add_space(theme::GAP_S);
            ui.label(RichText::new(e).size(theme::SIZE_SMALL).color(theme::RED));
        }
        ui.add_space(theme::GAP_M);
        let save_key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S));
        let action = theme::legend(ui, &[("Ctrl S", "Enregistrer"), ("Échap", "Annuler")]);
        match (save_key, action) {
            (true, _) | (_, Some(0)) => match self.save() {
                Ok(()) => true,
                Err(e) => {
                    self.error = Some(e);
                    false
                }
            },
            (_, Some(_)) => true,
            _ => false,
        }
    }
}
