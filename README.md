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
- **Brief du matin** : chaque jour à partir de 8 h, il fait sa veille tech sur le web
  (Hacker News, GitHub Trending, Medium, blogs officiels, Reddit…), lit tes notes et ton code,
  puis te présente les news utiles et des pistes d'amélioration pour tes projets. Le brief
  est enregistré dans `Veille/AAAA-MM-JJ.md` et lu à voix haute si une voix est configurée.
- **Toujours là** : une bulle au premier plan que tu déplaces où tu veux. Elle se lance
  à la connexion, et ne crée jamais de doublon (relancer le binaire réveille celui qui tourne).
- **Vivant** : il cligne des yeux, réfléchit main au menton, lève les bras sur une erreur.
  Après 20 s d'inactivité, il se balade, regarde au loin, fait coucou ou la sieste.
- **Léger** : un seul binaire Rust, avatar dessiné en vectoriel (aucune image), et l'interface
  ne se redessine que quand une animation l'exige.

![La carte ouverte et les réglages](docs/card.png)

## Prérequis

- Linux, n'importe quelle distribution et n'importe quel bureau (voir la compatibilité
  ci-dessous), en session X11 ou Wayland.
- [Rust](https://rustup.rs) 1.88 ou plus récent.
- Un coffre [Obsidian](https://obsidian.md) (par défaut `~/Documents/Obsidian Vault`).
- Pour l'assistant, au choix (dans **Réglages**) :
  - [Claude Code](https://docs.claude.com/claude-code) installé et connecté (par défaut) ;
  - [Gemini CLI](https://github.com/google-gemini/gemini-cli) ou
    [Codex](https://github.com/openai/codex) (modèles GPT), installés et connectés ;
  - ou **n'importe quelle commande** qui lit la question sur son entrée standard et répond
    sur sa sortie standard : `llm -m gpt-4o`, `ollama run llama3`, un script maison…

  Sans assistant, la capture marche quand même.

### Compatibilité

Le binaire ne dépend que de bibliothèques présentes sur tout bureau Linux. Ce qui varie
d'un bureau à l'autre, c'est ce que le script d'installation peut configurer tout seul :

| Bureau | Bulle flottante | Démarrage auto | Raccourci `Super+I` |
| --- | --- | --- | --- |
| GNOME, Ubuntu, Budgie, Pantheon | ✅ | ✅ | ✅ automatique |
| XFCE | ✅ | ✅ | ✅ automatique |
| KDE Plasma, Cinnamon, MATE, LXQt | ✅ | ✅ | à ajouter dans les réglages (le script indique la commande) |
| i3, Sway, Hyprland, bspwm… | ✅ (fenêtre « utilitaire », reste flottante) | une ligne `exec` à ajouter (indiquée) | une ligne à ajouter (indiquée) |

Testé sous Ubuntu (GNOME, Wayland). Les autres bureaux suivent les standards freedesktop
(`.desktop`, XDG autostart, thème d'icônes hicolor) mais n'ont pas été essayés.

- **Session Wayland** : Badrequest passe par XWayland quand il est disponible, car Wayland
  ne permet pas à une application de rester au premier plan ni de choisir sa position.
  Sans XWayland, il démarre en Wayland natif : tout marche, sauf que la bulle ne reste
  pas au-dessus des autres fenêtres et ne se promène pas.
- **X11 sans compositeur** (i3 nu, XFCE avec la composition désactivée) : la transparence
  n'existe pas, la bulle a donc un fond noir. Active un compositeur (`picom`) pour l'éviter.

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
| `Entrée` | Ajoute la ligne à `Inbox.md` (confirmé par « Noté dans l'Inbox », la mascotte salue) |
| `Ctrl+Z` | Juste après une note : l'annule (la ligne quitte l'Inbox et revient dans le champ) |
| `Ctrl+Entrée` | Pose la question à l'assistant (on peut continuer à noter pendant qu'il réfléchit) |
| `Échap` | Ferme les réglages, annule la question en cours, coupe la voix, sinon replie en bulle (la conversation est gardée) |
| `F1` | Affiche ou masque les autres actions dans la barre du bas |
| `Ctrl+N` | Nouvelle conversation |
| `Ctrl+B` | Lance le brief tout de suite |
| `Ctrl+Maj+C` | Copie la dernière réponse |
| `Ctrl+P` ou pastille « Au premier plan » | Épingle la mascotte par-dessus toutes les fenêtres, ou la détache (choix mémorisé) |
| `Ctrl+,` ou pastille « Réglages » | Ouvre les réglages : assistant (avec bouton « Tester »), coffre, heure du brief, et en avancé projets et voix (`Ctrl+S` enregistre, `Échap` annule) |
| `Ctrl+H` | Masque la mascotte ; `Super+I` la fait revenir |
| `Ctrl+Q` | Quitte |

Toutes les actions de la barre du bas se cliquent aussi. Une erreur est expliquée en une
phrase avec l'action qui la corrige (« Ouvrir les réglages », « Réessayer ») ; le message
d'origine reste visible au survol de « Détail ».

Depuis un terminal : `badrequest --brief` prépare le brief, l'affiche, l'enregistre et le lit.

### Configuration

Tout se règle dans l'application : pastille **Réglages** de la carte (ou `Ctrl+,`).

Le coffre Obsidian est cherché, dans cet ordre :

1. la variable d'environnement `VAULT_DIR` ;
2. le fichier `~/.config/badrequest/vault` (une ligne : le chemin), écrit par
   `./install.sh --vault "/chemin/vers/mon coffre"` ;
3. `~/Documents/Obsidian Vault`.

Les réglages sont enregistrés dans de petits fichiers texte, modifiables aussi à la main, dans `~/.config/badrequest/` :

| Fichier | Contenu | Rôle |
| --- | --- | --- |
| `vault` | un chemin | Coffre Obsidian (voir ci-dessus) |
| `agent` | une commande | Assistant autre que Claude (Gemini, Codex, `llm`…). Vide : Claude Code |
| `model` | `sonnet`, `opus`, `haiku` ou un nom complet | Modèle Claude des questions et du brief (`./install.sh --model …`). Absent : modèle par défaut de Claude Code |
| `pinned` | `true` / `false` | Au premier plan ou non (modifié par `Ctrl+P`) |
| `brief_hour` | `8` | Heure à partir de laquelle le brief du jour est lancé |
| `projects` | un chemin par ligne | Dossiers de code que le brief peut **lire** pour proposer des améliorations |
| `voice` | une commande | Synthèse vocale : le texte arrive sur son entrée standard |

Exemple de `voice` avec [Piper](https://github.com/OHF-Voice/piper1-gpl) (local, hors ligne),
la voix rehaussée par ffmpeg pour un timbre plus jeune :

```sh
piper --model ~/.local/share/piper/fr_FR-siwis-medium.onnx --output-raw | ffmpeg -loglevel quiet -f s16le -ar 22050 -ac 1 -i - -af "asetrate=27500,aresample=22050,atempo=0.85" -f wav - | pw-play -
```

> **Le brief ne peut rien modifier** avec Claude : il n'y a droit qu'à la lecture (coffre et dossiers
> `projects`) et à la recherche web. C'est Badrequest qui enregistre le fichier du jour.
> X (Twitter) demande une connexion : seules les publications publiques trouvées par la
> recherche web peuvent apparaître.

Pour tirer le meilleur de l'assistant, place un `CLAUDE.md` à la racine du coffre :
[`examples/CLAUDE.md`](examples/CLAUDE.md) donne un point de départ (commandes `matin`,
`soir`, `semaine`, `cherche`…).

> **Permissions** : Claude est lancé avec `--permission-mode acceptEdits`. Il peut modifier
> les fichiers du coffre sans demander (c'est ce qui permet à `matin` de trier l'Inbox),
> mais ne peut exécuter aucune commande. Avec une autre commande, ce sont ses propres
> options qui décident (les modèles proposés pour Gemini et Codex autorisent la modification
> des fichiers du coffre). Ces assistants n'ont pas de session : Badrequest leur renvoie la
> conversation à chaque question, et le brief n'a accès au web que si l'outil sait chercher.

## Architecture

```
src/
├── main.rs      point d'entrée : instance unique, fenêtre
├── app.rs       interface : bulle, carte, conversation, raccourcis
├── avatar.rs    dessin vectoriel de Badrequest et de ses poses
├── pet.rs       vie de la bulle : inactivité, balades, scénarios
├── agent.rs     appel de l'assistant en arrière-plan : `claude -p` ou une commande
├── theme.rs     système de design : couleurs, mesures, composants partagés
├── brief.rs     brief du matin : consigne, horaire, enregistrement, résumé parlé
├── settings.rs  écran des réglages de la carte
├── voice.rs     lecture à voix haute via la commande configurée
├── config.rs    préférences dans ~/.config/badrequest
├── vault.rs     coffre Obsidian et écriture dans l'Inbox
├── instance.rs  instance unique via socket Unix
```

Construit avec [egui / eframe](https://github.com/emilk/egui) et
[egui_commonmark](https://github.com/lampsitter/egui_commonmark).

**Pourquoi XWayland ?** Sous Wayland, aucune application ne peut rester au premier plan ni
choisir sa position. Badrequest préfère donc XWayland quand il existe, et se replie sur
Wayland natif sinon (voir Compatibilité).

## Développement

```bash
cargo run              # lance la carte ouverte
cargo run -- --bubble  # lance replié en bulle
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

La CI GitHub Actions vérifie le format, clippy et les tests à chaque push.

## Contribuer

Les contributions sont les bienvenues : bugs, tests sur d'autres bureaux (KDE, Sway,
Hyprland…), idées, documentation.

- Un bug ou une idée : ouvre une [issue](https://github.com/Ariel400/badrequest/issues/new/choose).
- Du code : lis [CONTRIBUTING.md](CONTRIBUTING.md) (installation, coffre de test, style,
  pull requests). Les issues [`good first issue`](https://github.com/Ariel400/badrequest/labels/good%20first%20issue)
  sont un bon début.

Tout le monde suit le [code de conduite](CODE_OF_CONDUCT.md).

## Limites connues

- Les balades restent dans l'écran où il se trouve, en supposant des écrans de même taille
  côte à côte. Avec des écrans de tailles différentes, il peut déborder.
- L'icône de la fenêtre elle-même n'est pas appliquée sous XWayland (celle du menu, oui).
- Le raccourci clavier n'est configuré automatiquement que sous GNOME et XFCE.

## Licence

[MIT](LICENSE)
