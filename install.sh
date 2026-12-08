#!/usr/bin/env bash
# Compile et installe Badrequest pour l'utilisateur courant, sur n'importe quel bureau Linux :
#   - binaire dans ~/.local/bin/badrequest
#   - icône et lanceur dans le menu des applications (standard freedesktop)
#   - démarrage automatique à la connexion, en bulle (XDG autostart)
#   - raccourci Super+I configuré automatiquement sous GNOME et XFCE ;
#     ailleurs (KDE, Cinnamon, i3, Sway, Hyprland…), le script affiche quoi ajouter.
#
# Usage : ./install.sh                  installe ou met à jour
#         ./install.sh --vault <chemin>  idem, en indiquant le coffre Obsidian
#         ./install.sh --model <modèle>  idem, en choisissant le modèle Claude (sonnet, opus,
#                                        haiku ou un nom complet ; vide = défaut de Claude Code)
#         ./install.sh --uninstall       désinstalle
set -euo pipefail

BIN="$HOME/.local/bin/badrequest"
AUTOSTART="$HOME/.config/autostart/badrequest.desktop"
LAUNCHER="$HOME/.local/share/applications/badrequest.desktop"
ICONS="$HOME/.local/share/icons/hicolor"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/badrequest"
DESKTOP="${XDG_CURRENT_DESKTOP:-}"
DESKTOP="${DESKTOP,,}"

GNOME_KEYS=org.gnome.settings-daemon.plugins.media-keys
GNOME_PATH=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/badrequest/
GNOME_SCHEMA="$GNOME_KEYS.custom-keybinding:$GNOME_PATH"
XFCE_PROP='/commands/custom/<Super>i'

# Bureaux qui utilisent les raccourcis de gnome-settings-daemon.
is_gnome() {
  [[ "$DESKTOP" =~ gnome|unity|budgie|pantheon ]] &&
    command -v gsettings >/dev/null && gsettings list-keys "$GNOME_KEYS" >/dev/null 2>&1
}
is_xfce() { [[ "$DESKTOP" == *xfce* ]] && command -v xfconf-query >/dev/null; }
# Gestionnaires en tuiles : pas de démarrage XDG ni de raccourcis graphiques.
is_tiling() { [[ "$DESKTOP" =~ sway|i3|hyprland|river|bspwm|niri ]] || [[ -z "$DESKTOP" ]]; }

