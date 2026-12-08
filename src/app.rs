//! La fenêtre : une bulle flottante qui s'ouvre en carte (saisie + conversation).

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText, ViewportCommand};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::{
    agent::{self, Fix, Pending},
    avatar::{self, Limbs, Mood},
    brief, config,
    pet::Pet,
    settings::Settings,
    theme::{self, Tone},
    vault,
    voice::{self, Speech},
};

/// Taille de la bulle repliée.
pub const BUBBLE: [f32; 2] = [120.0, 136.0];
/// Carte ouverte : largeur fixe, hauteur ajustée à son contenu (première estimation).
pub const CARD: [f32; 2] = [640.0, 190.0];

/// Marge entre la fenêtre et les bords de l'écran.
const MARGIN: f32 = 8.0;
/// Délai pendant lequel une note peut être annulée avant que la carte se replie.
const UNDO_DELAY: f64 = 1.8;
/// Durée des messages d'état (« Réglages enregistrés »…).
const TOAST: f64 = 3.0;

struct Turn {
    question: String,
    /// `None` tant que la réponse n'est pas arrivée.
    answer: Option<Result<String, String>>,
    /// Brief du matin : présenté comme un document, pas comme une question.
    brief: bool,
}

#[derive(Default)]
pub struct App {
    text: String,
    /// Erreur hors conversation (écriture de la note…), avec l'action qui la corrige.
    error: Option<(String, Option<Fix>)>,
    turns: Vec<Turn>,
    session: Option<String>,
    pending: Option<Pending>,
    md: CommonMarkCache,
    expanded: bool,
    placed: bool,
    /// Hauteur mesurée du contenu de la carte : la fenêtre s'y ajuste.
    card_h: f32,
    /// Levé par une seconde instance (raccourci clavier) : il faut s'ouvrir.
    wake: Arc<AtomicBool>,
    /// Au premier plan, par-dessus toutes les fenêtres (préférence mémorisée).
    pinned: bool,
    /// Masqué avec Ctrl+H ; réapparaît avec le raccourci global (Super+I).
    hidden: bool,
    /// Brief du matin en préparation.
    brief: Option<Pending>,
    /// Jour où un brief a déjà été tenté pendant cette session (pas de relance en boucle).
    brief_tried: Option<chrono::NaiveDate>,
    /// Prochaine vérification de l'heure du brief (secondes egui).
    brief_check_at: f64,
    /// Lecture à voix haute en cours ; l'abandonner coupe la voix.
    speech: Option<Speech>,
    pet: Pet,
    /// Écran des réglages ouvert (brouillon en cours).
    settings: Option<Settings>,
    /// Dernière note écrite, annulable jusqu'à l'échéance.
    noted: Option<(String, f64)>,
    /// Message d'état affiché à la place du statut, jusqu'à l'échéance.
    toast: Option<(String, f64)>,
    /// Réaction de la mascotte (salut…), jusqu'à l'échéance.
    reaction: Option<(Mood, f64)>,
    /// Barre d'actions dépliée (toutes les actions).
    more: bool,
}

/// Durée lisible : « 12 s », « 3 min ».
fn duration(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} s")
    } else {
        format!("{} min", secs / 60)
    }
}

impl App {
    pub fn new(expanded: bool, pinned: bool) -> Self {
        Self {
            expanded,
            pinned,
            card_h: CARD[1],
            ..Default::default()
        }
    }

    fn now(ctx: &egui::Context) -> f64 {
        ctx.input(|i| i.time)
    }

    fn toast(&mut self, ctx: &egui::Context, text: &str) {
        self.toast = Some((text.into(), Self::now(ctx) + TOAST));
    }

    fn react(&mut self, ctx: &egui::Context, mood: Mood, secs: f64) {
        self.reaction = Some((mood, Self::now(ctx) + secs));
    }

