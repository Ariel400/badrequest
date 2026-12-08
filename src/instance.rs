//! Une seule instance à la fois, via une socket Unix.
//!
//! Relancer le binaire (par exemple depuis un raccourci clavier) ne crée pas de doublon :
//! la nouvelle instance se connecte à la socket, ce qui réveille la première, puis s'arrête.

use std::{
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use eframe::egui;

fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("badrequest.sock")
}

/// Le rôle de ce processus.
pub enum Role {
    /// Une autre instance tourne déjà ; elle vient d'être réveillée.
    Secondary,
    /// Nous sommes l'instance principale. `None` si la socket n'a pas pu être créée
    /// (l'app fonctionne quand même, simplement sans réveil par raccourci).
    Primary(Option<UnixListener>),
}

pub fn claim() -> Role {
    let path = socket_path();
    if UnixStream::connect(&path).is_ok() {
        return Role::Secondary;
    }
    // socket orpheline d'une instance qui a planté : on la remplace
    let _ = std::fs::remove_file(&path);
    Role::Primary(UnixListener::bind(&path).ok())
}

/// À chaque connexion entrante, lève `wake` et réveille l'interface.
pub fn listen(listener: UnixListener, wake: Arc<AtomicBool>, ctx: egui::Context) {
    std::thread::spawn(move || {
        for _ in listener.incoming() {
            wake.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
    });
}
