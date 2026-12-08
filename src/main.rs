//! Badrequest — un compagnon de bureau pour Obsidian : capture rapide dans l'Inbox
//! et assistant Claude, dans une bulle qui vit sur l'écran.
//!
//! Usage : `badrequest` (ouvert) ou `badrequest --bubble` (replié, pour le démarrage auto).

mod app;
mod avatar;
mod claude;
mod config;
mod instance;
mod pet;
mod theme;
mod vault;

use eframe::egui;

use crate::{app::App, instance::Role};

fn main() -> eframe::Result {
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