    /// Épingle (au-dessus de tout) ou détache la mascotte, et mémorise le choix.
    fn set_pinned(&mut self, ctx: &egui::Context, on: bool) {
        self.pinned = on;
        let level = if on {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        if let Err(e) = config::set_pinned(on) {
            self.error = Some((format!("Préférence non enregistrée : {e}"), None));
        }
    }

    /// Lance le brief du matin quand c'est l'heure (vérifié une fois par minute).
    fn schedule_brief(&mut self, ctx: &egui::Context) {
        let now = Self::now(ctx);
        if now < self.brief_check_at || self.brief.is_some() {
            return;
        }
        self.brief_check_at = now + 60.0;
        ctx.request_repaint_after(std::time::Duration::from_secs(60));
        if brief::due(
            chrono::Local::now(),
            brief::hour(),
            brief::last(),
            self.brief_tried,
        ) {
            self.start_brief();
        }
    }

    fn start_brief(&mut self) {
        let today = chrono::Local::now().date_naive();
        self.brief_tried = Some(today);
        let dirs = brief::project_dirs();
        self.brief = Some(agent::brief(brief::prompt(today, &dirs), dirs));
    }

    /// Le brief est prêt : il est enregistré, affiché, lu à voix haute, et devient la
    /// conversation en cours (on peut lui poser des questions dessus).
    fn poll_brief(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.brief else { return };
        let Ok(reply) = pending.rx.try_recv() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
            return;
        };
        self.brief = None;
        let today = chrono::Local::now().date_naive();
        let answer = reply.map(|(text, id)| {
            if let Err(e) = brief::save(today, &text) {
                self.error = Some((format!("Brief non enregistré dans le coffre : {e}"), None));
            }
            self.speech = voice::say(&brief::spoken(&text));
            if self.pending.is_none() {
                self.turns.clear();
                self.session = Some(id);
            }
            text
        });
        if answer.is_ok() {
            self.react(ctx, Mood::Wave, 4.0); // il présente son brief
        }
        self.turns.push(Turn {
            question: format!("Brief du {}", today.format("%d/%m")),
            answer: Some(answer),
            brief: true,
        });
        self.set_expanded(ctx, true);
    }

