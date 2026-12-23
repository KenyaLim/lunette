# Development

```sh
cargo fmt --check
cargo check --locked
cargo clippy --all-targets --locked
cargo build --release --locked
cargo test --release --locked
/usr/bin/python3 -I tests/test_agenda.py
sh tests/test_install.sh
cargo test --release --locked -- --ignored --nocapture
```

The last command opens a test window on a graphical desktop and measures
the process for 15 seconds per mode. It uses built-in defaults.
Process CPU and reaped child CPU are separate. Peak RSS is cumulative within the run.

## Development build after 0.5.0

Rust 1.100.1 and GTK 3 were used for local verification. Directory locking uses stable Rust 1.89 or later. The two new direct dependencies already came through gtk-rs. `futures-channel` supplies write receipts and a bounded desktop event channel. `futures-util` supplies stream consumption and parallel player discovery. No additional packages were resolved in Cargo.lock.

- `storage.rs` replaces private files with unique exclusive temporary files, syncs file and directory and runs a FIFO worker for each store. Config requests carry both the base and the edited snapshot. The worker merges changes onto its last successful state. The app waits for queued saves after GTK quits. If a final write failed, a modal dialog offers Retry or an explicit exit with failure status. Retry resubmits only the last outstanding failed snapshot for each affected file.
- `reminders.rs` reads the original planner format and schema 2. Later unknown schema versions disable editing. Every changed save keeps the previous valid bytes as `planner.bak`. Restoration checks the backup before replacing the primary. The new fields hold task importance, extra notes, completed Pomodoros and an optional paused session. Do not open the same live profile with an older build.
- `focus.rs` uses GLib monotonic microseconds. Linux CLOCK_MONOTONIC excludes suspend time. Optional recovery uses the running timer callback to checkpoint once per elapsed minute, with immediate saves for start, pause, reset and graceful shutdown. The last successful snapshot opens paused. Scheduled reminders, session history dates and calendar labels use local wall time. `agenda.py` outputs ISO local dates. The visible calendar checks date, offset and cache age every 30 seconds. A changed date or offset invalidates a pending response. Relaunch the application if the desktop session bus itself is restarted.
- `media.rs` requests properties concurrently with a 900 ms request timeout. `media/transport.rs` advances a visible playing timeline locally at 500 ms intervals. The selected player's property updates and Seeked signals trigger resynchronization. SetPosition carries a typed track object path and signed microseconds. Optional player properties can still be read-only. Failed requests trigger a refresh. Background audio capture remains tied to visible meters, with a 10 s retry on backend failure.
- `events.rs` owns notice expiry and optional subscriptions. Output monitoring via pactl for system change notices reads sink metadata only. `platform.rs` owns manual CLI operations. `theme.rs` resolves palettes independently of the saved configuration and `i18n.rs` handles static UI strings.
- See the separate [GTK 4 migration plan](gtk4.md). GTK 3 is still the build target.

### Reproducing integration checks

Use the release build. The additional Python tests use the desktop's Python GI and dbus bindings, start private D-Bus sessions and set temporary configuration directories. They exercise the real GTK process. The media fixture supplies a silent replacement for parec in a temporary PATH and tracks its process IDs across pause, resume and player disappearance. It never reads desktop audio.

```sh
/usr/bin/python3 -I tests/test_media.py
/usr/bin/python3 -I tests/test_bus_loss.py
XDG_CONFIG_HOME="$(mktemp -d)" dbus-run-session -- env LUNETTE_ISOLATED_BUS=1 cargo test --release --locked -- --ignored --nocapture
```

A short X11 smoke run passed under Xephyr at 1366×768 and 1920×1080 (scale 1), and 2560×1440 (GDK_SCALE=2). These were separate virtual screens before the final D-Bus callback adjustment. Placement tests also exercise negative monitor coordinates. Physical multiple monitors and Wayland remain unverified.

### Measurement protocol

Isolated desktop smoke processes, no player. A second development run followed the D-Bus initialization adjustment and added repeated preference checks. Each mode uses 15 seconds. CPU percentage is seconds divided by elapsed time, relative to one core. VmHWM includes the process high-water mark up to each sample. Child CPU only counts processes reaped within the interval. A zero reading does not rule out live child activity.

| Build | Mode | CPU seconds | Approx. CPU | VmHWM KiB | Reaped child CPU seconds |
| --- | --- | ---: | ---: | ---: | ---: |
| be9560f | Compact | 0.040 | 0.27% | 48896 | Unmeasured |
| be9560f | Expanded | 0.500 | 3.33% | 49464 | Unmeasured |
| Intermediate | Compact | 0.010 | 0.07% | 49272 | 0.000 |
| Intermediate | Expanded | 0.500 | 3.33% | 49812 | 0.000 |
| Before checkpoint changes | Compact | 0.200 | 1.33% | 49400 | 0.000 |
| Before checkpoint changes | Expanded | 0.530 | 3.53% | 49940 | 0.000 |
| Latest | Compact | 0.000 | Below tick resolution | 47828 | 0.000 |
| Latest | Expanded | 0.440 | 2.93% | 47772 | 0.000 |

The latest sample followed a period of high system load during compilation. The kernel reported a slightly lower VmHWM for the second reading. Retain both raw readings and use the larger value for the observed peak. The CPU clock has 0.01 s resolution.

A separate 60-second sample ran the release binary before the shutdown retry and checkpoint changes under a private D-Bus session with an empty XDG configuration and no player. After a four-second warmup, /proc samples every ten seconds showed a CPU tick delta of zero (0.01 s granularity), RSS of 46952–47336 KiB and zero child processes at each sample. This is a short idle observation. It excludes initialization and cannot rule out short-lived subprocesses.

Allow for tick rounding and run-to-run variation. These samples do not establish a sustained CPU improvement or memory stability. The increased height of the music card includes the player choice row.

### Confirmed behavior

The latest build passed 41 Rust unit tests and one isolated Cinnamon/X11 smoke test. The smoke test included repeated application of Preferences, opening and collapsing during transitions, placement, task deletion and undo, planner readback, paused focus recovery, a failed planner flush against a corrupted fixture, successful retry after removing that fixture, and the Cinnamon lease. The modal shutdown buttons themselves have not been automated. Both isolated Python integration scripts passed. Six calendar fixtures and six installer assertions passed. Formatting, cargo check and the locked release build succeeded.

During failure injection, gio 0.18's on-connection name callback attempted to unwrap a missing connection during bus shutdown. The panel now subscribes to owner changes before requesting the name, handles disconnection explicitly and leaves the window available in floating mode. The media test also guards against killing the fixture when disconnecting one simulated player.

### Remaining checks

Clippy is missing from the local stable toolchain. Verify full translation coverage, long-running memory and redraw behavior, real playback and seek behavior across players, headset port naming, charging transitions, suspend and resume, and live Google accounts before tagging. The test harness observed unrelated GVfs mount and wsdd warnings in isolated sessions. The repository does not install any system packages.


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

The floating island now shows Mimi in compact mode by default. Earlier measurements before this change used hover-only visibility unless otherwise marked. The X11 test drives the hover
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
