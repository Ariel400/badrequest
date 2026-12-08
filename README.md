<p align="center"><img src="assets/badrequest.svg" width="120" alt="Badrequest"></p>

# Badrequest

[![CI](https://github.com/Ariel400/badrequest/actions/workflows/ci.yml/badge.svg)](https://github.com/Ariel400/badrequest/actions/workflows/ci.yml)

**Un compagnon de bureau pour Obsidian.** Une petite bulle cartoon qui vit sur ton écran :
un raccourci, tu tapes une idée, elle atterrit dans ton Inbox. Ou tu poses une question,
et Claude te répond en connaissant tout ton coffre.

Quand tu ne t'en sers pas, ses jambes poussent et il part se balader.

![Les poses de Badrequest : repos, marche, coucou, réflexion, erreur 400, regard au loin](docs/poses.png)

> Son nom et sa tête viennent de l'erreur HTTP **400 Bad Request** : le « 4 » fait l'antenne,
> les deux « 0 » font les yeux.

## Fonctionnalités

- **Capture éclair** : `Super+I`, une ligne, `Entrée`. Elle est ajoutée à `Inbox.md`
  avec la date et l'heure. Pas besoin d'ouvrir Obsidian.
- **Assistant** : `Ctrl+Entrée` envoie la question à [Claude Code](https://docs.claude.com/claude-code),
  lancé dans ton coffre. Il lit ton `CLAUDE.md`, garde le fil de la conversation et affiche
  ses réponses en Markdown.
- **Toujours là** : une bulle au premier plan que tu déplaces où tu veux. Elle se lance
  à la connexion, et ne crée jamais de doublon (relancer le binaire réveille celui qui tourne).
- **Vivant** : il cligne des yeux, réfléchit main au menton, lève les bras sur une erreur.
  Après 20 s d'inactivité, il se balade, regarde au loin, fait coucou ou la sieste.
- **Léger** : un seul binaire Rust, avatar dessiné en vectoriel (aucune image), et l'interface
  ne se redessine que quand une animation l'exige.

![La carte ouverte](docs/card.png)

## Prérequis

- Linux avec un bureau **GNOME** (testé sous Ubuntu, Wayland via XWayland). Autres bureaux :
  tout fonctionne sauf la création automatique du raccourci clavier.
- [Rust](https://rustup.rs) 1.88 ou plus récent.
- Un coffre [Obsidian](https://obsidian.md) (par défaut `~/Documents/Obsidian Vault`).
- Pour l'assistant : [Claude Code](https://docs.claude.com/claude-code) installé et connecté
  (la commande `claude` doit être dans le `PATH`). Sans lui, la capture marche quand même.

## Installation

```bash
git clone https://github.com/Ariel400/badrequest.git
cd badrequest
./install.sh
```

Le script :

- compile et installe le binaire dans `~/.local/bin/badrequest` ;
- installe l'icône et un lanceur dans le menu des applications ;
- ajoute le **démarrage automatique en arrière-plan** à la connexion (replié en bulle,
  3 s après l'ouverture de session) ;
- configure le raccourci `Super+I` (GNOME) ;
- relance Badrequest.

Désinstallation : `./install.sh --uninstall`.

## Utilisation

| Action | Effet |
| --- | --- |
| `Super+I` ou clic sur la bulle | Ouvre la carte |
| Glisser la bulle | La déplace (elle se balade ensuite autour de ce point) |
| `Entrée` | Ajoute la ligne à `Inbox.md` |
| `Ctrl+Entrée` | Pose la question à Claude |
| `Ctrl+N` | Nouvelle conversation |
| `Échap` | Annule la question en cours, sinon replie en bulle (la conversation est gardée) |
| `Ctrl+Q` | Quitte |

### Configuration

Le coffre Obsidian est cherché, dans cet ordre :

1. la variable d'environnement `VAULT_DIR` ;
2. le fichier `~/.config/badrequest/vault` (une ligne : le chemin), écrit par
   `./install.sh --vault "/chemin/vers/mon coffre"` ;
3. `~/Documents/Obsidian Vault`.

Si Claude ne répond pas en 3 minutes, la question est abandonnée ; `Échap` l'annule avant.

Pour tirer le meilleur de l'assistant, place un `CLAUDE.md` à la racine du coffre :
[`examples/CLAUDE.md`](examples/CLAUDE.md) donne un point de départ (commandes `matin`,
`soir`, `semaine`, `cherche`…).

> **Permissions** : Claude est lancé avec `--permission-mode acceptEdits`. Il peut modifier
> les fichiers du coffre sans demander (c'est ce qui permet à `matin` de trier l'Inbox),
> mais ne peut exécuter aucune commande.

## Architecture

```
src/
├── main.rs      point d'entrée : instance unique, fenêtre
├── app.rs       interface : bulle, carte, conversation, raccourcis
├── avatar.rs    dessin vectoriel de Badrequest et de ses poses
├── pet.rs       vie de la bulle : inactivité, balades, scénarios
├── claude.rs    appel de `claude -p` en arrière-plan
├── vault.rs     coffre Obsidian et écriture dans l'Inbox
├── instance.rs  instance unique via socket Unix
└── theme.rs     palette
```

Construit avec [egui / eframe](https://github.com/emilk/egui) et
[egui_commonmark](https://github.com/lampsitter/egui_commonmark).

**Pourquoi XWayland ?** Sous Wayland, GNOME ne laisse pas une application rester au premier
plan ni choisir sa position. Badrequest force donc le backend X11 (XWayland), où les deux
fonctionnent.

## Développement

```bash
cargo run              # lance la carte ouverte
cargo run -- --bubble  # lance replié en bulle
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

La CI GitHub Actions vérifie le format, clippy et les tests à chaque push.

## Limites connues

- Les balades restent dans l'écran où il se trouve, en supposant des écrans de même taille
  côte à côte. Avec des écrans de tailles différentes, il peut déborder.
- L'icône de la fenêtre elle-même n'est pas appliquée sous XWayland (celle du menu, oui).
- Le raccourci clavier n'est configuré automatiquement que sous GNOME.

## Licence

[MIT](LICENSE)