    /// Retire la mascotte de l'écran ; le raccourci global la fait revenir.
    fn hide(&mut self, ctx: &egui::Context) {
        self.speech = None;
        self.set_expanded(ctx, false);
        self.hidden = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    pub fn wake_flag(&self) -> Arc<AtomicBool> {
        self.wake.clone()
    }

    fn mood(&self, now: f64) -> Mood {
        if let Some((mood, until)) = self.reaction
            && now < until
        {
            return mood;
        }
        if self.pending.is_some() {
            Mood::Thinking
        } else if self.brief.is_some() {
            Mood::Look // il fait sa veille
        } else if matches!(
            self.turns.last(),
            Some(Turn { answer: Some(Err(e)), .. }) if e != agent::CANCELLED
        ) {
            Mood::Error
        } else {
            Mood::Idle
        }
    }

    /// Ligne d'état sous le nom : message temporaire, attente chronométrée, ou humeur.
    fn status(&self, now: f64, mood: Mood) -> (String, egui::Color32) {
        if let Some((text, until)) = &self.toast
            && now < *until
        {
            return (text.clone(), theme::ONLINE);
        }
        let t = now as f32;
        let pulse = theme::ACCENT.gamma_multiply(0.55 + 0.45 * (t * 4.0).sin().abs());
        if let Some(p) = &self.pending {
            return (format!("Je réfléchis… {}", duration(p.elapsed())), pulse);
        }
        if let Some(b) = &self.brief {
            return (format!("Je fais ma veille… {}", duration(b.elapsed())), pulse);
        }
        let dot = match mood {
            Mood::Error => theme::RED,
            _ => theme::ONLINE,
        };
        (mood.status().into(), dot)
    }

    /// Premier placement, dès que la fenêtre connaît sa position et la taille de l'écran.
    ///
    /// egui donne la taille de l'écran mais pas son origine. La fenêtre étant créée centrée
    /// sur son écran, son centre est aussi celui de l'écran : on en déduit ses bords.
    fn init(&mut self, ctx: &egui::Context) {
        let (outer, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        let (Some(outer), Some(monitor)) = (outer, monitor) else {
            return;
        };
        // avant d'être affichée, la fenêtre se dit en (0, 0) : on attend un peu sa vraie place
        if outer.min == egui::Pos2::ZERO && ctx.cumulative_frame_nr() < 30 {
            return;
        }
        self.pet
            .set_screen(egui::Rect::from_center_size(outer.center(), monitor));
        self.place(ctx);
        // le niveau demandé à la création est ignoré par certains gestionnaires (fenêtre pas
        // encore affichée) : on le redemande maintenant qu'elle l'est
        self.set_pinned(ctx, self.pinned);
    }

    /// Ajuste taille et position. La carte s'ouvre collée à la bulle (coins bas-droite
    /// alignés) sans sortir de l'écran ; au départ, la bulle se met en bas à droite.
    fn place(&mut self, ctx: &egui::Context) {
        let size: egui::Vec2 = if self.expanded {
            egui::vec2(CARD[0], self.card_h)
        } else {
            BUBBLE.into()
        };
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));

        let screen = self.pet.screen();
        let bubble = match (self.pet.pos(), screen) {
            (Some(p), _) => p,
            (None, Some(sc)) => sc.max - egui::Vec2::from(BUBBLE) - egui::vec2(24.0, 48.0),
            (None, None) => return,
        };
        let pos = if self.expanded {
            let pos = bubble + egui::Vec2::from(BUBBLE) - size;
            match screen {
                Some(sc) => {
                    let max = (sc.max - size - egui::Vec2::splat(MARGIN)).max(sc.min);
                    pos.clamp(sc.min + egui::Vec2::splat(MARGIN), max)
                }
                None => pos.max(egui::pos2(MARGIN, MARGIN)),
            }
        } else {
            bubble
        };
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
        self.pet.place(bubble);
        self.placed = true;
    }

    fn set_expanded(&mut self, ctx: &egui::Context, on: bool) {
        self.pet.touch(Self::now(ctx));
        self.expanded = on;
        self.place(ctx);
        if on {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    /// Récupère la réponse de l'assistant si elle est arrivée.
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending else { return };
        let Ok(reply) = pending.rx.try_recv() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        };
        self.pending = None;
        if let Some(turn) = self.turns.last_mut() {
            turn.answer = Some(reply.map(|(text, id)| {
                self.session = Some(id);
                text
            }));
        }
        if !self.expanded {
            self.set_expanded(ctx, true); // la réponse arrive : on la montre
        }
    }

    fn ask(&mut self, ctx: &egui::Context, question: String) {
        // pour les assistants sans session : les échanges précédents, en clair
        let history: String = self
            .turns
            .iter()
            .filter_map(|t| {
                let answer = t.answer.as_ref()?.as_ref().ok()?;
                Some(format!("Utilisateur : {}\nAssistant : {answer}\n\n", t.question))
            })
            .collect();
        self.pending = Some(agent::ask(question.clone(), self.session.clone(), history));
        self.turns.push(Turn {
            question,
            answer: None,
            brief: false,
        });
        self.place(ctx);
    }

