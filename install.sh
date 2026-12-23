#!/bin/sh
set -eu
cd "$(dirname "$0")"

fail() {
    printf '%s\n' "$1" >&2
    exit 1
}

[ "$(id -u)" != 0 ] || fail 'Jalankan installer sebagai pengguna biasa, tanpa sudo.'
[ -f target/release/lunette ] && [ -x target/release/lunette ] ||
    fail 'Build dulu dengan cargo build --release --locked, lalu ulangi instalasi.'
[ -r assets/mimi.svg ] || fail 'Ikon assets/mimi.svg tidak ditemukan.'

data=${XDG_DATA_HOME:-"$HOME/.local/share"}
case "$data" in
    /*) ;;
    *) data="$HOME/.local/share" ;;
esac
case "$data" in
    *=*) fail 'Path instalasi tidak boleh mengandung =.' ;;
esac
if printf '%s' "$data" | LC_ALL=C grep -q '[[:cntrl:]]'; then
    fail 'Path instalasi tidak boleh mengandung karakter kontrol.'
fi
destination="$data/lunette"
launcher="$data/applications/lunette.desktop"
if [ -L "$destination" ] || { [ -e "$destination" ] && [ ! -f "$destination/.lunette-managed" ]; }; then
    fail "Folder bukan milik installer Lunette: $destination"
fi
if [ -L "$launcher" ] || { [ -e "$launcher" ] && ! grep -qx 'X-Lunette-Managed=true' "$launcher"; }; then
    fail "Launcher sudah ada dan bukan milik installer Lunette: $launcher"
fi

exec_path=$(printf '%s' "$destination/lunette" | sed 's/[\\"`$]/\\&/g; s/\\/\\\\/g; s/%/%%/g')
icon_path=$(printf '%s' "$destination/mimi.svg" | sed 's/\\/\\\\/g')
mkdir -p "$destination" "$data/applications"
temporary=''
trap 'if [ -n "$temporary" ]; then rm -f -- "$temporary"; fi' EXIT
trap 'exit 1' HUP INT TERM

copy_file() {
    temporary=$(mktemp "$3/.lunette-XXXXXX")
    install -m "$2" "$1" "$temporary"
    mv -fT -- "$temporary" "$3/$4"
    temporary=''
}

touch "$destination/.lunette-managed"
copy_file target/release/lunette 755 "$destination" lunette
copy_file assets/mimi.svg 644 "$destination" mimi.svg
temporary=$(mktemp "$data/applications/.lunette-XXXXXX")
cat > "$temporary" <<EOF
[Desktop Entry]
Type=Application
Name=Lunette
Comment=Music, reminders and a small desktop companion
Exec="$exec_path"
Icon=$icon_path
Terminal=false
Categories=Utility;
Keywords=music;focus;notch;
StartupNotify=false
X-Lunette-Managed=true
EOF
chmod 644 "$temporary"
mv -fT -- "$temporary" "$launcher"
temporary=''
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$data/applications" ||
        printf '%s\n' 'Launcher terpasang, tetapi cache menu belum diperbarui.' >&2
fi
printf 'Terpasang: %s\nBuka menu aplikasi, cari Lunette. Pin ke panel untuk akses satu klik.\n' "$launcher"
