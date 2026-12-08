//! La vie de la bulle quand personne ne s'en sert : les jambes poussent, puis Badrequest
//! se balade, regarde au loin, fait coucou ou la sieste. Toute interaction le calme.

use std::time::Duration;

use eframe::egui::{self, Pos2, Rect};

use crate::{app::BUBBLE, avatar::Mood};

/// Secondes sans interaction avant que les jambes poussent.
const IDLE: f64 = 20.0;
/// Rayon de balade autour de l'endroit où on l'a posé, en pixels (borné par l'écran).
const ROAM: f32 = 300.0;
/// Distance minimale entre la bulle et le bord de l'écran pendant une balade.
const EDGE: f32 = 8.0;
/// Vitesse de marche, en pixels par seconde.
const SPEED: f32 = 70.0;
/// Vitesse de pousse / rentrée des jambes (fraction par seconde).
const GROW: f32 = 1.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Act {
    #[default]
    Rest,
    /// Marche jusqu'à cette abscisse.
    Walk(f32),
    Look,
    Wave,
    Nap,
}

#[derive(Default)]
pub struct Pet {
    /// Position actuelle de la fenêtre-bulle (coin haut-gauche).
    pos: Option<Pos2>,
    /// Centre des balades : là où on l'a posé en dernier.
    anchor: Option<Pos2>,
    /// Dernière position que nous avons imposée ; un écart = déplacé à la main.
    last_set: Option<Pos2>,
    /// Écran sur lequel il se trouve (bornes des balades).
    screen: Option<Rect>,
    act: Act,
    act_until: f64,
    legs: f32,
    last_active: f64,
    last_frame: f64,
}

impl Pet {
    pub fn pos(&self) -> Option<Pos2> {
        self.pos
    }

    pub fn legs(&self) -> f32 {
        self.legs
    }

    pub fn screen(&self) -> Option<Rect> {
        self.screen
    }

    pub fn set_screen(&mut self, screen: Rect) {
        self.screen = Some(screen);
    }

    pub fn is_walking(&self) -> bool {
        matches!(self.act, Act::Walk(_))
    }

    /// Position lue sur la fenêtre (suit les déplacements à la souris).
    pub fn observe(&mut self, pos: Pos2) {
        self.pos = Some(pos);
    }

    /// Position imposée par l'application.
    pub fn place(&mut self, pos: Pos2) {
        self.pos = Some(pos);
        self.last_set = Some(pos);
    }

    /// Quelqu'un s'occupe de lui : il arrête ce qu'il fait et le compteur d'inactivité repart.
    pub fn touch(&mut self, now: f64) {
        self.last_active = now;
        self.act = Act::Rest;
    }

    /// Avance d'une image. Renvoie l'humeur du scénario en cours, ou `None` s'il n'en joue
    /// aucun (l'application garde alors sa propre humeur).
    pub fn update(&mut self, ctx: &egui::Context, busy: bool) -> Option<Mood> {
        let now = ctx.input(|i| i.time);
        let dt = (now - self.last_frame).min(0.1) as f32;
        self.last_frame = now;
        if busy {
            self.touch(now);
        }
        let idle = now - self.last_active >= IDLE;

        let target = if idle { 1.0 } else { 0.0 };
        if self.legs != target {
            self.legs = (self.legs + (target - self.legs).signum() * dt * GROW).clamp(0.0, 1.0);
            ctx.request_repaint();
        }
        if !idle {
            self.act = Act::Rest;
            repaint_in(ctx, self.last_active + IDLE - now);
            return None;
        }

        match self.act {
            Act::Rest if now >= self.act_until => {
                let cur = self.pos.unwrap_or_default();
                if self.anchor.is_none() || self.last_set.is_none_or(|l| (l - cur).length() > 2.0) {
                    self.anchor = Some(cur); // déplacé à la main : c'est son nouveau chez-lui
                    self.screen = self.screen.map(|sc| screen_containing(sc, cur));
                }
                let (mut act, secs) = pick(rand(), rand(), self.anchor.unwrap_or(cur).x);
                if let (Act::Walk(x), Some(sc)) = (act, self.screen) {
                    act =
                        Act::Walk(x.clamp(sc.left() + EDGE, (sc.right() - BUBBLE[0] - EDGE).max(sc.left())));
                }
                self.act = act;
                self.act_until = now + secs;
            }
            Act::Rest => repaint_in(ctx, self.act_until - now),
            Act::Walk(tx) if self.legs >= 1.0 => {
                let mut p = self.pos.unwrap_or_default();
                let dir = (tx - p.x).signum();
                p.x = step(p.x, tx, SPEED * dt);
                self.place(p);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(p));
                if p.x == tx {
                    self.rest(now, 3.0, 4.0);
                }
                return Some(Mood::Walk(dir));
            }
            Act::Look | Act::Wave | Act::Nap if now >= self.act_until => self.rest(now, 3.0, 3.0),
            _ => {}
        }
        match self.act {
            Act::Look => Some(Mood::Look),
            Act::Wave => Some(Mood::Wave),
            Act::Nap => Some(Mood::Sleep),
            Act::Rest | Act::Walk(_) => None,
        }
    }

    /// Pause entre deux scénarios, de `min` à `min + spread` secondes.
    fn rest(&mut self, now: f64, min: f64, spread: f64) {
        self.act = Act::Rest;
        self.act_until = now + min + f64::from(rand()) * spread;
    }
}

