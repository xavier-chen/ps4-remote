#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
app="$PWD/target/release/ps4-remote"
[[ -x "$app" ]] || { echo "Build the release executable first" >&2; exit 1; }
dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$dir"
entry="$dir/io.local.PS4Remote.desktop"
cat >"$entry" <<DESKTOP
[Desktop Entry]
Version=1.0
Type=Application
Name=PS4 遥控游玩
Comment=通过局域网连接 PlayStation 4
Exec="$app"
Icon=$PWD/ui/mark.svg
Categories=Game;
Keywords=PS4;Remote Play;chiaki;串流;
Terminal=false
StartupWMClass=ps4-remote
DESKTOP
if command -v desktop-file-validate >/dev/null; then desktop-file-validate "$entry"; fi
echo "$entry"
