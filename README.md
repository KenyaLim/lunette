# Lunette

**Ultimate Dynamic Island on Linux**

A small floating panel for Linux Mint Cinnamon on X11. Click the clock to
see your week, control an MPRIS player, or check CPU, memory and battery.
Click it again to collapse. The gear opens preferences and the power icon
quits Lunette. If the clock is disabled, click the Lunette label instead.

Lunette is an independent MIT-licensed project written in Rust with GTK 3.
The app has no telemetry, account or web server. Google sync is optional.
The GTK 3 Rust bindings are marked unmaintained upstream. This starter uses
them for Cinnamon X11 window placement. Reassess before long-term distribution.

## Build and run

Use current stable Rust and Cargo from [rustup](https://rustup.rs/).
Install the native build dependencies on Linux Mint 22.3, then build as
your normal user.

```sh
sudo apt install build-essential pkg-config libgtk-3-dev
cargo build --release --locked
./run.sh
```

The first build fetches dependencies. The launcher reuses the release
binary. Repeat the build after editing code or pulling updates.
On a machine with GTK 3 installed, the built binary also runs directly
without a Rust toolchain.

## Music and Google Calendar

Playback changes arrive over session D-Bus from MPRIS players. No playerctl
is needed. The pill shows the title and artist while playing. Open it for
previous, play/pause and next. A playing player takes precedence over a
paused one. The player must expose MPRIS and track metadata.

1. Enable Google Calendar in the widget preferences. Click **Google Calendar ↗**
   to open Mint Online Accounts. Choose Google and enable calendar access.
2. Allow time for Evolution Data Server (EDS) to sync, then click refresh.
   Select one of the next seven dates to see events. Scroll for more.
3. To disconnect, manage the account in Mint. Hiding the widget stops
   Lunette calendar reads. It does not remove the system account.

The Rust binary embeds a small read-only Python adapter for the desktop's
EDS bindings. It runs on demand in a separate process with a 12-second
timeout. It reads enabled Google calendars from the local registry,
including recurring instances. No calendar credentials or events are
written to Lunette's configuration. Sync and authentication are handled
by Mint and Google. Calendar titles are visible when expanded.

Optional calendar dependencies on Mint, if missing:

```sh
sudo apt install gnome-online-accounts-gtk evolution-data-server python3-gi gir1.2-ecal-2.0 gir1.2-edataserver-1.2 gir1.2-ical-3.0
```

## Customize

Save preferences once to create
`$XDG_CONFIG_HOME/lunette/config.json` (normally
`~/.config/lunette/config.json`). Preferences apply immediately on save.
For manual changes, quit first and restart afterwards. Example partial file:

```json
{
  "widgets": ["clock", "media", "calendar", "system"],
  "position": "top-center",
  "monitor": -1,
  "offset_x": 0,
  "offset_y": 8,
  "width": 126,
  "height": 34,
  "expanded_width": 388,
  "radius": 18,
  "opacity": 100,
  "background_opacity": 82,
  "animation_ms": 240,
  "compact_music": true,
  "track_chars": 20,
  "calendar_minutes": 10,
  "background": "#20202C",
  "foreground": "#F9EDF5",
  "accent": "#F4B8D7",
  "secondary": "#A9CBF9",
  "font_size": 14,
  "clock_format": "%H:%M",
  "refresh": 3,
  "always_on_top": true
}
```

- The old 0.1 default widget list gains the calendar on first load. Save
  preferences to persist your choice. Other orders are preserved.
- List enabled tiles in display order. An empty list keeps the controls.
- Combine `top` or `bottom` with `left`, `center` or `right` using a hyphen.
  Monitor indices start at 0. Use -1 for primary. Positive offsets move
  right and down. Use negative Y for a gap above the bottom edge.
  Placement uses the monitor work area. Dimensions are minimums in GTK
  logical pixels. Text and themes may require more space.
- Set animation_ms to zero to disable motion. background_opacity affects
  the panel fill independently of overall opacity. Both are percentages.
  Identical foreground and background colors trigger contrasting text. Colors use #RRGGBB. Transparency and rounded
  edges depend on the compositor.
- Clock options are `%H:%M`, `%H:%M:%S`, `%I:%M %p`, `%I:%M:%S %p`.
  Refresh controls system metrics in seconds (1–300) while expanded.
- Missing or invalid fields use defaults. Numeric values are clamped.
  See `src/config.rs` for bounds.

Place optional GTK 3 CSS in `custom.css` beside the JSON file.
Selectors are `#lunette`, `#toggle`, `#clock` (date), `#media`, `#system`, `#now-playing`, `#song`, `#artist`, `#calendar`, `#day` and `#selected-day`.
For example:

```css
#lunette #toggle label { color: #A9CBF9; }
#lunette #media { border-radius: 8px; }
```

## Development

```sh
cargo fmt --check
cargo test --release --locked
/usr/bin/python3 -I tests/test_agenda.py
cargo test --release --locked -- --ignored --nocapture
```

The last command opens a test window on a graphical desktop and measures
the process for 15 seconds per mode. It uses built-in defaults.
CPU time excludes child processes. Peak RSS is cumulative within the run.

The GTK main loop owns all UI state in `src/main.rs`. Register a tile in
`config::WIDGETS` and implement its construction in `widgets::Tiles::add`.
Use `Tiles::refresh` for background reads. The timer stops on collapse.
Media subscriptions stay active while the music widget is enabled.
Keep Linux data access in `metrics.rs`, MPRIS commands in `media.rs`,
preferences in `preferences.rs` and GTK CSS in `style.rs`.

Wayland and other desktop environments are unverified. No installer,
album artwork or animations are included in this starter.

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
