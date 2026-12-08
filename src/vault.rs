//! Accès au coffre Obsidian : où il est, et comment on écrit dans l'Inbox.

use crate::config;

use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Dossier du coffre, par ordre de priorité :
/// 1. la variable d'environnement `VAULT_DIR` ;
/// 2. le fichier `~/.config/badrequest/vault` (une ligne : le chemin, `~` accepté),
///    écrit par `install.sh --vault <chemin>` ;
/// 3. `~/Documents/Obsidian Vault`.
pub fn dir() -> PathBuf {
    resolve(
        std::env::var_os("VAULT_DIR").map(PathBuf::from),
        config::read("vault"),
        &config::home(),
    )
}

fn resolve(env: Option<PathBuf>, config: Option<String>, home: &Path) -> PathBuf {
    if let Some(dir) = env.filter(|d| !d.as_os_str().is_empty()) {
        return dir;
    }
    match config.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => match c.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(c),
        },
        None => home.join("Documents/Obsidian Vault"),
    }
}

/// Fichier de capture rapide du coffre.
pub fn inbox() -> PathBuf {
    dir().join("Inbox.md")
}

/// Ajoute `- <stamp> <texte>` à la fin du fichier (créé s'il manque).
/// Les espaces multiples et retours à la ligne sont aplatis. Renvoie la ligne écrite
/// (pour pouvoir l'annuler), ou `None` si le texte est vide.
pub fn append_entry(path: &Path, text: &str, stamp: &str) -> io::Result<Option<String>> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Ok(None);
    }
    let line = format!("- {stamp} {text}\n");
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(line.as_bytes())?;
    Ok(Some(line))
}

/// Retire `line` si c'est toujours la dernière ligne du fichier (annulation d'une note).
pub fn remove_last_entry(path: &Path, line: &str) -> io::Result<bool> {
    let content = std::fs::read_to_string(path)?;
    match content.strip_suffix(line) {
        Some(rest) => std::fs::write(path, rest).map(|_| true),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_prefers_env_then_config_then_default() {
        let home = Path::new("/home/u");
        let env = Some(PathBuf::from("/env/vault"));
        let cfg = Some("~/Notes\n".to_string());
        assert_eq!(resolve(env, cfg.clone(), home), PathBuf::from("/env/vault"));
        assert_eq!(resolve(None, cfg, home), PathBuf::from("/home/u/Notes"));
        assert_eq!(
            resolve(None, Some("/abs/v".into()), home),
            PathBuf::from("/abs/v")
        );
        assert_eq!(
            resolve(Some(PathBuf::new()), Some("  ".into()), home),
            home.join("Documents/Obsidian Vault")
        );
    }

    #[test]
    fn append_flattens_text_and_skips_empty() {
        let path = std::env::temp_dir().join(format!("badrequest-inbox-{}.md", std::process::id()));
        std::fs::write(&path, "# Inbox\n").unwrap();

        let line = append_entry(&path, "  Appeler   le plombier \n", "2026-12-08 13:44").unwrap();
        assert!(append_entry(&path, "   ", "2026-12-08 13:45").unwrap().is_none());

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# Inbox\n- 2026-12-08 13:44 Appeler le plombier\n"
        );
        // annulation : la ligne disparaît, une seconde fois ne fait rien
        assert!(remove_last_entry(&path, &line.clone().unwrap()).unwrap());
        assert!(!remove_last_entry(&path, &line.unwrap()).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Inbox\n");
        std::fs::remove_file(path).unwrap();
    }
}
