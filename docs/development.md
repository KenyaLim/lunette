# Development

```sh
cargo fmt --check
cargo test --release --locked
/usr/bin/python3 -I tests/test_agenda.py
sh tests/test_install.sh
cargo test --release --locked -- --ignored --nocapture
```

The last command opens a test window on a graphical desktop and measures
the process for 15 seconds per mode. It uses built-in defaults.
CPU time excludes child processes. Peak RSS is cumulative within the run.

The GTK main loop owns all UI state in `src/main.rs`. Register a tile in
`config::WIDGETS` and implement its construction in `widgets::Tiles::add`. Add the preference label in `preferences.rs`.
Use `Tiles::refresh` for background reads. The timer stops on collapse.
Media subscriptions stay active while the music widget is enabled.
Keep Linux data access in `metrics.rs`, MPRIS commands in `media.rs`,
preferences in `preferences.rs` and GTK CSS in `style.rs`.

`install.sh` installs an existing Rust release binary and Mimi icon into the user's
XDG data directory and registers a terminal-free application menu entry.
It uses standard Linux shell utilities, not Python. It does not build,
enable autostart, or change Cinnamon panel settings.
Installer tests use temporary directories, including paths with special
characters, and check reinstalling and independence from the source folder.


## Music pipeline

- `src/media.rs` subscribes to MPRIS playback and metadata signals. A playing player takes precedence over a paused one.
- `src/art.rs` resolves `mpris:artUrl` on a worker, decodes a scaled image and ignores stale results. Keep the host allowlist narrow. Do not forward credentials, follow redirects or use shell interpolation.
- `src/spectrum.rs` runs one `parec` child when a meter is mapped and the selected player is playing. Use the default sink monitor only. Never fall back to a microphone. A worker analyzes 512 mono samples at 12 kHz per frame using a Hann window and radix-2 FFT. GTK draws the latest levels at most about 23 times per second. There is no audio file or continuous repaint on silence.
- The calendar adapter uses the desktop's EDS bindings. The planner saves private data outside the repository. Keep personal settings, notes and tasks out of screenshots.

## Verification for 0.4

On Mint 22.3 Cinnamon X11, 18 Rust unit tests, 3 Python calendar fixtures
and the separate graphical test passed. Tests include local PNG scaling,
URL filtering, MPRIS metadata, silent audio and tone ordering. The X11
test used a simulated player, original local cover and synthetic PCM.
A separate short test confirmed that the desktop's actual output monitor
delivered data. Live HTTPS downloads from a streaming player, physical
multi-monitor placement and Google account sync remain unverified.

For documentation, run the GUI test in a separate session with sample
media and an empty calendar. Only set `LUNETTE_TEST_IMAGES` to an existing
private directory if you intend to capture the test window. It writes
the compact, expanded, tool and alert PNGs plus 40 music frames.
Review every image before publishing. The system tile displays overall
machine load, not the Lunette process.

## Verification for 0.3

14 Rust tests, 3 Python calendar fixtures and an X11 smoke test passed
on Cinnamon. The smoke test uses a temporary planner, checks the new
tabs, starts and pauses a timer, verifies a reminder while collapsed,
and reads back notes and tasks. Desktop alerts are disabled during the test.
Set `LUNETTE_QUICK_TEST=1` for a shorter run without the 15-second samples.

## Verification for 0.2

On Linux Mint 22.3 Cinnamon X11, 10 Rust tests, 3 Python calendar fixture tests and the graphical smoke test passed. A simulated MPRIS player produced a 233 × 34 compact panel and a 388 × 320 expanded panel. Live Google sync, transport commands against a physical player and multi-monitor placement remain unverified.

## Verification for 0.1 (historical)

On Linux Mint 22.3 Cinnamon X11, eight unit tests and the separate GTK
smoke test passed. The panel expanded from 126 × 34 to 324 × 183 and
returned to its original position. Preferences saved to a temporary
directory and matched the original settings on reload.

One release-mode smoke run without playerctl measured 35.6 MiB peak RSS
while compact and 44.4 MiB after expansion. Process CPU time was 0.02 s
and 0.05 s respectively over 15 s per mode. These are short samples from
the test process, not performance guarantees. Live playback and physical
multi-monitor placement still need testing.

## Verification for 0.5

27 Rust unit tests, 3 Python calendar tests and a separate Cinnamon X11
smoke test passed. The smoke test clicks Mimi independently, opens and
collapses the panel, exercises planner pages and preferences, switches
to a light palette with a larger right-hand mascot, then disables it.

One release test process per version, isolated session bus, no playback.
Each mode ran for 15 s. CPU time resolution is 0.01 s. VmHWM is the peak
resident memory of the process so far. Neither value includes helpers.

| Version | Mode | CPU seconds | VmHWM KiB |
| --- | --- | ---: | ---: |
| 0.4 | compact | 0.00 | 47184 |
| 0.4 | expanded | 0.03 | 48004 |
| 0.5 with Mimi awake | compact | 0.28 | 47016 |
| 0.5 with Mimi awake | expanded | 0.30 | 47956 |

The animated header costs CPU while awake. The small memory differences
are within normal run-to-run variation. Disable animations to save CPU.
Charging and low battery transitions were tested with simulated inputs.

The hover update hides Mimi in compact mode, so the earlier compact
benchmark with Mimi awake is historical. The X11 test drives the hover
controller with simulated entry, exit and reversal while ignoring the
desktop pointer. Check physical pointer crossings separately on Cinnamon.

### Cinnamon panel and positioning

The GTK smoke test checks a simulated drop, the home button and the saved
position in a temporary directory. To also test the D-Bus bridge, run
the following command on X11. Use a private session bus to avoid taking
ownership of a live applet's name.

```sh
dbus-run-session -- env LUNETTE_ISOLATED_BUS=1 cargo test --release --locked -- --ignored --nocapture
```

The Cinnamon applet owns io.github.lunette.Cinnamon while loaded. Rust
exports track and bands states and toggle, center and meter-visible actions
at io.github.lunette.Desktop, /io/github/lunette/Panel. No extra media
polling or audio capture runs in the applet. Removing the applet releases
the name and restores the floating window.

The isolated X11 bridge test passed. CJS received track changes and sent
click coordinates with a simulated panel. CJS drew seven bars via Cairo. Synthetic PCM verified changing D-Bus levels while GTK was hidden and an empty array when the applet unmapped. The live Cinnamon applet registered and the running release exported seven nonzero band values. Physical pointer dragging,
multi-monitor movement and rendering inside the live Cinnamon panel
still need manual verification.

The X11 smoke test also checks GTK placeholder colors for dark, light
and identical foreground/background settings. It verifies that rebuilding
the dashboard opens Home and that each navigation button selects its page.

The X11 test toggles transparency, confirms slider sensitivity and saves a 65% fill in solid mode. Both effective opacities stay at 100% until transparency is enabled again.
