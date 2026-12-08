//! La fenêtre : une bulle flottante qui s'ouvre en carte (saisie + conversation).

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use eframe::egui::{self, Key, RichText, ViewportCommand};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::{
    avatar::{self, Limbs, Mood},
    brief,
    claude::{self, Pending},
    config,
    pet::Pet,
    settings::{self, Settings},
    theme, vault,
    voice::{self, Speech},
};

/// Taille de la bulle repliée.
pub const BUBBLE: [f32; 2] = [120.0, 136.0];
/// Carte ouverte, sans conversation.
pub const CARD: [f32; 2] = [640.0, 190.0];
/// Carte ouverte, avec conversation.
const CHAT: [f32; 2] = [640.0, 560.0];
/// Carte ouverte sur les réglages.
const SETTINGS: [f32; 2] = [640.0, 660.0];

/// Marge entre la fenêtre et les bords de l'écran.
const MARGIN: f32 = 8.0;

struct Turn {
    question: String,
    /// `None` tant que la réponse n'est pas arrivée.
    answer: Option<Result<String, String>>,
}

#[derive(Default)]
pub struct App {
    text: String,
    error: Option<String>,
    turns: Vec<Turn>,
    session: Option<String>,
    pending: Option<Pending>,
    md: CommonMarkCache,
    expanded: bool,
    placed: bool,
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
}