/// Tire le prochain scénario : balade 40 %, regard au loin 20 %, coucou 20 %, sieste 20 %.
/// `r` choisit le scénario, `r2` la destination de la balade. Renvoie aussi sa durée.
fn pick(r: f32, r2: f32, anchor_x: f32) -> (Act, f64) {
    match r {
        r if r < 0.4 => (Act::Walk(anchor_x + (r2 * 2.0 - 1.0) * ROAM), 0.0),
        r if r < 0.6 => (Act::Look, 4.0),
        r if r < 0.8 => (Act::Wave, 4.0),
        _ => (Act::Nap, 10.0),
    }
}

/// L'écran (de même taille que `screen`) qui contient `p`, en supposant des écrans
/// identiques posés côte à côte ou les uns au-dessus des autres.
// ponytail: écrans de tailles différentes non gérés ; il faudrait lire la liste des
// écrans (xrandr) au lieu de la déduire
fn screen_containing(screen: Rect, p: Pos2) -> Rect {
    let size = screen.size();
    let tiles = egui::vec2(
        ((p.x - screen.left()) / size.x).floor(),
        ((p.y - screen.top()) / size.y).floor(),
    );
    screen.translate(tiles * size)
}

/// Avance `x` vers `target` d'au plus `max`, sans le dépasser.
fn step(x: f32, target: f32, max: f32) -> f32 {
    x + (target - x).clamp(-max, max)
}

fn repaint_in(ctx: &egui::Context, secs: f64) {
    ctx.request_repaint_after(Duration::from_secs_f64(secs.max(0.05)));
}

/// Nombre pseudo-aléatoire dans [0, 1), sans dépendance (la graine de `RandomState`
/// change à chaque appel).
fn rand() -> f32 {
    use std::hash::BuildHasher;
    (std::collections::hash_map::RandomState::new().hash_one(0u8) >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_covers_every_scenario_and_stays_in_range() {
        assert_eq!(pick(0.0, 0.0, 500.0).0, Act::Walk(500.0 - ROAM));
        assert_eq!(pick(0.39, 1.0, 500.0).0, Act::Walk(500.0 + ROAM));
        assert_eq!(pick(0.5, 0.5, 500.0).0, Act::Look);
        assert_eq!(pick(0.7, 0.5, 500.0).0, Act::Wave);
        assert_eq!(pick(0.9, 0.5, 500.0), (Act::Nap, 10.0));
    }

    #[test]
    fn step_moves_toward_target_without_overshooting() {
        assert_eq!(step(0.0, 10.0, 3.0), 3.0);
        assert_eq!(step(0.0, -10.0, 3.0), -3.0);
        assert_eq!(step(9.0, 10.0, 3.0), 10.0);
    }

    #[test]
    fn screen_containing_follows_the_bubble_across_monitors() {
        let left = Rect::from_min_size(Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        assert_eq!(screen_containing(left, egui::pos2(100.0, 900.0)), left);
        let right = screen_containing(left, egui::pos2(2500.0, 900.0));
        assert_eq!(right.min, egui::pos2(1920.0, 0.0));
        assert_eq!(right.size(), left.size());
        assert_eq!(screen_containing(right, egui::pos2(10.0, 10.0)), left);
    }

    #[test]
    fn rand_is_in_unit_interval() {
        assert!((0..1000).map(|_| rand()).all(|r| (0.0..1.0).contains(&r)));
    }
}
