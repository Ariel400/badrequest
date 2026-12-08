//! Dialogue avec Claude Code en mode non interactif (`claude -p`), lancé dans le coffre.

use std::{
    process::Command,
    sync::mpsc::{self, Receiver},
};

use crate::vault;

/// Une réponse : `(texte, id de session)` ou un message d'erreur lisible.
pub type Reply = Result<(String, String), String>;

/// Pose une question en arrière-plan ; le résultat arrive sur le `Receiver`.
///
/// Claude tourne dans le coffre, donc il lit son `CLAUDE.md` (commandes `matin`, `soir`…).
/// `session` reprend une conversation existante pour garder le fil.
/// `acceptEdits` : il peut modifier les notes du coffre, mais pas lancer de commandes.
pub fn ask(prompt: String, session: Option<String>) -> Receiver<Reply> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut cmd = Command::new("claude");
        cmd.args([
            "-p",
            &prompt,
            "--output-format",
            "json",
            "--permission-mode",
            "acceptEdits",
        ])
        .current_dir(vault::dir());
        if let Some(id) = &session {
            cmd.args(["--resume", id]);
        }
        let reply = match cmd.output() {
            Ok(o) if o.status.success() => parse_reply(&String::from_utf8_lossy(&o.stdout)),
            Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
            Err(e) => Err(format!("Impossible de lancer claude : {e}")),
        };
        // l'interface a pu être fermée entre-temps : rien à faire dans ce cas
        let _ = tx.send(reply);
    });
    rx
}

/// Décode la sortie de `claude -p --output-format json`.
fn parse_reply(stdout: &str) -> Reply {
    let v: serde_json::Value =
        serde_json::from_str(stdout).map_err(|e| format!("Réponse illisible : {e}"))?;
    let text = v["result"].as_str().unwrap_or_default().trim().to_string();
    if v["is_error"].as_bool() == Some(true) {
        return Err(text);
    }
    Ok((text, v["session_id"].as_str().unwrap_or_default().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_success_error_and_garbage() {
        let ok = r#"{"type":"result","is_error":false,"result":" **OK** \n","session_id":"abc"}"#;
        assert_eq!(parse_reply(ok).unwrap(), ("**OK**".into(), "abc".into()));

        let err = r#"{"type":"result","is_error":true,"result":"quota","session_id":"abc"}"#;
        assert_eq!(parse_reply(err).unwrap_err(), "quota");

        assert!(parse_reply("pas du json").is_err());
    }
}
