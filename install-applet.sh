#!/bin/sh
set -eu
cd "$(dirname "$0")"
uuid=lunette@kenyalim
dest="${XDG_DATA_HOME:-$HOME/.local/share}/cinnamon/applets/$uuid"
if [ ! -x target/release/lunette ]; then
    cargo build --release --locked
fi
if [ -L "$dest" ] || { [ -e "$dest" ] && [ ! -f "$dest/.lunette-managed" ]; }; then
    echo "Folder sudah ada dan bukan milik installer Lunette: $dest" >&2
    exit 1
fi
mkdir -p "$dest"
touch "$dest/.lunette-managed"
install -m 644 assets/mimi.svg "cinnamon/$uuid/applet.js" "cinnamon/$uuid/metadata.json" "$dest/"
ln -sfn "$PWD/target/release/lunette" "$dest/lunette"
printf 'Terpasang di %s\nBuka Applets → Kelola → Lunette → +\n' "$dest"
