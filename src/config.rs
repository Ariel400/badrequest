//! Préférences persistantes : un petit fichier texte par réglage dans
//! `~/.config/badrequest/` (ou `$XDG_CONFIG_HOME/badrequest/`).

use std::{io, path::PathBuf};

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("badrequest")
}

/// Contenu du réglage `name`, s'il existe.
pub fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(dir().join(name)).ok()
}

pub fn write(name: &str, value: &str) -> io::Result<()> {
    std::fs::create_dir_all(dir())?;
    std::fs::write(dir().join(name), format!("{value}\n"))
}

/// Mascotte au premier plan ? Oui par défaut.
pub fn pinned() -> bool {
    parse_bool(read("pinned").as_deref(), true)
}

pub fn set_pinned(on: bool) -> io::Result<()> {
    write("pinned", if on { "true" } else { "false" })
}

fn parse_bool(value: Option<&str>, default: bool) -> bool {
    match value.map(str::trim) {
        Some("false" | "0" | "non") => false,
        Some("true" | "1" | "oui") => true,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bool_accepts_common_spellings_and_falls_back() {
        assert!(!parse_bool(Some("false\n"), true));
        assert!(parse_bool(Some(" 1 "), false));
        assert!(parse_bool(None, true));
        assert!(!parse_bool(Some("n'importe quoi"), false));
    }
}