impl App {
    pub fn new(expanded: bool, pinned: bool) -> Self {
        Self {
            expanded,
            pinned,
            ..Default::default()
        }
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
            self.error = Some(format!("Préférence non enregistrée : {e}"));
        }
    }

    /// Lance le brief du matin quand c'est l'heure (vérifié une fois par minute).
    fn schedule_brief(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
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
        self.brief = Some(claude::brief(brief::prompt(today, &dirs), dirs));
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
                self.error = Some(format!("Brief non enregistré dans le coffre : {e}"));
            }
            self.speech = voice::say(&brief::spoken(&text));
            if self.pending.is_none() {
                self.turns.clear();
                self.session = Some(id);
            }
            text
        });
        let question = format!("Brief du {}", today.format("%d/%m"));
        self.turns.push(Turn {
            question,
            answer: Some(answer),
        });
        self.set_expanded(ctx, true);
    }

    /// Retire la mascotte de l'écran ; le raccourci global la fait revenir.
    fn hide(&mut self, ctx: &egui::Context) {
        self.set_expanded(ctx, false);
        self.hidden = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    pub fn wake_flag(&self) -> Arc<AtomicBool> {
        self.wake.clone()
    }

    fn mood(&self) -> Mood {
        if self.pending.is_some() {
            Mood::Thinking
        } else if self.brief.is_some() {
            Mood::Look // il fait sa veille
        } else if matches!(
            self.turns.last(),
            Some(Turn {
                answer: Some(Err(_)),
                ..
            })
        ) {
            Mood::Error
        } else {
            Mood::Idle
        }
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
        let size: egui::Vec2 = if !self.expanded {
            BUBBLE.into()
        } else if self.settings.is_some() {
            SETTINGS.into()
        } else if self.turns.is_empty() {
            CARD.into()
        } else {
            CHAT.into()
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
        self.pet.touch(ctx.input(|i| i.time));
        self.expanded = on;
        self.place(ctx);
        if on {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    /// Récupère la réponse de Claude si elle est arrivée.
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending else { return };
        let Ok(reply) = pending.rx.try_recv() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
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

    fn submit(&mut self, ctx: &egui::Context, ask: bool) {
        if ask {
            let question = std::mem::take(&mut self.text);
            self.pending = Some(claude::ask(question.clone(), self.session.clone()));
            self.turns.push(Turn {
                question,
                answer: None,
            });
            self.place(ctx);
            return;
        }
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        match vault::append_entry(&vault::inbox(), &self.text, &stamp) {
            Ok(_) => {
                self.text.clear();
                self.error = None;
                if self.turns.is_empty() {
                    self.set_expanded(ctx, false); // simple note : on se replie
                }
            }
            // le texte reste dans le champ : rien n'est perdu
            Err(e) => self.error = Some(format!("Impossible d'écrire dans l'Inbox : {e}")),
        }
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        self.settings = Some(Settings::load());
        self.set_expanded(ctx, true);
    }

    fn close_settings(&mut self, ctx: &egui::Context) {
        self.settings = None;
        self.place(ctx);
    }

    fn new_conversation(&mut self, ctx: &egui::Context) {
        self.turns.clear();
        self.session = None;
        self.place(ctx);
    }

    fn bubble(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // suit les déplacements à la souris (pendant la marche, c'est nous qui le bougeons)
        if !self.pet.is_walking()
            && let Some(r) = ctx.input(|i| i.viewport().outer_rect)
        {
            self.pet.observe(r.min);
        }
        // `has_pointer()` reste vrai sous XWayland même souris partie : on ne compte que
        // les vrais mouvements et clics, qui n'arrivent que si la souris est sur lui.
        let touched = ctx.input(|i| i.pointer.is_moving() || i.pointer.any_down());
        let mood = self
            .pet
            .update(&ctx, touched || self.pending.is_some())
            .unwrap_or(self.mood());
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
        let frame = egui::Frame::new()
            .fill(theme::GLASS)
            .stroke(egui::Stroke::new(1.0, theme::BORDER))
            .corner_radius(20.0)
            .inner_margin(egui::Margin::symmetric(22, 18));

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.header(ui);
                    ui.add_space(14.0);
                    if let Some(s) = &mut self.settings {
                        if s.show(ui) {
                            self.close_settings(&ctx);
                        }
                        return;
                    }
                    if !self.turns.is_empty() {
                        self.conversation(ui);
                    }
                    self.input(ui, &ctx);
                    if let Some(e) = &self.error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(e).size(12.5).color(theme::RED));
                    }
                    ui.add_space(12.0);
                    self.prompts(ui);
                });
            });
    }

    /// En-tête façon barre de console : avatar, nom, état avec pastille, heure à droite.
    fn header(&mut self, ui: &mut egui::Ui) {
        let mood = self.mood();
        let mut toggle_pin = false;
        let mut open_settings = false;
        ui.horizontal(|ui| {
            avatar::draw(
                ui,
                44.0,
                mood,
                Limbs {
                    legs: 0.0,
                    arms: false,
                },
            );
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.add_space(3.0);
                ui.label(RichText::new("Badrequest").size(17.0).strong().color(theme::TEXT));
                ui.horizontal(|ui| {
                    let t = ui.input(|i| i.time) as f32;
                    let dot = match mood {
                        Mood::Thinking => theme::ACCENT.gamma_multiply(0.55 + 0.45 * (t * 4.0).sin().abs()),
                        Mood::Error => theme::RED,
                        _ => theme::ONLINE,
                    };
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, dot);
                    ui.label(RichText::new(mood.status()).size(12.5).color(theme::SOFT));
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let now = chrono::Local::now();
                ui.label(
                    RichText::new(now.format("%H:%M").to_string())
                        .size(15.0)
                        .color(theme::SOFT),
                );
                ui.add_space(14.0);
                toggle_pin = pin_chip(ui, self.pinned).clicked();
                if self.settings.is_none() {
                    open_settings = settings::chip(ui, "Réglages", false)
                        .on_hover_text("Modèle, coffre, brief, voix (Ctrl+,)")
                        .clicked();
                }
                // l'heure change au plus tard dans une minute
                let secs = 60 - u64::from(chrono::Timelike::second(&now));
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

    fn conversation(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 110.0)
            .stick_to_bottom(true)
            .auto_shrink([false, false]) // occupe la hauteur : la saisie reste en bas
            .show(ui, |ui| {
                for turn in &self.turns {
                    ui.label(RichText::new(&turn.question).size(13.0).color(theme::SOFT));
                    ui.add_space(6.0);
                    let (fill, stroke) = match &turn.answer {
                        Some(Err(_)) => (theme::RED.gamma_multiply(0.12), theme::RED.gamma_multiply(0.4)),
                        _ => (theme::TILE, theme::BORDER),
                    };
                    tile(fill, stroke).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match &turn.answer {
                            None => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Spinner::new().color(theme::ACCENT));
                                    ui.label(RichText::new("Je réfléchis…").color(theme::SOFT));
                                });
                            }
                            Some(Ok(text)) => {
                                CommonMarkViewer::new().show(ui, &mut self.md, text);
                            }
                            Some(Err(e)) => {
                                ui.label(RichText::new(e).color(theme::RED));
                            }
                        }
                    });
                    ui.add_space(16.0);
                }
            });
        ui.add_space(4.0);
    }

    /// Champ de saisie : tuile de verre, liseré d'accent quand il a le focus.
    fn input(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let busy = self.pending.is_some();
        let id = egui::Id::unique("input");
        let focus = ctx.animate_bool_with_time(id, ctx.memory(|m| m.has_focus(id)), theme::TRANSITION);
        let stroke = egui::Stroke::new(1.0 + focus * 0.5, lerp_color(theme::BORDER, theme::ACCENT, focus));
        let hint = if self.turns.is_empty() {
            "Une idée, une tâche… ou une question"
        } else {
            "Ta réponse…"
        };

        let edit = egui::Frame::new()
            .fill(theme::TILE)
            .stroke(stroke)
            .corner_radius(12.0)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.add_enabled(
                    !busy,
                    egui::TextEdit::singleline(&mut self.text)
                        .id(id)
                        .hint_text(RichText::new(hint).color(theme::SOFT))
                        .font(egui::FontId::proportional(18.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY),
                )
            })
            .inner;
        if !busy {
            edit.request_focus();
        }
        // TextEdit ne rend le focus que sur Entrée seule : Ctrl+Entrée se lit à part.
        let (enter, ctrl) = ui.input(|i| (i.key_pressed(Key::Enter), i.modifiers.command));
        if !busy && enter && (ctrl || edit.lost_focus()) && !self.text.trim().is_empty() {
            self.submit(ctx, ctrl);
        }
    }

    /// Barre d'aide façon console : touches dessinées suivies de l'action.
    fn prompts(&self, ui: &mut egui::Ui) {
        let items: &[(&str, &str)] = if self.pending.is_some() {
            &[("Échap", "Annuler")]
        } else {
            &[
                ("Entrée", "Noter"),
                ("Ctrl ⏎", "Demander"),
                ("Ctrl N", "Nouvelle"),
                ("Ctrl B", "Brief"),
                ("Ctrl H", "Masquer"),
                ("Ctrl ,", "Réglages"),
                ("Échap", "Réduire"),
            ]
        };
        ui.horizontal_wrapped(|ui| {
            for (i, (key, action)) in items.iter().enumerate() {
                if i > 0 {
                    ui.add_space(12.0);
                }
                keycap(ui, key);
                ui.label(RichText::new(*action).size(12.5).color(theme::SOFT));
            }
        });
    }
}

