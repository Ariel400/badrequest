//! Brief du matin : veille tech sur le web et pistes d'amélioration pour les projets,
//! préparé par Claude puis enregistré dans le coffre (`Veille/AAAA-MM-JJ.md`).

use std::{io, path::PathBuf};

use chrono::{Local, NaiveDate, Timelike};

use crate::{config, vault};

/// Heure à partir de laquelle le brief du jour est lancé (réglage `brief_hour`).
const DEFAULT_HOUR: u32 = 8;

/// Le brief du jour est-il à lancer ? Oui à partir de l'heure prévue, s'il n'a pas déjà
/// été fait (`last`) ni tenté pendant cette session (`tried`).
pub fn due(
    now: chrono::DateTime<Local>,
    hour: u32,
    last: Option<NaiveDate>,
    tried: Option<NaiveDate>,
) -> bool {
    let today = now.date_naive();
    now.hour() >= hour && last != Some(today) && tried != Some(today)
}

pub fn hour() -> u32 {
    config::read("brief_hour")
        .and_then(|h| h.trim().parse().ok())
        .filter(|h| *h < 24)
        .unwrap_or(DEFAULT_HOUR)
}

pub fn last() -> Option<NaiveDate> {
    config::read("last_brief")?.trim().parse().ok()
}

/// Dossiers de code que Claude peut lire en plus du coffre (réglage `projects`,
/// un chemin par ligne, `~` accepté). Les dossiers inexistants sont ignorés.
pub fn project_dirs() -> Vec<String> {
    let home = config::home();
    config::read("projects")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(l),
        })
        .filter(|p| p.is_dir())
        .map(|p| p.display().to_string())
        .collect()
}

/// Consigne donnée à Claude.
pub fn prompt(today: NaiveDate, dirs: &[String]) -> String {
    let code = if dirs.is_empty() {
        String::new()
    } else {
        format!(
            " Tu peux aussi lire le code de ces dossiers : {}.",
            dirs.join(", ")
        )
    };
    format!(
        "Tu es Badrequest, l'assistant de veille de l'utilisateur. Nous sommes le {today}.\n\
         \n\
         1. Lis les notes du coffre (CLAUDE.md, Notes/, les dernières notes de Journal/) pour \
         connaître ses projets, leurs technologies et où ils en sont.{code}\n\
         2. Fais une veille des dernières 48 heures : nouveautés des technologies qu'il utilise \
         et grandes annonces tech. Sources : Hacker News, GitHub Trending, flux Medium \
         (https://medium.com/feed/tag/<sujet>), blogs officiels des outils concernés, Reddit, \
         et publications X publiques si la recherche en trouve. Vérifie les dates : ne garde \
         que du récent et du vérifiable, avec un lien.\n\
         3. Rédige le brief en français, en Markdown, exactement dans ce format :\n\
         \n\
         ## En bref\n\
         Trois ou quatre phrases chaleureuses et simples, sans lien, sans liste ni code : \
         elles seront lues à voix haute.\n\
         \n\
         ## Les news\n\
         Cinq à huit puces : **titre** — pourquoi c'est utile pour lui — [source](url)\n\
         \n\
         ## Pour tes projets\n\
         Une puce par projet concerné : une piste d'amélioration concrète, liée à une news ou \
         à une bonne pratique, en citant la note ou le fichier visé quand c'est possible.\n\
         \n\
         ## À essayer aujourd'hui\n\
         Une seule action de 30 minutes maximum.\n\
         \n\
         Réponds uniquement avec le brief, sans préambule ni conclusion."
    )
}

/// Enregistre le brief dans `Veille/AAAA-MM-JJ.md` (remplacé s'il existe déjà).
pub fn save(today: NaiveDate, text: &str) -> io::Result<PathBuf> {
    let dir = vault::dir().join("Veille");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{today}.md"));
    std::fs::write(
        &path,
        format!("---\ndate: {today}\ntype: veille\n---\n# Brief du {today}\n\n{text}\n"),
    )?;
    config::write("last_brief", &today.to_string())?;
    Ok(path)
}

/// Texte à lire à voix haute : la section « En bref », débarrassée du Markdown.
/// À défaut de section, le début du brief.
pub fn spoken(brief: &str) -> String {
    let section = brief
        .split("## ")
        .find_map(|s| s.strip_prefix("En bref"))
        .unwrap_or(brief);
    let text: String = section
        .lines()
        .take_while(|l| !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['*', '_', '`', '#'], "");
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(800)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32) -> chrono::DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 8, h, 30, 0).unwrap()
    }

    #[test]
    fn due_once_a_day_after_the_hour() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 8);
        let yesterday = NaiveDate::from_ymd_opt(2026, 12, 7);
        assert!(!due(at(7), 8, yesterday, None)); // trop tôt
        assert!(due(at(9), 8, yesterday, None));
        assert!(!due(at(9), 8, today, None)); // déjà fait
        assert!(!due(at(9), 8, yesterday, today)); // déjà tenté cette session
    }

    #[test]
    fn spoken_keeps_only_the_short_section_without_markdown() {
        let brief = "## En bref\nSalut ! **Rust 2.0** est sorti.\nBonne journée.\n\n## Les news\n- [lien](x)";
        assert_eq!(spoken(brief), "Salut ! Rust 2.0 est sorti. Bonne journée.");
        assert_eq!(spoken("Pas de section"), "Pas de section");
    }
}
