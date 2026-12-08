//! Écran « Réglages » de la carte : assistant, coffre, brief, et en avancé projets et voix.
//! Chaque réglage reste un petit fichier de `~/.config/badrequest/` (voir `config`).

use eframe::egui::{self, Key, RichText};

use crate::{
    agent::{self, Pending},
    brief, config,
    theme::{self, Tone, chip, section, text_field},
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

/// Champ concerné par une erreur, pour l'afficher juste en dessous.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Assistant,
    Vault,
    Save,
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
    advanced: bool,
    error: Option<(Field, String)>,
    /// Test de l'assistant en cours, puis son résultat.
    probe: Option<Pending>,
    probed: Option<Result<(), String>>,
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
            // les commentaires du fichier sont ignorés à la lecture : on ne les montre pas
            projects: read("projects")
                .lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n"),
            voice: read("voice"),
            advanced: false,
            error: None,
            probe: None,
            probed: None,
        }
    }

    fn command(&self) -> &str {
        match self.provider {
            Provider::Claude => "",
            _ => self.command.trim(),
        }
    }

    fn save(&mut self) -> Result<(), (Field, String)> {
        let vault = self.vault.trim();
        if !std::path::Path::new(vault).is_dir() {
            return Err((Field::Vault, "Ce dossier n'existe pas.".into()));
        }
        if self.provider != Provider::Claude && self.command().is_empty() {
            return Err((Field::Assistant, "Indique la commande de l'assistant.".into()));
        }
        let hour = self.hour.to_string();
        [
            ("agent", self.command()),
            ("model", self.model.trim()),
            ("vault", vault),
            ("brief_hour", &hour),
            ("projects", self.projects.trim()),
            ("voice", self.voice.trim()),
        ]
        .into_iter()
        .try_for_each(|(name, value)| config::write(name, value))
        .map_err(|e| (Field::Save, format!("Réglages non enregistrés : {e}")))
    }

    /// Message d'erreur sous le champ `field`, s'il y en a un.
    fn error_under(&self, ui: &mut egui::Ui, field: Field) {
        if let Some((f, e)) = &self.error
            && *f == field
        {
            ui.add_space(theme::GAP_S);
            ui.label(RichText::new(e).size(theme::SIZE_SMALL).color(theme::RED));
        }
    }

    /// Résultat du test de l'assistant.
    fn probe_status(&mut self, ui: &mut egui::Ui) {
        if let Some(p) = &self.probe {
            match p.rx.try_recv() {
                Ok(reply) => {
                    self.probed = Some(reply.map(|_| ()).map_err(|e| agent::explain(&e).0));
                    self.probe = None;
                }
                Err(_) => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(200));
                    ui.add(egui::Spinner::new().size(14.0).color(theme::ACCENT));
                    ui.label(
                        RichText::new(format!("Test en cours… {} s", p.elapsed()))
                            .size(theme::SIZE_SMALL)
                            .color(theme::SOFT),
                    );
                    return;
                }
            }
        }
        match &self.probed {
            Some(Ok(())) => {
                ui.add(
                    egui::Label::new(
                        RichText::new("L'assistant répond.")
                            .size(theme::SIZE_SMALL)
                            .color(theme::ONLINE),
                    )
                    .wrap(),
                );
            }
            Some(Err(e)) => {
                ui.add(egui::Label::new(RichText::new(e).size(theme::SIZE_SMALL).color(theme::RED)).wrap());
            }
            None => {
                ui.add(
                    egui::Label::new(
                        RichText::new("Vérifie qu'il répond avant d'enregistrer.")
                            .size(theme::SIZE_SMALL)
                            .color(theme::SOFT),
                    )
                    .wrap(),
                );
            }
        }
    }

    /// Dessine l'écran. `Some(true)` : enregistré ; `Some(false)` : annulé.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<bool> {
        let id = egui::Id::unique("settings");
        ui.label(
            RichText::new("Réglages")
                .size(theme::SIZE_HEADING)
                .strong()
                .color(theme::TEXT),
        );
        egui::ScrollArea::vertical()
            .max_height(theme::SETTINGS_SCROLL)
            .auto_shrink([false, true])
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
                            self.probed = None;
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
                                self.probed = None;
                            }
                        }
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
                    if text_field(
                        ui,
                        id.with("agent"),
                        &mut self.command,
                        "commande",
                        theme::SIZE_FIELD,
                        1,
                    )
                    .changed()
                    {
                        self.probed = None;
                    }
                    ui.add_space(theme::GAP_S);
                    for line in [
                        "Reçoit la question sur son entrée standard, répond sur sa sortie.",
                        "Pour un autre modèle, ajoute-le à la commande, par exemple -m gemini-2.5-pro.",
                    ] {
                        ui.label(RichText::new(line).size(theme::SIZE_SMALL).color(theme::SOFT));
                    }
                }
                ui.add_space(theme::GAP_S);
                ui.horizontal(|ui| {
                    let busy = self.probe.is_some();
                    if ui
                        .add_enabled_ui(!busy, |ui| chip(ui, "Tester", false))
                        .inner
                        .clicked()
                    {
                        self.probed = None;
                        self.probe = Some(agent::probe(self.command(), self.model.trim()));
                    }
                    self.probe_status(ui);
                });
                self.error_under(ui, Field::Assistant);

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
                self.error_under(ui, Field::Vault);

                section(ui, "Brief du matin", "Heure à partir de laquelle il est préparé.");
                ui.horizontal(|ui| {
                    if chip(ui, "  −  ", false)
                        .on_hover_text("Une heure plus tôt")
                        .clicked()
                    {
                        self.hour = (self.hour + 23) % 24;
                    }
                    ui.label(
                        RichText::new(format!("{:02} h", self.hour))
                            .size(theme::SIZE_LABEL)
                            .color(theme::TEXT),
                    );
                    if chip(ui, "  +  ", false)
                        .on_hover_text("Une heure plus tard")
                        .clicked()
                    {
                        self.hour = (self.hour + 1) % 24;
                    }
                });

                ui.add_space(theme::GAP_L);
                let label = if self.advanced {
                    "Masquer les réglages avancés"
                } else {
                    "Réglages avancés : projets, voix"
                };
                if chip(ui, label, false).clicked() {
                    self.advanced = !self.advanced;
                }
                if self.advanced {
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
                }
            });

        self.error_under(ui, Field::Save);
        ui.add_space(theme::GAP_L);
        let save_key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S));
        let action = theme::legend(
            ui,
            &[
                ("Ctrl S", "Enregistrer", Tone::Primary),
                ("Échap", "Annuler", Tone::Normal),
            ],
        );
        match (save_key, action) {
            (true, _) | (_, Some(0)) => match self.save() {
                Ok(()) => Some(true),
                Err(e) => {
                    self.error = Some(e);
                    None
                }
            },
            (_, Some(_)) => Some(false),
            _ => None,
        }
    }
}
