//! Badrequest, dessiné en vectoriel avec le `Painter` d'egui : aucune image, net à toute taille.
//!
//! Le « 4 » fait l'antenne, les deux « 0 » font les yeux. Bras et jambes façon cartoon
//! des années 30 : membres souples, gants et baskets blancs.
//!
//! Repère de dessin : 104 × 140 unités, origine au centre du visage (rayon 52).

use std::time::Duration;

use eframe::egui::{self, Color32, Painter, Pos2, Stroke, pos2, vec2};

use crate::theme::{CORAL, EYE, INK, RIM, TEXT, WHITE};

/// Ce que ressent / fait Badrequest ; pilote les yeux, la bouche et la pose des bras.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Idle,
    Thinking,
    Error,
    Sleep,
    Look,
    Wave,
    /// Marche ; direction -1 (gauche) ou 1 (droite).
    Walk(f32),
}

impl Mood {
    /// Sous-titre affiché à côté de l'avatar dans la carte.
    pub fn status(self) -> &'static str {
        match self {
            Mood::Thinking => "Je réfléchis…",
            Mood::Look => "Je fais ma veille…",
            Mood::Error => "Bad request : 400",
            _ => "Inbox et assistant",
        }
    }

    fn animated(self) -> bool {
        !matches!(self, Mood::Idle | Mood::Error)
    }
}

/// Options de dessin.
pub struct Limbs {
    /// 0 = pas de jambes, 1 = jambes complètement sorties.
    pub legs: f32,
    /// Bras gantés (dans la bulle seulement : trop petits dans la carte).
    pub arms: bool,
}

/// Dessine Badrequest à la hauteur donnée et renvoie la zone cliquable / déplaçable.
pub fn draw(ui: &mut egui::Ui, height: f32, mood: Mood, limbs: Limbs) -> egui::Response {
    let s = height / 140.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(104.0 * s, height), egui::Sense::click_and_drag());
    let origin = pos2(rect.center().x, rect.top() + 88.0 * s);
    let pen = Pen {
        painter: ui.painter().clone(),
        origin,
        s,
    };
    let t = ui.input(|i| i.time) as f32;

    if limbs.legs > 0.0 {
        pen.legs(mood, limbs.legs, t);
    }
    pen.head();
    let blink = (mood == Mood::Idle && t % 4.0 < 0.13) || mood == Mood::Sleep;
    pen.eyes(mood, blink, t);
    pen.mouth(mood);
    if mood == Mood::Sleep {
        pen.snore(t);
    }
    if limbs.arms {
        pen.arms(mood, t);
    }

    // on ne redessine que quand l'animation l'exige (sinon : prochain clignement)
    let next = if mood.animated() || blink {
        0.016
    } else {
        4.0 - t % 4.0
    };
    ui.ctx().request_repaint_after(Duration::from_secs_f32(next));
    resp
}

/// Painter + changement de repère (unités de dessin -> pixels).
struct Pen {
    painter: Painter,
    origin: Pos2,
    s: f32,
}

