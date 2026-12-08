#!/usr/bin/env bash
# Compile et installe Badrequest pour l'utilisateur courant :
#   - binaire dans ~/.local/bin/badrequest
#   - icône et lanceur dans le menu des applications
#   - démarrage automatique à la connexion (en bulle)
#   - raccourci GNOME Super+I (si gsettings est disponible)
#
# Usage : ./install.sh                  installe ou met à jour
#         ./install.sh --vault <chemin>  idem, en indiquant le coffre Obsidian
#         ./install.sh --uninstall       désinstalle
set -euo pipefail

BIN="$HOME/.local/bin/badrequest"
AUTOSTART="$HOME/.config/autostart/badrequest.desktop"
LAUNCHER="$HOME/.local/share/applications/badrequest.desktop"
ICONS="$HOME/.local/share/icons/hicolor"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/badrequest"
KEYS=org.gnome.settings-daemon.plugins.media-keys
KEY_PATH=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/badrequest/
KEY_SCHEMA="$KEYS.custom-keybinding:$KEY_PATH"

has_gnome_keys() { command -v gsettings >/dev/null && gsettings list-keys "$KEYS" >/dev/null 2>&1; }

# Liste des raccourcis personnalisés, avec ou sans le nôtre (python pour manipuler la liste proprement).
edit_keybindings() { # add|remove
  local current new
  current=$(gsettings get "$KEYS" custom-keybindings)
  new=$(python3 -I -c '
import ast, sys
cur = sys.argv[1].removeprefix("@as ")
items = ast.literal_eval(cur) if cur.strip() else []
path, op = sys.argv[2], sys.argv[3]
items = [i for i in items if i != path] + ([path] if op == "add" else [])
print(str(items))' "$current" "$KEY_PATH" "$1")
  gsettings set "$KEYS" custom-keybindings "$new"
}

VAULT=""
case "${1:-}" in
  --vault)
    [[ -n "${2:-}" ]] || { echo "Usage : $0 --vault <chemin du coffre>" >&2; exit 1; }
    VAULT=$(realpath -m -- "$2")
    [[ -d "$VAULT" ]] || { echo "Coffre introuvable : $VAULT" >&2; exit 1; }
    ;;
  --uninstall | "") ;;
  *) echo "Option inconnue : $1 (voir l'en-tête du script)" >&2; exit 1 ;;
esac

if [[ "${1:-}" == "--uninstall" ]]; then
  pkill -x badrequest 2>/dev/null || true
  rm -f "$BIN" "$AUTOSTART" "$LAUNCHER" "$ICONS/scalable/apps/badrequest.svg" "$ICONS/256x256/apps/badrequest.png"
  rm -rf "$CONFIG"
  if has_gnome_keys; then
    edit_keybindings remove
    gsettings reset-recursively "$KEY_SCHEMA" 2>/dev/null || true
  fi
  echo "Badrequest désinstallé."
  exit 0
fi

cd "$(dirname "$0")"
cargo build --release

if [[ -n "$VAULT" ]]; then
  mkdir -p "$CONFIG"
  printf '%s\n' "$VAULT" > "$CONFIG/vault"
  echo "Coffre configuré : $VAULT"
fi
install -Dm755 target/release/badrequest "$BIN"

install -Dm644 assets/badrequest.svg "$ICONS/scalable/apps/badrequest.svg"
install -Dm644 assets/badrequest.png "$ICONS/256x256/apps/badrequest.png"
gtk-update-icon-cache -q "$ICONS" 2>/dev/null || true

mkdir -p "$(dirname "$LAUNCHER")" "$(dirname "$AUTOSTART")"
sed "s|@BIN@|$BIN|" assets/badrequest.desktop > "$LAUNCHER"
sed "s|@BIN@|$BIN|" assets/badrequest-autostart.desktop > "$AUTOSTART"

if has_gnome_keys; then
  edit_keybindings add
  gsettings set "$KEY_SCHEMA" name 'Badrequest'
  gsettings set "$KEY_SCHEMA" command "$BIN"
  gsettings set "$KEY_SCHEMA" binding '<Super>i'
  echo "Raccourci Super+I configuré."
fi

# relance la nouvelle version
pkill -x badrequest 2>/dev/null || true
sleep 0.5
setsid -f "$BIN" --bubble >/dev/null 2>&1
echo "Badrequest installé dans $BIN et lancé."
