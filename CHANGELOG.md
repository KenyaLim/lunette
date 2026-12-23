# Changelog

## Unreleased

### Reliability

- Serialize configuration edits, merge changed fields, atomically replace private files and wait for queued writes during normal shutdown. Offer retry before discarding unsaved changes.
- Acknowledge planner writes individually. Retry failures and recover a validated local backup with `--restore-planner`.
- Use absolute local agenda dates, refresh visible calendars across date changes, and use monotonic time for elapsed sessions.
- Query players concurrently, handle property invalidation and missing metadata, reject stale covers, retry failed output monitoring, and lock each XDG profile to one instance.

### Desktop and tools

- Add a player selector, local playback timeline, seeking and optional shuffle, repeat, volume and cover tint.
- Add prioritized compact notices, optional audio events, DND, fullscreen hover protection and command-line controls.
- Add six color palettes, theme scheduling, three performance profiles, partial English UI and optional Mimi reactions.
- Add task editing, priority, search, filtering, snooze and deletion undo. Add multiple notes with search, undo and redo.
- Add Pomodoro history, configurable breaks, optional progression and opt-in session recovery with one-minute checkpoints.

Planner writes now use schema 2. Back up the XDG configuration directory before testing or downgrading.
