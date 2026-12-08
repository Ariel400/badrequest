//! Badrequest — un compagnon de bureau pour Obsidian : capture rapide dans l'Inbox
//! et assistant Claude, dans une bulle qui vit sur l'écran.
//!
//! Usage : `badrequest` (ouvert) ou `badrequest --bubble` (replié, pour le démarrage auto).

mod app;
mod avatar;
mod claude;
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

    // GNOME sous Wayland ignore « toujours au premier plan » et la position des fenêtres :
    // on passe par XWayland, où les deux fonctionnent.
    // SAFETY: appelé au démarrage, avant la création du moindre thread.
    unsafe { std::env::remove_var("WAYLAND_DISPLAY") };

    let expanded = !std::env::args().any(|a| a == "--bubble");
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
            .with_always_on_top(),
        centered: true, // permet de déduire les bords de l'écran (voir App::init)
        ..Default::default()
    };
    eframe::run_native(
        "badrequest",
        options,
        Box::new(move |cc| {
            let app = App::new(expanded);
            if let Some(listener) = listener {
                instance::listen(listener, app.wake_flag(), cc.egui_ctx.clone());
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_icon_decodes() {
        let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/badrequest.png")).unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}
