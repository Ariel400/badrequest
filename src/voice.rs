//! Voix de Badrequest : le texte est envoyé à la commande de synthèse vocale choisie
//! par l'utilisateur (réglage `voice`, lancée avec `sh -c`, texte sur l'entrée standard).
//!
//! Exemple avec Piper : `piper --model ~/.local/share/piper/voix.onnx --output-raw | pw-play --rate 22050 -`

use std::{
    io::Write,
    os::unix::process::CommandExt as _,
    process::{Child, Command, Stdio},
};

use crate::config;

/// Une lecture en cours, interrompue quand elle est abandonnée (`Drop`).
pub struct Speech(Child);

impl Drop for Speech {
    fn drop(&mut self) {
        // la commande est souvent un tube (`piper | pw-play`) : on tue tout le groupe
        let group = format!("-{}", self.0.id());
        let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Speech {
    /// Attend la fin de la lecture.
    pub fn wait(&mut self) {
        let _ = self.0.wait();
    }
}

/// Lit `text` à voix haute si une voix est configurée. Renvoie la lecture en cours.
pub fn say(text: &str) -> Option<Speech> {
    say_with(&config::read("voice")?, text)
}

/// Lit `text` avec la commande `cmd` (utilisé aussi pour essayer une voix).
pub fn say_with(cmd: &str, text: &str) -> Option<Speech> {
    let cmd = cmd.trim();
    if cmd.is_empty() || text.trim().is_empty() {
        return None;
    }
    let mut child = Command::new("sh")
        .args(["-c", cmd])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0) // son propre groupe, pour pouvoir l'arrêter d'un coup
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes()); // stdin fermé ensuite : fin du texte
    }
    Some(Speech(child))
}
