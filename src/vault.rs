//! Accès au coffre Obsidian : où il est, et comment on écrit dans l'Inbox.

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
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("badrequest/vault");
    resolve(
        std::env::var_os("VAULT_DIR").map(PathBuf::from),
        std::fs::read_to_string(config).ok(),
        &home,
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
/// Les espaces multiples et retours à la ligne sont aplatis. Renvoie `false` si le texte est vide.
pub fn append_entry(path: &Path, text: &str, stamp: &str) -> io::Result<bool> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Ok(false);
    }
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "- {stamp} {text}")?;
    Ok(true)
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

        assert!(append_entry(&path, "  Appeler   le plombier \n", "2026-12-08 13:44").unwrap());
        assert!(!append_entry(&path, "   ", "2026-12-08 13:45").unwrap());

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# Inbox\n- 2026-12-08 13:44 Appeler le plombier\n"
        );
        std::fs::remove_file(path).unwrap();
    }
}
