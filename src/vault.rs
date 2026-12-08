//! Accès au coffre Obsidian : où il est, et comment on écrit dans l'Inbox.

use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Dossier du coffre : `$VAULT_DIR`, sinon `~/Documents/Obsidian Vault`.
pub fn dir() -> PathBuf {
    std::env::var_os("VAULT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Documents/Obsidian Vault")
        })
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
