# Contribuer à Badrequest

Merci de vouloir aider ! Corrections de bugs, tests sur d'autres bureaux Linux, idées,
documentation : tout est bienvenu. Les échanges se font en français ou en anglais.

## Avant de commencer

- **Petit correctif** (faute, bug évident) : ouvre directement une pull request.
- **Nouvelle fonctionnalité ou gros changement** : ouvre d'abord une issue « Idée » pour en
  discuter. Ça évite de coder quelque chose qui ne sera pas fusionné.
- Les issues étiquetées `good first issue` sont un bon point d'entrée.

## Préparer l'environnement

- Linux (X11 ou Wayland), [Rust](https://rustup.rs) 1.88 ou plus récent.
- Les bibliothèques de développement d'egui/winit. Sous Debian/Ubuntu :

  ```bash
  sudo apt-get install -y libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libgl1-mesa-dev
  ```

- Facultatif : [Claude Code](https://docs.claude.com/claude-code) (ou une autre commande,
  voir le README) pour tester l'assistant. La capture marche sans.

## Builder, lancer, tester

```bash
cargo build
cargo run              # carte ouverte
cargo run -- --bubble  # replié en bulle
cargo run -- --brief   # brief du matin dans le terminal
cargo test
```

**Ne teste pas sur ton vrai coffre.** Badrequest écrit dans `Inbox.md` et lit
`~/.config/badrequest/`. Pour travailler dans un bac à sable :

```bash
mkdir -p /tmp/coffre-test
VAULT_DIR=/tmp/coffre-test XDG_CONFIG_HOME=/tmp/badrequest-config cargo run
```

Badrequest n'accepte qu'**une instance** : si la version installée tourne, `cargo run` la
réveille au lieu de démarrer. Quitte-la d'abord (`Ctrl+Q`).

Les tests sont dans des modules `#[cfg(test)]` à la fin de chaque fichier de `src/`. Ils ne
doivent dépendre ni d'un coffre réel, ni du réseau, ni d'un assistant installé (la CI n'en a pas).
Ajoute un test quand tu touches à de la logique (calculs, analyse de texte, fichiers) ;
le dessin et l'interface n'en demandent pas.

## Style de code

Active une fois les hooks git du dépôt : avant chaque commit, ils lancent `cargo fmt --check`
et `cargo clippy`, et vérifient le message de commit.

```bash
git config core.hooksPath .githooks
```

Ils font la même chose que la CI, que tu peux aussi lancer à la main :

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

- Formatage : `rustfmt` avec `max_width = 110` (voir `rustfmt.toml`).
- Aucun avertissement clippy toléré.
- Commentaires et textes de l'interface en français, comme le reste du code.
- Couleurs, tailles et composants visuels passent par `src/theme.rs` : aucune autre partie de
  l'interface ne choisit ses couleurs elle-même. La mascotte est dessinée dans `src/avatar.rs`
  (corps `CORAL` #F0997B, contours `INK` #1C1A1E) ; garde ses couleurs et son style.
- Pas de nouvelle dépendance sans en discuter dans l'issue : le projet reste un binaire léger.

L'architecture des fichiers est décrite dans le [README](README.md#architecture).

## Proposer une pull request

1. Fork le dépôt, puis crée une branche depuis `main` : `git switch -c corrige-balade-multi-ecran`.
2. Un sujet par PR, de préférence petit. Messages de commit et **titre de la PR** au format
   [Conventional Commits](https://www.conventionalcommits.org/fr/) :
   `type(portée): description`, en français.
   - types : `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore` ;
   - 72 caractères au plus pour cette première ligne ;
   - portée facultative, en minuscules : le module touché (`pet`, `avatar`, `history`…) ;
   - exemples : `fix(pet): la balade reste dans l'écran courant`, `feat: historique des conversations`.

   La PR est fusionnée en « Squash and merge » : son titre devient le commit sur `main`,
   c'est pourquoi la CI le vérifie.
3. Vérifie que `cargo fmt`, `cargo clippy` et `cargo test` passent.
4. Ouvre la PR vers `main` et remplis le modèle : quoi, pourquoi, comment tu as testé
   (bureau et session X11/Wayland si l'interface est concernée). Une capture d'écran aide
   beaucoup pour tout changement visuel.
5. La CI doit être verte. Une relecture suit ; réponds aux remarques par de nouveaux commits.

En contribuant, tu acceptes que ton code soit publié sous [licence MIT](LICENSE) et tu
t'engages à respecter le [code de conduite](CODE_OF_CONDUCT.md).
