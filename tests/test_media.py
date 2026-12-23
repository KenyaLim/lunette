"""Launch only on a fresh session bus with a temporary configuration."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

APP = str(Path(__file__).resolve().parents[1] / "target/release/lunette")
PLAYER = "org.mpris.MediaPlayer2.Player"
PROPS = "org.freedesktop.DBus.Properties"
SERVICE = "io.github.lunette.Desktop"


class Player(dbus.service.Object):
    def __init__(self, name, playing):
        self.bus = dbus.SessionBus(private=True)
        self.bus.set_exit_on_disconnect(False)
        self.name = dbus.service.BusName("org.mpris.MediaPlayer2." + name, self.bus)
        super().__init__(self.bus, "/org/mpris/MediaPlayer2")
        self.playing = playing
        self.title = name
        self.calls = 0

    @dbus.service.method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        assert interface == PLAYER
        return dict(PlaybackStatus="Playing" if self.playing else "Paused",
                    CanControl=True, CanPlay=True, CanPause=True, CanSeek=True,
                    Position=dbus.Int64(1000000), Shuffle=False, LoopStatus="None",
                    Volume=0.4, Metadata=dbus.Dictionary({
                        "mpris:length": dbus.Int64(120000000),
                        "mpris:trackid": dbus.ObjectPath("/test/one"),
                        "xesam:title": self.title}, signature="sv"))

    @dbus.service.method(PLAYER)
    def PlayPause(self):
        self.calls += 1

    @dbus.service.signal(PROPS, signature="sa{sv}as")
    def PropertiesChanged(self, interface, changed, invalidated):
        pass


def until(predicate):
    deadline = time.monotonic() + 7
    ctx = GLib.MainContext.default()
    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)
        if predicate():
            return
        time.sleep(0.02)
    raise AssertionError("Timed out waiting for simulated player")


def test():
    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    assert not bus.name_has_owner(SERVICE)
    first = Player("First", False)
    second = Player("Second", True)
    with tempfile.TemporaryDirectory() as root:
        folder = Path(root) / "lunette"
        folder.mkdir()
        (folder / "config.json").write_text(json.dumps({
            "widgets": ["media"], "visualizer": True, "album_art": False, "event_track": False,
            "desktop_alerts": False, "language": "English"}))
        # Never connect to desktop audio. Record only process IDs and produce silence.
        fixture = Path(root) / "parec"
        fixture.write_text("""#!/usr/bin/python3 -I
import os, sys, time
assert "--device=@DEFAULT_MONITOR@" in sys.argv
with open(os.environ["METER_PIDS"], "a") as f:
    print(os.getpid(), file=f)
while True:
    os.write(1, bytes(1024))
    time.sleep(0.043)
""")
        fixture.chmod(0o700)
        pids = Path(root) / "meter-pids"
        pids.touch()
        def readers():
            return [pid for pid in pids.read_text().splitlines() if Path("/proc", pid).exists()]

        env = dict(os.environ, XDG_CONFIG_HOME=root, G_DEBUG="fatal-criticals",
                   METER_PIDS=str(pids), PATH=root + os.pathsep + os.environ["PATH"])
        p = subprocess.Popen([APP], env=env)
        try:
            until(lambda: bus.name_has_owner(SERVICE))
            panel = bus.get_object(SERVICE, "/io/github/lunette/Panel")
            actions = dbus.Interface(panel, "org.gtk.Actions")
            def track():
                return str(actions.Describe("track")[2][0])
            until(lambda: track() == "Second")
            until(lambda: len(readers()) == 1)
            second.playing = False
            second.PropertiesChanged(PLAYER, {"PlaybackStatus": "Paused"}, [])
            until(lambda: not readers())
            second.playing = True
            second.PropertiesChanged(PLAYER, {"PlaybackStatus": "Playing"}, [])
            until(lambda: len(readers()) == 1)
            subprocess.run([APP, "--island"], env=env, check=True)
            for i in range(30):
                second.title = "Song " + str(i)
                second.PropertiesChanged(PLAYER, {}, ["Metadata"])
            until(lambda: track() == "Song 29")
            subprocess.run([APP, "--play-pause"], env=env, check=True)
            until(lambda: second.calls == 1)
            second.bus.close()
            until(lambda: track() == "" and not readers())
            subprocess.run([APP, "--play-pause"], env=env, check=True)
            until(lambda: first.calls == 1)
            assert subprocess.run([APP], env=env, timeout=4).returncode != 0
            assert p.poll() is None
            print("PASS: active player, rapid invalidation, disappearance, shortcuts, instance lock, output monitor lifecycle")
        finally:
            p.terminate()
            p.wait(timeout=5)


if __name__ == "__main__":
    if sys.argv[1:] == ["--isolated"]:
        test()
    else:
        subprocess.run(["dbus-run-session", "--", sys.executable, "-I", __file__, "--isolated"], check=True)
