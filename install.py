#!/usr/bin/env python3
"""Install an already-built Lunette for the current desktop user."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def desktop_string(value):
    return str(value).replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r").replace("\t", "\\t")


def desktop_exec(path):
    value = str(path)
    if any(character in value for character in "=\n\r\t"):
        raise ValueError("Path instalasi tidak boleh mengandung = atau karakter kontrol.")
    for character in ('\\', '"', '`', '$'):
        value = value.replace(character, "\\" + character)
    return desktop_string('"' + value.replace("%", "%%") + '"')


def atomic_write(path, content, mode):
    path.parent.mkdir(parents=True, exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(prefix=".lunette-", dir=path.parent)
    try:
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(content)
            os.fchmod(stream.fileno(), mode)
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def install(source, data):
    binary = source / "target/release/lunette"
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise ValueError("Build dulu dengan cargo build --release --locked, lalu ulangi instalasi.")
    destination = data / "lunette"
    launcher = data / "applications/lunette.desktop"
    entry = (
        "[Desktop Entry]\nType=Application\nName=Lunette\n"
        "Comment=Music, reminders and a small desktop companion\n"
        f"Exec={desktop_exec(destination / 'lunette')}\n"
        f"Icon={desktop_string(destination / 'mimi.svg')}\n"
        "Terminal=false\nCategories=Utility;\nKeywords=music;focus;notch;\n"
        "StartupNotify=false\nX-Lunette-Managed=true\n"
    )
    if destination.is_symlink() or (destination.exists() and not (destination / ".lunette-managed").is_file()):
        raise ValueError(f"Folder bukan milik installer Lunette: {destination}")
    if launcher.exists() and "X-Lunette-Managed=true" not in launcher.read_text():
        raise ValueError(f"Launcher sudah ada dan bukan milik installer Lunette: {launcher}")
    icon = (source / "assets/mimi.svg").read_bytes()
    atomic_write(destination / ".lunette-managed", b"Lunette\n", 0o644)
    atomic_write(destination / "lunette", binary.read_bytes(), 0o755)
    atomic_write(destination / "mimi.svg", icon, 0o644)
    atomic_write(launcher, entry.encode("utf-8"), 0o644)
    return launcher


def main():
    if os.geteuid() == 0:
        raise ValueError("Jalankan installer sebagai pengguna biasa, tanpa sudo.")
    data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
    if not data.is_absolute():
        data = Path.home() / ".local/share"
    launcher = install(Path(__file__).resolve().parent, data)
    if shutil.which("update-desktop-database"):
        subprocess.run(["update-desktop-database", str(launcher.parent)], check=False)
    print(f"Terpasang: {launcher}\nBuka menu aplikasi, cari Lunette. Pin ke panel untuk akses satu klik.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