# Liste des raccourcis GNOME personnalisés, avec ou sans le nôtre.
gnome_keybindings() { # add|remove
  local current new
  current=$(gsettings get "$GNOME_KEYS" custom-keybindings)
  new=$(python3 -I -c '
import ast, sys
cur = sys.argv[1].removeprefix("@as ")
items = ast.literal_eval(cur) if cur.strip() else []
path, op = sys.argv[2], sys.argv[3]
items = [i for i in items if i != path] + ([path] if op == "add" else [])
print(str(items))' "$current" "$GNOME_PATH" "$1")
  gsettings set "$GNOME_KEYS" custom-keybindings "$new"
}

setup_shortcut() {
  if is_gnome; then
    gnome_keybindings add
    gsettings set "$GNOME_SCHEMA" name 'Badrequest'
    gsettings set "$GNOME_SCHEMA" command "$BIN"
    gsettings set "$GNOME_SCHEMA" binding '<Super>i'
    echo "Raccourci Super+I configuré (GNOME)."
  elif is_xfce; then
    xfconf-query -c xfce4-keyboard-shortcuts -p "$XFCE_PROP" -n -t string -s "$BIN"
    echo "Raccourci Super+I configuré (XFCE)."
  else
    cat <<EOF

Raccourci clavier : à ajouter à la main pour ton bureau ($DESKTOP), avec la commande
  $BIN
  - KDE Plasma     : Configuration > Clavier > Raccourcis > Ajouter une commande
  - Cinnamon, MATE : Clavier > Raccourcis > Raccourcis personnalisés
  - i3 / Sway      : bindsym \$mod+i exec $BIN
  - Hyprland       : bind = SUPER, I, exec, $BIN
EOF
  fi
  if is_tiling; then
    cat <<EOF

Démarrage automatique : ton gestionnaire ne lit peut-être pas ~/.config/autostart.
Ajoute dans sa configuration :
  - i3 / Sway      : exec $BIN --bubble
  - Hyprland       : exec-once = $BIN --bubble
EOF
  fi
}

remove_shortcut() {
  if is_gnome; then
    gnome_keybindings remove
    gsettings reset-recursively "$GNOME_SCHEMA" 2>/dev/null || true
  elif is_xfce; then
    xfconf-query -c xfce4-keyboard-shortcuts -p "$XFCE_PROP" -r 2>/dev/null || true
  fi
}

VAULT="" MODEL="" UNINSTALL=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --vault)
      [[ -n "${2:-}" ]] || { echo "Usage : $0 --vault <chemin du coffre>" >&2; exit 1; }
      VAULT=$(realpath -m -- "$2")
      [[ -d "$VAULT" ]] || { echo "Coffre introuvable : $VAULT" >&2; exit 1; }
      shift 2 ;;
    --model)
      [[ $# -ge 2 ]] || { echo "Usage : $0 --model <modèle>  (\"\" pour le défaut)" >&2; exit 1; }
      MODEL="$2"; MODEL_SET=1
      shift 2 ;;
    --uninstall) UNINSTALL=1; shift ;;
    *) echo "Option inconnue : $1 (voir l'en-tête du script)" >&2; exit 1 ;;
  esac
done

if [[ -n "$UNINSTALL" ]]; then
  pkill -x badrequest 2>/dev/null || true
  rm -f "$BIN" "$AUTOSTART" "$LAUNCHER" "$ICONS/scalable/apps/badrequest.svg" "$ICONS/256x256/apps/badrequest.png"
  rm -rf "$CONFIG"
  remove_shortcut
  echo "Badrequest désinstallé."
  exit 0
fi

command -v cargo >/dev/null || { echo "Rust est requis : https://rustup.rs" >&2; exit 1; }
cd "$(dirname "$0")"
cargo build --release

if [[ -n "$VAULT" ]]; then
  mkdir -p "$CONFIG"
  printf '%s\n' "$VAULT" > "$CONFIG/vault"
  echo "Coffre configuré : $VAULT"
fi
if [[ -n "${MODEL_SET:-}" ]]; then
  mkdir -p "$CONFIG"
  if [[ -n "$MODEL" ]]; then
    printf '%s\n' "$MODEL" > "$CONFIG/model"
    echo "Modèle configuré : $MODEL"
  else
    rm -f "$CONFIG/model"
    echo "Modèle : défaut de Claude Code"
  fi
fi
install -Dm755 target/release/badrequest "$BIN"

install -Dm644 assets/badrequest.svg "$ICONS/scalable/apps/badrequest.svg"
install -Dm644 assets/badrequest.png "$ICONS/256x256/apps/badrequest.png"
gtk-update-icon-cache -q "$ICONS" 2>/dev/null || true

mkdir -p "$(dirname "$LAUNCHER")" "$(dirname "$AUTOSTART")"
sed "s|@BIN@|$BIN|" assets/badrequest.desktop > "$LAUNCHER"
sed "s|@BIN@|$BIN|" assets/badrequest-autostart.desktop > "$AUTOSTART"

setup_shortcut

# relance la nouvelle version, détachée du terminal
pkill -x badrequest 2>/dev/null || true
sleep 0.5
setsid -f "$BIN" --bubble >/dev/null 2>&1
echo "Badrequest installé dans $BIN et lancé."
command -v claude >/dev/null || echo "Note : la commande 'claude' est introuvable ; l'assistant sera indisponible (la capture marche)."