    fn note(&mut self, ctx: &egui::Context) {
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let inbox = vault::inbox();
        match vault::append_entry(&inbox, &self.text, &stamp) {
            Ok(line) => {
                self.text.clear();
                self.error = None;
                self.noted = line.map(|l| (l, Self::now(ctx) + UNDO_DELAY));
                self.toast(ctx, "Noté dans l'Inbox");
            }
            // le texte reste dans le champ : rien n'est perdu
            Err(e) => {
                self.error = Some(match e.kind() {
                    std::io::ErrorKind::NotFound => (
                        format!("Coffre introuvable : {}.", vault::dir().display()),
                        Some(Fix::Settings),
                    ),
                    std::io::ErrorKind::PermissionDenied => (
                        format!("Badrequest n'a pas le droit d'écrire dans {}.", inbox.display()),
                        None,
                    ),
                    _ => (format!("La note n'a pas pu être écrite : {e}."), None),
                })
            }
        }
    }

    /// Annule la dernière note : la ligne quitte l'Inbox et revient dans le champ.
    fn undo_note(&mut self, ctx: &egui::Context) {
        let Some((line, _)) = self.noted.take() else {
            return;
        };
        if let Ok(true) = vault::remove_last_entry(&vault::inbox(), &line) {
            // « - AAAA-MM-JJ HH:MM texte » : on rend le texte
            self.text = line
                .trim_end()
                .splitn(4, ' ')
                .nth(3)
                .unwrap_or_default()
                .to_string();
            self.toast(ctx, "Note annulée");
        }
    }

