//! Dialogue avec l'assistant, lancé dans le coffre en mode non interactif :
//! - par défaut Claude Code (`claude -p`), avec le modèle du réglage `model` ;
//! - ou n'importe quelle commande (réglage `agent`) : Gemini CLI, Codex (GPT), `llm`,
//!   `ollama run`… Elle reçoit la question sur l'entrée standard et répond sur la sortie
//!   standard. Elle ne garde pas de session : on lui renvoie la conversation à chaque fois.

use std::{
    io::{Read, Write},
    os::unix::process::CommandExt as _,
    path::PathBuf,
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

/// Commandes prêtes à l'emploi proposées dans les réglages.
pub const GEMINI: &str = "gemini --skip-trust --approval-mode auto_edit -p \"\"";
pub const CODEX: &str = "codex exec --skip-git-repo-check --sandbox workspace-write -";

/// Au-delà, on abandonne une question : l'assistant est sans doute bloqué (réseau, quota…).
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
    /// Arrête l'assistant ; la réponse devient « Question annulée. ».
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Commande choisie à la place de Claude Code (réglage `agent`), s'il y en a une.
fn command() -> Option<String> {
    let cmd = config::read("agent")?.trim().to_string();
    (!cmd.is_empty()).then_some(cmd)
}

/// Pose une question en arrière-plan.
///
/// L'assistant tourne dans le coffre, donc il lit son `CLAUDE.md` (commandes `matin`…).
/// Claude reprend la conversation `session` ; une autre commande reçoit `history`
/// (les échanges précédents) avant la question.
/// `acceptEdits` : Claude peut modifier les notes du coffre, mais pas lancer de commandes.
pub fn ask(prompt: String, session: Option<String>, history: String) -> Pending {
    if let Some(cmd) = command() {
        return spawn_command(cmd, with_history(&history, &prompt), TIMEOUT);
    }
    let mut args = vec!["--permission-mode".to_string(), "acceptEdits".into()];
    if let Some(id) = session.filter(|id| !id.is_empty()) {
        args.extend(["--resume".into(), id]);
    }
    spawn_claude(prompt, args, TIMEOUT)
}

fn with_history(history: &str, prompt: &str) -> String {
    if history.is_empty() {
        prompt.to_string()
    } else {
        format!("Notre conversation jusqu'ici :\n\n{history}\nNouvelle demande : {prompt}")
    }
}

/// Lance le brief du matin : lecture du coffre (et des dossiers `extra_dirs`) et recherche
/// web, sans aucun droit d'écriture. Le texte du brief revient comme une réponse normale.
pub fn brief(prompt: String, extra_dirs: Vec<String>) -> Pending {
    if let Some(cmd) = command() {
        return spawn_command(cmd, prompt, BRIEF_TIMEOUT);
    }
    let mut args = vec!["--allowedTools".to_string(), BRIEF_TOOLS.into()];
    for dir in extra_dirs {
        args.extend(["--add-dir".into(), dir]);
    }
    spawn_claude(prompt, args, BRIEF_TIMEOUT)
}

/// `--model <nom>` si le réglage `model` est renseigné (alias comme `sonnet`,
/// ou nom complet) ; sinon Claude Code garde son modèle par défaut.
fn model_args(setting: Option<&str>) -> Vec<String> {
    match setting.map(str::trim) {
        Some(m) if !m.is_empty() => vec!["--model".into(), m.into()],
        _ => vec![],
    }
}

fn spawn_claude(prompt: String, args: Vec<String>, timeout: Duration) -> Pending {
    let mut cmd = Command::new("claude");
    cmd.args(["-p", &prompt, "--output-format", "json"])
        .args(model_args(config::read("model").as_deref()))
        .args(&args);
    spawn(cmd, vault::dir(), None, timeout, parse_reply)
}

fn spawn_command(line: String, prompt: String, timeout: Duration) -> Pending {
    let mut cmd = Command::new("sh");
    cmd.args(["-c", &line]);
    spawn(cmd, vault::dir(), Some(prompt), timeout, parse_text)
}

/// Lance `cmd` dans le dossier `dir`, le coffre (et dans son propre groupe de processus, pour pouvoir
/// arrêter aussi ce qu'il lance), en lui donnant `input` sur l'entrée standard.
fn spawn(
    mut cmd: Command,
    dir: PathBuf,
    input: Option<String>,
    timeout: Duration,
    parse: fn(&str) -> Reply,
) -> Pending {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    thread::spawn(move || {
        if !dir.is_dir() {
            let _ = tx.send(Err(format!(
                "Coffre introuvable : {} (voir Réglages)",
                dir.display()
            )));
            return;
        }
        cmd.current_dir(dir)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let reply = match cmd.spawn() {
            Ok(mut child) => {
                if let (Some(mut stdin), Some(text)) = (child.stdin.take(), input) {
                    // écrit à part : une longue question ne doit pas bloquer la lecture
                    thread::spawn(move || stdin.write_all(text.as_bytes()));
                }
                run(child, &stop, timeout, parse)
            }
            Err(e) => Err(format!("Impossible de lancer l'assistant : {e}")),
        };
        // l'interface a pu être fermée entre-temps : rien à faire dans ce cas
        let _ = tx.send(reply);
    });
    Pending { rx, cancel }
}

/// Arrête le processus et tout son groupe (`sh -c` lance souvent d'autres programmes).
fn kill(child: &mut Child) {
    let group = format!("-{}", child.id());
    let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
    let _ = child.kill();
}

/// Attend la fin de l'assistant, en l'arrêtant s'il dépasse le délai ou si on annule.
fn run(mut child: Child, stop: &AtomicBool, timeout: Duration, parse: fn(&str) -> Reply) -> Reply {
    // les sorties sont lues en parallèle : un tube plein bloquerait l'assistant
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if stop.load(Ordering::Relaxed) => {
                kill(&mut child);
                return Err("Question annulée.".into());
            }
            Ok(None) if start.elapsed() > timeout => {
                kill(&mut child);
                return Err(format!("Pas de réponse après {} s, abandon.", timeout.as_secs()));
            }
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("Assistant : {e}")),
        }
    };
    let (stdout, stderr) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if status.success() {
        parse(&stdout)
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

/// Réponse d'une commande : sa sortie standard, telle quelle (pas de session).
fn parse_text(stdout: &str) -> Reply {
    match stdout.trim() {
        "" => Err("Réponse vide.".into()),
        text => Ok((text.to_string(), String::new())),
    }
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

/// Message court pour un échec : l'erreur JSON si Claude en a donné une, sinon la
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
            .unwrap_or_else(|| format!("L'assistant a échoué (code {}).", code.unwrap_or(-1))),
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

        assert_eq!(failure_message("", "", Some(2)), "L'assistant a échoué (code 2).");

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
        assert_eq!(
            run(child, &stop, TIMEOUT, parse_text).unwrap_err(),
            "Question annulée."
        );
    }

    #[test]
    fn command_reply_is_plain_stdout_and_history_comes_first() {
        assert_eq!(parse_text(" salut\n").unwrap(), ("salut".into(), String::new()));
        assert!(parse_text("\n").is_err());
        assert_eq!(with_history("", "Q"), "Q");
        assert!(with_history("Utilisateur : A\n", "Q").ends_with("Nouvelle demande : Q"));
    }

    #[test]
    fn command_gets_the_prompt_on_stdin() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "tr a-z A-Z"]);
        let p = spawn(cmd, "/".into(), Some("bonjour".into()), TIMEOUT, parse_text);
        assert_eq!(p.rx.recv().unwrap().unwrap().0, "BONJOUR");
        let missing = spawn(
            Command::new("true"),
            "/nulle/part".into(),
            None,
            TIMEOUT,
            parse_text,
        );
        assert!(
            missing
                .rx
                .recv()
                .unwrap()
                .unwrap_err()
                .starts_with("Coffre introuvable")
        );
    }
}
