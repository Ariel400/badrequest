//! Badrequest — un compagnon de bureau pour Obsidian : capture rapide dans l'Inbox
//! et assistant Claude, dans une bulle qui vit sur l'écran.
//!
//! Usage : `badrequest` (ouvert) ou `badrequest --bubble` (replié, pour le démarrage auto).

mod app;
mod avatar;
mod brief;
mod claude;
mod config;
mod instance;
mod pet;
mod settings;
mod theme;
mod vault;
mod voice;

use eframe::egui;

use crate::{app::App, instance::Role};

fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--brief") {
        brief_now();
        return Ok(());
    }
    let listener = match instance::claim() {
        Role::Secondary => return Ok(()),
        Role::Primary(listener) => listener,
    };

    prefer_x11();

    let expanded = !std::env::args().any(|a| a == "--bubble");
    let pinned = config::pinned();
    let mut viewport = egui::ViewportBuilder::default();
    // l'icône est embarquée dans le binaire ; si elle ne se décode pas, on garde celle par défaut
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/badrequest.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_title("Badrequest")
            .with_app_id("badrequest")
            .with_inner_size(if expanded { app::CARD } else { app::BUBBLE })
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_window_level(if pinned {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            })
            // fenêtre « utilitaire » : les gestionnaires en tuiles (i3, bspwm…) la laissent flotter
            .with_window_type(egui::X11WindowType::Utility),
        centered: true, // permet de déduire les bords de l'écran (voir App::init)
        ..Default::default()
    };
    eframe::run_native(
        "badrequest",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let app = App::new(expanded, pinned);
            if let Some(listener) = listener {
                instance::listen(listener, app.wake_flag(), cc.egui_ctx.clone());
            }
            Ok(Box::new(app))
        }),
    )
}

/// `badrequest --brief` : prépare le brief du jour dans le terminal (sans interface),
/// l'enregistre dans le coffre et le lit à voix haute. Pratique pour tester ou pour cron.
fn brief_now() {
    let today = chrono::Local::now().date_naive();
    let dirs = brief::project_dirs();
    eprintln!("Veille en cours (plusieurs minutes)…");
    match claude::brief(brief::prompt(today, &dirs), dirs).rx.recv() {
        Ok(Ok((text, _))) => {
            println!("{text}");
            match brief::save(today, &text) {
                Ok(path) => eprintln!("Enregistré : {}", path.display()),
                Err(e) => eprintln!("Non enregistré : {e}"),
            }
            if let Some(mut speech) = voice::say(&brief::spoken(&text)) {
                speech.wait();
            }
        }
        Ok(Err(e)) => {
            eprintln!("Échec du brief : {e}");
            std::process::exit(1);
        }
        Err(_) => std::process::exit(1),
    }
}

/// Sous Wayland, une application ne peut ni rester au premier plan ni choisir sa position
/// (protocole voulu ainsi). Si XWayland est disponible (`DISPLAY` défini), on passe par lui ;
/// sinon on reste en Wayland natif : tout marche, mais la bulle ne flotte plus au-dessus
/// des autres fenêtres et ne se promène pas.
fn prefer_x11() {
    let has_x = std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty());
    if has_x && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // SAFETY: appelé au démarrage, avant la création du moindre thread.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_icon_decodes() {
        let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/badrequest.png")).unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}
