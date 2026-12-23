# Customizing Lunette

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
  "height": 30,
  "expanded_width": 388,
  "radius": 18,
  "transparency": true,
  "opacity": 100,
  "background_opacity": 82,
  "animations": true,
  "animation_ms": 350,
  "font_family": "Ubuntu Sans",
  "font_weight": "Bold",
  "mascot": true,
  "mascot_side": "Kanan",
  "mascot_size": 46,
  "mascot_speed": 100,
  "sleep_seconds": 15,
  "expression": "Otomatis",
  "mascot_skin": "Mimi",
  "compact_music": true,
  "album_art": true,
  "online_art": true,
  "visualizer": true,
  "compact_visualizer": true,
  "tasks": true,
  "focus": true,
  "notes": true,
  "world": true,
  "desktop_alerts": true,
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
  the panel fill (0–100%) independently of overall opacity (20–100%).
  Set `transparency` to false to render both at 100% while keeping the
  two saved values. Older files retain their existing appearance.
  Identical foreground and background colors trigger contrasting text. Colors use #RRGGBB. Transparency and rounded
  edges depend on the compositor.
- Clock options are `%H:%M`, `%H:%M:%S`, `%I:%M %p`, `%I:%M:%S %p`.
  Refresh controls system metrics in seconds (1–300) while expanded.
- Missing or invalid fields use defaults. Numeric values are clamped.
  See [config.rs](../src/config.rs) for bounds.

## Music

| Key | Effect |
| --- | --- |
| `compact_music` | Show track information in the collapsed panel while playing. |
| `track_chars` | Maximum approximate character width of the compact title and artist. |
| `album_art` | Display a cover in both views. Disable to stop all artwork reads. |
| `online_art` | Permit HTTPS cover downloads from supported hosts. Local files still work when disabled. |
| `visualizer` | Enable the output monitor while playing with a visible spectrum. |
| `compact_visualizer` | Show a nine-bar meter when compact music is visible. Disable for lower idle activity. |

The spectrum uses the accent and secondary colors. To keep animated
tabs without audio capture, turn off `visualizer`. Setting `animation_ms`
to zero only disables UI transitions.

## Additional settings in the development build

| Key | Values and behavior |
| --- | --- |
| `preferred_player` | Full MPRIS bus name. Empty string selects automatically. Instance-specific names may change after restarting a player. |
| `art_accent` | Off by default. Average sampled cover color behind the play button. Uses the existing artwork policy. |
| `theme_mode` | `Kustom` (saved colors), `Terang`, `Gelap`, `Sistem` (GTK preference or dark theme name), `Jadwal`. Choosing a color preset selects Kustom. |
| `light_at`, `dark_at` | Local 24-hour times, initially 07:00 and 19:00. Scheduled CSS checks every 30 seconds. |
| `profile` | Balanced by default. Power Saver limits spectrum display to 10 Hz, slows metrics and Mimi, and skips artwork color sampling. Smooth shortens active Mimi frame intervals to 20 ms. |
| `language` | Indonesia or English. Restart after changing. Some strings remain Indonesian. |
| `event_seconds` | 1–60 seconds, default 5. New notices of equal priority replace the current one. Lower priority events are dropped. |
| `event_volume`, `event_mute`, `event_headphones` | Off by default. One optional pactl subscription reads default sink changes. Headphone status depends on the active port name. |
| `event_power`, `event_low`, `event_track`, `event_focus`, `event_task` | Enabled by default. Power events use UPower display device signals and Linux battery state. DND (`dnd`) suppresses these notices without cancelling timers. |
| `fullscreen_guard` | Off by default. Check the active X11 window via xprop on hover. Explicit clicks remain available. |
| `happy_task`, `happy_focus`, `bow` | Enable short celebrations (on) or an accessory for the built-in mascot (off). |
| `mascot_intensity`, `mascot_frequency` | Movement amplitude 0–120%, blink interval 2–30 animation seconds. |
| `work_minutes`, `short_minutes`, `long_minutes` | 1–720 minutes each. Defaults 25, 5 and 15. |
| `auto_focus`, `resume_focus` | Opt in to automatic progression or session recovery. Recovery records start, pause, reset and shutdown changes and checkpoints each minute while running. Recovered timers start paused. |

The color preview is local to Preferences. Cancel discards edits. Strawberry Milk, Blueberry Cream, Cotton Candy, Vanilla Latte, Midnight and Obsidian supply four colors each. The application can use higher contrast text over pale accents.

### Offline configuration commands

Close Lunette first. Export creates a new private file and excludes the planner and CSS. The configuration can contain a local image path and player name. Import applies known fields from a trusted JSON object and validates their values. Import and section resets keep one previous file in `config.before.json`.

```sh
./target/release/lunette --export ~/lunette-settings.json
./target/release/lunette --import ~/lunette-settings.json
./target/release/lunette --reset theme
```

Other reset names are `position`, `widgets`, `events` and `mascot`. Autostart uses a managed desktop file under the XDG autostart directory.

## GTK CSS

Place optional GTK 3 CSS in `custom.css` beside the JSON file.
Selectors are `#lunette`, `#toggle`, `#clock` (date), `#media`, `#album-art`, `#spectrum`, `#play-pause`, `#system`, `#now-playing`, `#song`, `#artist`, `#calendar`, `#day` and `#selected-day`.
For example:

```css
#lunette #toggle label { color: #A9CBF9; }
#lunette #media { border-radius: 8px; }
```

See [Mimi](mascot.md) for the rig and preferences. The default `mascot_side` value `Kanan` places Mimi outside the right edge next to the arrow. Saved side choices remain in effect. The floating island shows Mimi even without pointer hover by default. Set `mascot_peek` to false for hover-only visibility or `mascot` to false to hide her completely. Toggle individual reactions with boolean keys `breath`, `blink`, `hover`, `jump`, `dance`, `low`, `charge`, `sleep`, `greet`. For local images use `mascot_skin` set to `Gambar lokal` and an absolute `mascot_path`. Style the button with `#mascot`.


### Task form colors

GTK 3 uses the named color `placeholder_text_color` for empty entries.
Lunette mixes the effective text and background colors to keep hints
readable across themes. To override the hint color for this application,
put `@define-color placeholder_text_color #87768C;` in `custom.css`.
Other selectors include `#task-title`, `#task-time`, `#presets button`,
`#task-row`, `#task-error` and `#delete-task`.
