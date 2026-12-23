"""Regression for a null GIO connection on session bus loss. Requires X11."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

APP = str(Path(__file__).resolve().parents[1] / "target/release/lunette")


def test():
    with tempfile.TemporaryDirectory() as home:
        directory = Path(home) / "lunette"
        directory.mkdir()
        (directory / "config.json").write_text(json.dumps(
            {"widgets": ["media"], "visualizer": False, "album_art": False}
        ))
        bus = subprocess.Popen(
            ["dbus-daemon", "--session", "--nofork", "--print-address=1"],
            stdout=subprocess.PIPE, text=True
        )
        try:
            address = bus.stdout.readline().strip()
            assert address
            env = dict(os.environ, XDG_CONFIG_HOME=home, DBUS_SESSION_BUS_ADDRESS=address,
                       GIO_USE_VFS="local", NO_AT_BRIDGE="1")
            app = subprocess.Popen([APP], env=env)
            try:
                subprocess.run(["gdbus", "wait", "--session", "--timeout", "10",
                                "io.github.lunette.Desktop"], env=env, check=True)
                bus.terminate()
                bus.wait(timeout=5)
                time.sleep(2)
                assert app.poll() is None, "Unexpected exit after D-Bus disconnected"
                print("PASS: application survived loss of private session bus")
            finally:
                app.terminate()
                app.wait(timeout=5)
        finally:
            bus.terminate()
            bus.wait(timeout=5)


if __name__ == "__main__":
    test()