impl Pen {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.s
    }

    fn stroke(&self, width: f32, color: Color32) -> Stroke {
        Stroke::new(width * self.s, color)
    }

    fn head(&self) {
        let four = [
            self.p(10.0, -50.0),
            self.p(10.0, -84.0),
            self.p(-16.0, -62.0),
            self.p(20.0, -62.0),
        ];
        for (w, color) in [(11.0, INK), (7.0, CORAL)] {
            self.painter.line(four.to_vec(), self.stroke(w, color));
            for pt in four {
                self.painter.circle_filled(pt, w * self.s / 2.0, color); // bouts arrondis
            }
        }
        self.painter
            .circle(self.origin, 52.0 * self.s, CORAL, self.stroke(3.0, INK));
    }

    fn eyes(&self, mood: Mood, blink: bool, t: f32) {
        let look = match mood {
            Mood::Thinking => vec2((t * 5.0).cos(), (t * 5.0).sin()) * 5.0,
            Mood::Look => vec2((t * 1.4).sin() * 6.0, 1.0),
            Mood::Walk(dir) => vec2(dir * 5.0, 1.0),
            _ => vec2(3.0, 2.0),
        };
        for ex in [-19.0, 19.0] {
            let c = self.p(ex, -6.0);
            if mood == Mood::Error {
                let k = 9.0 * self.s;
                self.painter
                    .line_segment([c - vec2(k, k), c + vec2(k, k)], self.stroke(5.0, EYE));
                self.painter
                    .line_segment([c + vec2(-k, k), c + vec2(k, -k)], self.stroke(5.0, EYE));
            } else if blink {
                let k = vec2(15.0 * self.s, 0.0);
                self.painter.line_segment([c - k, c + k], self.stroke(5.0, EYE));
            } else {
                self.painter
                    .circle(c, 13.0 * self.s, WHITE, self.stroke(6.0, EYE));
                self.painter.circle_filled(c + look * self.s, 4.0 * self.s, EYE);
            }
        }
    }

    /// Sourire en coin, ou moue en cas d'erreur.
    fn mouth(&self, mood: Mood) {
        let (y0, yc, y1) = if mood == Mood::Error {
            (30.0, 20.0, 28.0)
        } else {
            (26.0, 34.0, 28.0)
        };
        let curve = bezier(self.p(-14.0, y0), self.p(0.0, yc), self.p(14.0, y1));
        self.painter.line(curve, self.stroke(4.0, EYE));
    }

    /// Un « z » qui s'envole et s'efface pendant la sieste.
    fn snore(&self, t: f32) {
        let z = (t * 0.8).fract();
        self.painter.text(
            self.p(34.0 + 14.0 * z, -40.0 - 40.0 * z),
            egui::Align2::CENTER_CENTER,
            "z",
            egui::FontId::proportional((18.0 + 14.0 * z) * self.s),
            TEXT.gamma_multiply(1.0 - z),
        );
    }

    /// Jambes souples et baskets ; en marche, chaque pied se lève à son tour.
    fn legs(&self, mood: Mood, k: f32, t: f32) {
        let facing = match mood {
            Mood::Walk(d) => Some(d),
            _ => None,
        };
        for (x, side, phase) in [(-15.0, -1.0, 0.0), (15.0, 1.0, std::f32::consts::PI)] {
            let f = facing.unwrap_or(side); // au repos : pointes vers l'extérieur
            let step = (t * 9.0 + phase).sin();
            let (swing, lift) = if facing.is_some() {
                (step * 9.0, step.max(0.0) * 6.0)
            } else {
                (0.0, 0.0)
            };
            let hip = self.p(x, 44.0);
            let ankle = self.p(x + swing, 44.0 + 36.0 * k - lift);
            let knee = hip.lerp(ankle, 0.5) + vec2(f * 7.0, 0.0) * self.s;
            self.noodle(hip, knee, ankle);
            self.sneaker(ankle, f, k);
        }
    }

    /// Bras gantés ; la pose dépend de l'humeur.
    fn arms(&self, mood: Mood, t: f32) {
        let rest = |side: f32| vec2(side * 62.0, 44.0);
        let swing = vec2((t * 9.0).sin() * 9.0, 0.0);
        let (left, right) = match mood {
            Mood::Wave => (rest(-1.0), vec2(68.0 + (t * 10.0).sin() * 7.0, -36.0)),
            Mood::Thinking => (rest(-1.0), vec2(16.0, 40.0)), // main au menton
            Mood::Error => (vec2(-72.0, -16.0), vec2(72.0, -16.0)), // bras en l'air
            Mood::Look => (rest(-1.0), vec2(38.0, -36.0)),    // main en visière
            Mood::Walk(_) => (rest(-1.0) + swing, rest(1.0) - swing),
            _ => (rest(-1.0), rest(1.0)),
        };
        for (side, hand) in [(-1.0, left), (1.0, right)] {
            let shoulder = self.p(side * 48.0, 16.0);
            let h = self.p(hand.x, hand.y);
            let elbow = shoulder.lerp(h, 0.5) + vec2(side * 9.0, 4.0) * self.s;
            self.noodle(shoulder, elbow, h);
            self.glove(h, side);
        }
    }

    /// Membre « tuyau d'arrosage » : trait noir souple sur un liseré clair.
    fn noodle(&self, a: Pos2, c: Pos2, b: Pos2) {
        let pts = bezier(a, c, b);
        self.painter.line(pts.clone(), self.stroke(10.5, RIM));
        self.painter.line(pts, self.stroke(7.0, INK));
    }

    /// Gant blanc : paume + pouce. `side` : -1 main gauche, 1 main droite.
    fn glove(&self, at: Pos2, side: f32) {
        let st = self.stroke(2.2, INK);
        self.painter
            .circle(at + vec2(-side * 10.0, -7.0) * self.s, 6.5 * self.s, WHITE, st);
        self.painter.circle(at, 13.0 * self.s, WHITE, st);
        let k = vec2(6.0, 0.0) * self.s;
        let y = vec2(0.0, 2.0) * self.s;
        self.painter
            .line_segment([at - k + y, at + k + y], self.stroke(1.4, INK));
    }

    /// Basket à grosse semelle, pointe vers `f`, taille proportionnelle à `k`.
    fn sneaker(&self, ankle: Pos2, f: f32, k: f32) {
        let s = self.s * k;
        let r = egui::Rect::from_center_size(ankle + vec2(f * 8.0, 6.0) * s, vec2(36.0, 17.0) * s);
        self.painter
            .rect(r, 8.5 * s, WHITE, self.stroke(2.2, INK), egui::StrokeKind::Middle);
        let y = r.bottom() - 4.5 * s;
        let inset = 3.0 * self.s;
        self.painter.line_segment(
            [pos2(r.left() + inset, y), pos2(r.right() - inset, y)],
            self.stroke(1.6, INK),
        );
    }
}

/// Courbe de Bézier quadratique de `a` à `b`, tirée vers `c`.
fn bezier(a: Pos2, c: Pos2, b: Pos2) -> Vec<Pos2> {
    const STEPS: usize = 12;
    (0..=STEPS)
        .map(|i| {
            let u = i as f32 / STEPS as f32;
            let v = 1.0 - u;
            pos2(
                v * v * a.x + 2.0 * v * u * c.x + u * u * b.x,
                v * v * a.y + 2.0 * v * u * c.y + u * u * b.y,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_starts_and_ends_on_its_endpoints() {
        let (a, c, b) = (pos2(0.0, 0.0), pos2(5.0, 10.0), pos2(10.0, 0.0));
        let pts = bezier(a, c, b);
        assert_eq!(pts.first(), Some(&a));
        assert_eq!(pts.last(), Some(&b));
        assert!(pts.iter().all(|p| p.y >= 0.0 && p.y <= 5.0)); // jamais au-delà du contrôle
    }
}
