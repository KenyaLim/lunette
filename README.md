# Lunette

**Ultimate Dynamic Island on Linux**

A small floating panel for Linux Mint Cinnamon on X11. Click the clock to
see the date, control an MPRIS player, or check CPU, memory and battery.
Click it again to collapse. The gear opens preferences and the power icon
quits Lunette. If the clock is disabled, click the Lunette label instead.

Lunette is an independent MIT-licensed project written in Rust with GTK 3.
It runs locally with no account, telemetry or web service.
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

For media controls, optionally install `playerctl` with
`sudo apt install playerctl`. Check `playerctl -l` while a player is open. Restart Lunette after installing playerctl.
Media commands use GNU coreutils `timeout`. Missing players or metadata
show an unavailable state. CPU needs two samples. Unreadable metrics
appear as a dash.

## Customize

Save preferences once to create
`$XDG_CONFIG_HOME/lunette/config.json` (normally
`~/.config/lunette/config.json`). Preferences apply immediately on save.
For manual changes, quit first and restart afterwards. Example partial file:

```json
{
  "widgets": ["clock", "system", "media"],
  "position": "top-center",
  "monitor": -1,
  "offset_x": 0,
  "offset_y": 8,
  "width": 126,
  "height": 34,
  "expanded_width": 324,
  "radius": 17,
  "opacity": 98,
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

- List enabled tiles in display order. An empty list keeps the controls.
- Combine `top` or `bottom` with `left`, `center` or `right` using a hyphen.
  Monitor indices start at 0. Use -1 for primary. Positive offsets move
  right and down. Use negative Y for a gap above the bottom edge.
  Placement uses the monitor work area. Dimensions are minimums in GTK
  logical pixels. Text and themes may require more space.
- Opacity is a percentage. Colors use #RRGGBB. Transparency and rounded
  edges depend on the compositor.
- Clock options are `%H:%M`, `%H:%M:%S`, `%I:%M %p`, `%I:%M:%S %p`.
  Refresh controls media and metrics in seconds (1–300) while expanded.
- Missing or invalid fields use defaults. Numeric values are clamped.
  See `src/config.rs` for bounds.

Place optional GTK 3 CSS in `custom.css` beside the JSON file.
Selectors are `#lunette`, `#toggle`, `#clock` (date), `#media` and `#system`.
For example:

```css
#lunette #toggle label { color: #A9CBF9; }
#lunette #media { border-radius: 8px; }
```

## Development

```sh
cargo fmt --check
cargo test --locked
cargo test --release --locked -- --ignored --nocapture
```

The last command opens a test window on a graphical desktop and measures
the process for 15 seconds per mode. It uses built-in defaults.
CPU time excludes child processes. Peak RSS is cumulative within the run.

The GTK main loop owns all UI state in `src/main.rs`. Register a tile in
`config::WIDGETS` and implement its construction in `widgets::Tiles::add`.
Use `Tiles::refresh` for background reads. The timer stops on collapse.
Keep Linux data access in `metrics.rs`, MPRIS commands in `media.rs`,
preferences in `preferences.rs` and GTK CSS in `style.rs`.

Wayland and other desktop environments are unverified. No installer,
album artwork or animations are included in this starter.

## Starter verification

On Linux Mint 22.3 Cinnamon X11, eight unit tests and the separate GTK
smoke test passed. The panel expanded from 126 × 34 to 324 × 183 and
returned to its original position. Preferences saved to a temporary
directory and matched the original settings on reload.

One release-mode smoke run without playerctl measured 35.6 MiB peak RSS
while compact and 44.4 MiB after expansion. Process CPU time was 0.02 s
and 0.05 s respectively over 15 s per mode. These are short samples from
the test process, not performance guarantees. Live playback and physical
multi-monitor placement still need testing.
