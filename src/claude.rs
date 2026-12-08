//! Dialogue avec Claude Code en mode non interactif (`claude -p`), lancé dans le coffre.

use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{config, vault};

/// Au-delà, on abandonne une question : `claude` est sans doute bloqué (réseau, quota…).
const TIMEOUT: Duration = Duration::from_secs(180);
/// Le brief du matin fouille le web : on lui laisse plus de temps.
const BRIEF_TIMEOUT: Duration = Duration::from_secs(900);
/// Outils du brief : lecture et recherche web uniquement, aucune modification ni commande.
const BRIEF_TOOLS: &str = "Read Glob Grep WebSearch WebFetch";
/// Longueur maximale d'un message d'erreur affiché.
const MAX_ERROR: usize = 300;

/// Une réponse : `(texte, id de session)` ou un message d'erreur lisible.
pub type Reply = Result<(String, String), String>;

/// Une question en cours : la réponse arrivera sur `rx`.
pub struct Pending {
    pub rx: Receiver<Reply>,
    cancel: Arc<AtomicBool>,
}

impl Pending {
    /// Arrête `claude` ; la réponse devient « Question annulée. ».
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Pose une question en arrière-plan.
///
/// Claude tourne dans le coffre, donc il lit son `CLAUDE.md` (commandes `matin`, `soir`…).
/// `session` reprend une conversation existante pour garder le fil.
/// `acceptEdits` : il peut modifier les notes du coffre, mais pas lancer de commandes.
pub fn ask(prompt: String, session: Option<String>) -> Pending {
    let mut args = vec!["--permission-mode".to_string(), "acceptEdits".into()];
    if let Some(id) = session {
        args.extend(["--resume".into(), id]);
    }
    spawn(prompt, args, TIMEOUT)
}

/// Lance le brief du matin : lecture du coffre (et des dossiers `extra_dirs`) et recherche
/// web, sans aucun droit d'écriture. Le texte du brief revient comme une réponse normale.
pub fn brief(prompt: String, extra_dirs: Vec<String>) -> Pending {
    let mut args = vec!["--allowedTools".to_string(), BRIEF_TOOLS.into()];
    for dir in extra_dirs {
        args.extend(["--add-dir".into(), dir]);
    }
    spawn(prompt, args, BRIEF_TIMEOUT)
}

/// `--model <nom>` si le réglage `model` est renseigné (alias comme `sonnet`,
/// ou nom complet) ; sinon Claude Code garde son modèle par défaut.
fn model_args(setting: Option<&str>) -> Vec<String> {
    match setting.map(str::trim) {
        Some(m) if !m.is_empty() => vec!["--model".into(), m.into()],
        _ => vec![],
    }
}

fn spawn(prompt: String, args: Vec<String>, timeout: Duration) -> Pending {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    thread::spawn(move || {
        let mut cmd = Command::new("claude");
        cmd.args(["-p", &prompt, "--output-format", "json"])
            .args(model_args(config::read("model").as_deref()))
            .args(&args)
            .current_dir(vault::dir())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let reply = match cmd.spawn() {
            Ok(child) => run(child, &stop, timeout),
            Err(e) => Err(format!("Impossible de lancer claude : {e}")),
        };
        // l'interface a pu être fermée entre-temps : rien à faire dans ce cas
        let _ = tx.send(reply);
    });
    Pending { rx, cancel }
}

/// Attend la fin de `claude`, en le tuant s'il dépasse le délai ou si on annule.
fn run(mut child: Child, stop: &AtomicBool, timeout: Duration) -> Reply {
    // les sorties sont lues en parallèle : un tube plein bloquerait `claude`
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if stop.load(Ordering::Relaxed) => {
                let _ = child.kill();
                return Err("Question annulée.".into());
            }
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                return Err(format!("Pas de réponse après {} s, abandon.", timeout.as_secs()));
            }
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("claude : {e}")),
        }
    };
    let (stdout, stderr) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if status.success() {
        parse_reply(&stdout)
    } else {
        Err(failure_message(&stdout, &stderr, status.code()))
    }
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_string(&mut s);
        }
        s
    })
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

/// Message court pour un échec : l'erreur JSON si `claude` en a donné une, sinon la
/// dernière ligne de stderr (les lignes d'avant sont souvent des avertissements sans
/// rapport, par exemple sur les règles de permissions).
fn failure_message(stdout: &str, stderr: &str, code: Option<i32>) -> String {
    let msg = match parse_reply(stdout) {
        Err(e) if !e.is_empty() && !e.starts_with("Réponse illisible") => e,
        _ => stderr
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("claude a échoué (code {}).", code.unwrap_or(-1))),
    };
    match msg.char_indices().nth(MAX_ERROR) {
        Some((i, _)) => format!("{}…", &msg[..i]),
        None => msg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_args_only_when_set() {
        assert_eq!(model_args(Some("sonnet\n")), ["--model", "sonnet"]);
        assert!(model_args(Some("  ")).is_empty());
        assert!(model_args(None).is_empty());
    }

    #[test]
    fn parses_success_error_and_garbage() {
        let ok = r#"{"type":"result","is_error":false,"result":" **OK** \n","session_id":"abc"}"#;
        assert_eq!(parse_reply(ok).unwrap(), ("**OK**".into(), "abc".into()));

        let err = r#"{"type":"result","is_error":true,"result":"quota","session_id":"abc"}"#;
        assert_eq!(parse_reply(err).unwrap_err(), "quota");

        assert!(parse_reply("pas du json").is_err());
    }

    #[test]
    fn failure_message_prefers_json_then_last_stderr_line() {
        let json = r#"{"is_error":true,"result":"Quota dépassé"}"#;
        assert_eq!(failure_message(json, "bruit\n", Some(1)), "Quota dépassé");

        let noisy = "Permission allow rule …\nPermission allow rule …\nError: Invalid API key\n\n";
        assert_eq!(failure_message("", noisy, Some(1)), "Error: Invalid API key");

        assert_eq!(failure_message("", "", Some(2)), "claude a échoué (code 2).");

        let long = "é".repeat(400);
        assert_eq!(failure_message("", &long, None).chars().count(), MAX_ERROR + 1);
    }

    #[test]
    fn run_cancels_a_hanging_process() {
        let child = Command::new("sleep")
            .arg("30")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stop = AtomicBool::new(true);
        assert_eq!(run(child, &stop, TIMEOUT).unwrap_err(), "Question annulée.");
    }
}