fn tile(fill: egui::Color32, stroke: egui::Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(14, 12))
}

/// Pastille « Au premier plan » : allumée (accent) quand la mascotte est épinglée.
fn pin_chip(ui: &mut egui::Ui, pinned: bool) -> egui::Response {
    let label = if pinned {
        "● Au premier plan"
    } else {
        "○ Au premier plan"
    };
    settings::chip(ui, label, pinned).on_hover_text("Épingler par-dessus toutes les fenêtres (Ctrl+P)")
}

/// Touche de clavier dessinée, comme les invites de bouton des menus de console.
fn keycap(ui: &mut egui::Ui, key: &str) {
    egui::Frame::new()
        .fill(theme::TILE_HI)
        .stroke(egui::Stroke::new(1.0, theme::BORDER))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(key).size(11.5).strong().color(theme::TEXT));
        });
}

fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    egui::Color32::from(egui::Rgba::from(a) * (1.0 - t) + egui::Rgba::from(b) * t)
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
            self.pet.touch(ctx.input(|i| i.time));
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

        let shortcut = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
        if shortcut(Key::Q) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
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
        if shortcut(Key::H) {
            self.speech = None;
            self.hide(&ctx);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            // dans l'ordre : annuler la question, couper la voix, réduire
            if self.settings.is_some() {
                self.close_settings(&ctx);
            } else if let Some(pending) = &self.pending {
                pending.cancel();
            } else if self.speech.is_some() {
                self.speech = None;
            } else if self.expanded {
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
