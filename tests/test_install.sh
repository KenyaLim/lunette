#!/bin/sh
set -eu
root=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
temporary=$(mktemp -d)
trap 'rm -rf -- "$temporary"' EXIT
trap 'exit 1' HUP INT TERM
source="$temporary/source"
mkdir -p "$source/target/release" "$source/assets"
cp "$root/install.sh" "$source/install.sh"
printf '#!/bin/sh\nprintf ready' > "$source/target/release/lunette"
chmod 755 "$source/target/release/lunette"
cp "$root/assets/mimi.svg" "$source/assets/mimi.svg"
export XDG_DATA_HOME="$temporary/"'data space $cash `tick` "quote" %percent \slash'

sh "$source/install.sh" >/dev/null
sh "$source/install.sh" >/dev/null
test "$("$XDG_DATA_HOME/lunette/lunette")" = ready
grep -qx 'Terminal=false' "$XDG_DATA_HOME/applications/lunette.desktop"
if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$XDG_DATA_HOME/applications/lunette.desktop"
fi
printf '%s\n' 'PASS: install, reinstall, special paths and launcher validation'

unmanaged="$temporary/unmanaged"
mkdir -p "$unmanaged/lunette"
if XDG_DATA_HOME="$unmanaged" sh "$source/install.sh" >/dev/null 2>&1; then
    exit 1
fi
test ! -e "$unmanaged/applications/lunette.desktop"
printf '%s\n' 'PASS: preserve unmanaged directory'

existing="$temporary/existing"
mkdir -p "$existing/applications"
printf 'keep me\n' > "$existing/applications/lunette.desktop"
if XDG_DATA_HOME="$existing" sh "$source/install.sh" >/dev/null 2>&1; then
    exit 1
fi
test "$(cat "$existing/applications/lunette.desktop")" = 'keep me'
printf '%s\n' 'PASS: preserve unmanaged launcher'

if XDG_DATA_HOME="$temporary/a=b" sh "$source/install.sh" >/dev/null 2>&1; then
    exit 1
fi
test ! -e "$temporary/a=b"
printf '%s\n' 'PASS: reject unsupported path without writing'

mv "$source/target/release/lunette" "$source/target/release/saved"
if XDG_DATA_HOME="$temporary/missing" sh "$source/install.sh" >/dev/null 2>&1; then
    exit 1
fi
test ! -e "$temporary/missing"
printf '%s\n' 'PASS: missing build writes nothing'

mv "$source" "$temporary/moved-source"
test "$("$XDG_DATA_HOME/lunette/lunette")" = ready
printf '%s\n' 'PASS: launcher binary is independent of source directory'