    /// Après une note annulable, la carte se replie et la mascotte salue.
    fn settle_note(&mut self, ctx: &egui::Context) {
        let Some((_, until)) = &self.noted else { return };
        let now = Self::now(ctx);
        if now < *until {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
            return;
        }
        self.noted = None;
        if self.turns.is_empty() && self.text.is_empty() && self.settings.is_none() {
            self.set_expanded(ctx, false);
            self.react(ctx, Mood::Wave, 2.5);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(2.6));
        }
    }

    fn fix(&mut self, ctx: &egui::Context, fix: Fix) {
        match fix {
            Fix::Settings => self.open_settings(ctx),
            Fix::Retry => {
                // la question qui a échoué est reposée telle quelle
                if let Some(turn) = self.turns.pop() {
                    self.ask(ctx, turn.question);
                }
            }
        }
    }

    fn copy_answer(&mut self, ctx: &egui::Context) {
        let last = self
            .turns
            .iter()
            .rev()
            .find_map(|t| t.answer.as_ref()?.as_ref().ok());
        if let Some(text) = last {
            ctx.copy_text(text.clone());
            self.toast(ctx, "Réponse copiée");
        }
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        self.settings = Some(Settings::load());
        self.set_expanded(ctx, true);
    }

    fn close_settings(&mut self, ctx: &egui::Context, saved: bool) {
        self.settings = None;
        if saved {
            self.toast(ctx, "Réglages enregistrés");
        }
        self.place(ctx);
    }

    fn new_conversation(&mut self, ctx: &egui::Context) {
        self.turns.clear();
        self.session = None;
        self.place(ctx);
    }

    fn bubble(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now = Self::now(&ctx);
        // suit les déplacements à la souris (pendant la marche, c'est nous qui le bougeons)
        if !self.pet.is_walking()
            && let Some(r) = ctx.input(|i| i.viewport().outer_rect)
        {
            self.pet.observe(r.min);
        }
        // `has_pointer()` reste vrai sous XWayland même souris partie : on ne compte que
        // les vrais mouvements et clics, qui n'arrivent que si la souris est sur lui.
        let touched = ctx.input(|i| i.pointer.is_moving() || i.pointer.any_down());
        let reacting = self.reaction.is_some_and(|(_, until)| now < until);
        let pet = self
            .pet
            .update(&ctx, touched || reacting || self.pending.is_some());
        let mood = if reacting {
            self.mood(now)
        } else {
            pet.unwrap_or(self.mood(now))
        };
        let limbs = Limbs {
            legs: self.pet.legs(),
            arms: true,
        };

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let r = avatar::draw(ui, 84.0, mood, limbs);
                    if r.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    if r.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if r.clicked() {
                        self.set_expanded(&ctx, true);
                    }
                });
            });
    }

    fn card(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut closed = None;
        let mut fix = None;
        let rect = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                theme::card()
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.header(ui);
                        ui.add_space(theme::GAP_M);
                        if let Some(s) = &mut self.settings {
                            closed = s.show(ui);
                            return;
                        }
                        if !self.turns.is_empty() {
                            fix = self.conversation(ui);
                        }
                        self.input(ui, &ctx);
                        if let Some((e, action)) = &self.error {
                            ui.add_space(theme::GAP_S);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(e).size(theme::SIZE_SMALL).color(theme::RED));
                                if let Some(a) = action
                                    && fix_chip(ui, *a)
                                {
                                    fix = Some(*a);
                                }
                            });
                        }
                        ui.add_space(theme::GAP_M);
                        self.prompts(ui);
                    })
                    .response
                    .rect
            })
            .inner;
        if let Some(saved) = closed {
            self.close_settings(&ctx, saved);
        }
        if let Some(f) = fix {
            self.error = None;
            self.fix(&ctx, f);
        }
        // la fenêtre suit la hauteur de la carte
        let h = rect.max.y.ceil() + 1.0;
        if (h - self.card_h).abs() > 1.0 {
            self.card_h = h;
            self.place(&ctx);
        }
    }

    /// En-tête façon barre de console : avatar, nom, état avec pastille, heure à droite.
    fn header(&mut self, ui: &mut egui::Ui) {
        let now = Self::now(ui.ctx());
        let mood = self.mood(now);
        let (status, dot) = self.status(now, mood);
        let mut toggle_pin = false;
        let mut open_settings = false;
        ui.horizontal(|ui| {
            let limbs = Limbs {
                legs: 0.0,
                // les bras ne sortent que pour s'exprimer (saluer, réfléchir)
                arms: matches!(mood, Mood::Wave | Mood::Thinking),
            };
            avatar::draw(ui, 44.0, mood, limbs);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.add_space(3.0);
                ui.label(
                    RichText::new("Badrequest")
                        .size(theme::SIZE_TITLE)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, dot);
                    ui.label(RichText::new(status).size(theme::SIZE_SMALL).color(theme::SOFT));
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let clock = chrono::Local::now();
                ui.label(
                    RichText::new(clock.format("%H:%M").to_string())
                        .size(15.0)
                        .color(theme::SOFT),
                );
                ui.add_space(theme::GAP_M);
                toggle_pin = theme::chip(ui, "Au premier plan", self.pinned)
                    .on_hover_text(if self.pinned {
                        "Épinglé par-dessus toutes les fenêtres. Clic pour détacher (Ctrl+P)"
                    } else {
                        "Clic pour épingler par-dessus toutes les fenêtres (Ctrl+P)"
                    })
                    .clicked();
                if self.settings.is_none() {
                    open_settings = theme::chip(ui, "Réglages", false)
                        .on_hover_text("Assistant, coffre, brief, voix (Ctrl+,)")
                        .clicked();
                }
                // l'heure change au plus tard dans une minute
                let secs = 60 - u64::from(chrono::Timelike::second(&clock));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(secs));
            });
        });
        if toggle_pin {
            self.set_pinned(&ui.ctx().clone(), !self.pinned);
        }
        if open_settings {
            self.open_settings(&ui.ctx().clone());
        }
    }

    /// Les échanges. Renvoie l'action choisie sous une erreur, s'il y en a une.
    fn conversation(&mut self, ui: &mut egui::Ui) -> Option<Fix> {
        let mut fix = None;
        egui::ScrollArea::vertical()
            .max_height(theme::CHAT_SCROLL)
            .stick_to_bottom(true)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for turn in &self.turns {
                    let question = if turn.brief {
                        RichText::new(&turn.question)
                            .size(theme::SIZE_HEADING)
                            .strong()
                            .color(theme::TEXT)
                    } else {
                        RichText::new(&turn.question)
                            .size(theme::SIZE_FIELD)
                            .color(theme::TEXT)
                    };
                    ui.label(question);
                    ui.add_space(theme::GAP_S);
                    match &turn.answer {
                        None => {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().color(theme::ACCENT));
                                let wait = self.pending.as_ref().map_or(0, |p| p.elapsed());
                                ui.label(
                                    RichText::new(format!("Je réfléchis… {}", duration(wait)))
                                        .color(theme::SOFT),
                                );
                            });
                        }
                        Some(Ok(text)) => {
                            theme::tile(theme::TILE, theme::BORDER).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                CommonMarkViewer::new().show(ui, &mut self.md, text);
                            });
                        }
                        Some(Err(e)) if e == agent::CANCELLED => {
                            ui.label(RichText::new(e).size(theme::SIZE_SMALL).color(theme::SOFT));
                        }
                        Some(Err(e)) => {
                            let (message, action) = agent::explain(e);
                            theme::tile(theme::RED.gamma_multiply(0.12), theme::RED.gamma_multiply(0.4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new(message).color(theme::TEXT));
                                    ui.add_space(theme::GAP_S);
                                    ui.horizontal(|ui| {
                                        if let Some(a) = action
                                            && fix_chip(ui, a)
                                        {
                                            fix = Some(a);
                                        }
                                        ui.label(
                                            RichText::new("Détail")
                                                .size(theme::SIZE_SMALL)
                                                .color(theme::SOFT),
                                        )
                                        .on_hover_text(e);
                                    });
                                });
                        }
                    }
                    ui.add_space(theme::GAP_L);
                }
            });
        ui.add_space(4.0);
        fix
    }

    /// Champ de saisie principal. Il reste actif pendant une réponse : on peut noter ou
    /// préparer la question suivante.
    fn input(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let busy = self.pending.is_some();
        let hint = if busy {
            "Je réfléchis… tu peux noter en attendant"
        } else if self.turns.is_empty() {
            "Une idée à noter, ou une question à poser"
        } else {
            "Ta réponse…"
        };
        let edit = theme::text_field(
            ui,
            egui::Id::unique("input"),
            &mut self.text,
            hint,
            theme::SIZE_INPUT,
            1,
        );
        edit.request_focus();
        // TextEdit ne rend le focus que sur Entrée seule : Ctrl+Entrée se lit à part.
        let (enter, ctrl) = ui.input(|i| (i.key_pressed(Key::Enter), i.modifiers.command));
        if enter && (ctrl || edit.lost_focus()) && !self.text.trim().is_empty() {
            if !ctrl {
                self.note(ctx);
            } else if !busy {
                let question = std::mem::take(&mut self.text);
                self.ask(ctx, question);
            }
        }
    }

    /// Barre d'actions façon console : l'essentiel d'abord, le reste derrière « Plus ».
    fn prompts(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.noted.is_some() {
            match theme::legend(
                ui,
                &[
                    ("Ctrl Z", "Annuler la note", Tone::Primary),
                    ("Échap", "Réduire", Tone::Normal),
                ],
            ) {
                Some(0) => self.undo_note(&ctx),
                Some(_) => self.set_expanded(&ctx, false),
                None => {}
            }
            return;
        }
        let typed = !self.text.trim().is_empty();
        let busy = self.pending.is_some();
        let on = |ok: bool, tone: Tone| if ok { tone } else { Tone::Off };
        let answered = self.turns.iter().any(|t| matches!(t.answer, Some(Ok(_))));
        let mut items = vec![
            ("Entrée", "Noter", on(typed, Tone::Primary)),
            if busy {
                ("Échap", "Annuler la question", Tone::Normal)
            } else {
                ("Ctrl ⏎", "Demander", on(typed, Tone::Primary))
            },
        ];
        if !busy {
            items.push(("Échap", "Réduire", Tone::Normal));
        }
        items.push(("F1", if self.more { "Moins" } else { "Plus" }, Tone::Normal));
        if self.more {
            items.extend([
                (
                    "Ctrl N",
                    "Nouvelle conversation",
                    on(!busy && !self.turns.is_empty(), Tone::Normal),
                ),
                (
                    "Ctrl B",
                    "Brief maintenant",
                    on(self.brief.is_none(), Tone::Normal),
                ),
                ("Ctrl ⇧ C", "Copier la réponse", on(answered, Tone::Normal)),
                ("Ctrl ,", "Réglages", Tone::Normal),
                ("Ctrl H", "Masquer", Tone::Normal),
            ]);
        }
        let Some(i) = theme::legend(ui, &items) else {
            return;
        };
        match items[i].1 {
            "Noter" => self.note(&ctx),
            "Demander" => {
                let question = std::mem::take(&mut self.text);
                self.ask(&ctx, question);
            }
            "Annuler la question" => {
                if let Some(p) = &self.pending {
                    p.cancel();
                }
            }
            "Réduire" => self.set_expanded(&ctx, false),
            "Plus" | "Moins" => self.more = !self.more,
            "Nouvelle conversation" => self.new_conversation(&ctx),
            "Brief maintenant" => self.start_brief(),
            "Copier la réponse" => self.copy_answer(&ctx),
            "Réglages" => self.open_settings(&ctx),
            "Masquer" => self.hide(&ctx),
            _ => {}
        }
    }
}

/// Bouton de l'action qui corrige une erreur. `true` s'il est cliqué.
fn fix_chip(ui: &mut egui::Ui, fix: Fix) -> bool {
    let label = match fix {
        Fix::Settings => "Ouvrir les réglages",
        Fix::Retry => "Réessayer",
    };
    theme::chip(ui, label, true).clicked()
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // fenêtre transparente : seule la carte ou la bulle est visible
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.placed {
            self.init(&ctx);
        }
        if self.expanded {
            self.pet.touch(Self::now(&ctx));
        }
        // le brief du matin se prépare même quand la mascotte est masquée
        self.schedule_brief(&ctx);
        let brief_ready = self.brief.is_some() && {
            self.poll_brief(&ctx);
            self.brief.is_none()
        };
        if self.wake.swap(false, Ordering::Relaxed) || brief_ready {
            if self.hidden {
                self.hidden = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            }
            self.set_expanded(&ctx, true);
        }
        if self.hidden {
            return; // rien à dessiner ni à animer tant qu'il est masqué
        }
        self.poll(&ctx);
        self.settle_note(&ctx);
        if let Some((_, until)) = &self.toast {
            let left = until - Self::now(&ctx);
            if left > 0.0 {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }

        let shortcut = |k| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::C,
            ))
        }) {
            self.copy_answer(&ctx);
        }
        if shortcut(Key::Q) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if shortcut(Key::Z) {
            self.undo_note(&ctx);
        }
        if shortcut(Key::N) && self.pending.is_none() {
            self.new_conversation(&ctx);
        }
        if shortcut(Key::P) {
            self.set_pinned(&ctx, !self.pinned);
        }
        if shortcut(Key::B) && self.brief.is_none() {
            self.start_brief();
        }
        if shortcut(Key::Comma) && self.settings.is_none() {
            self.open_settings(&ctx);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            self.more = !self.more;
        }
        if shortcut(Key::H) {
            self.hide(&ctx);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            // dans l'ordre : fermer les réglages, annuler la question, couper la voix, réduire
            if self.settings.is_some() {
                self.close_settings(&ctx, false);
            } else if let Some(pending) = &self.pending {
                pending.cancel();
            } else if self.speech.is_some() {
                self.speech = None;
            } else if self.expanded {
                self.noted = None;
                self.set_expanded(&ctx, false);
            }
        }

        if self.expanded {
            self.card(ui);
        } else {
            self.bubble(ui);
        }
    }
}
