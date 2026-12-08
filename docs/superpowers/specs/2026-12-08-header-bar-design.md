# Header bar, menu button and About dialog

Status: draft, awaiting approval. This amends the [version 1 design](2026-11-26-rs-timelog-design.md),
section 7 (“Menü”), as described under “Menu”.

## Why

The first row of the main window is a long row of text buttons: navigation, “Today”, Reload,
Open in editor, Reports, Settings, About and Quit. In a narrow window it wraps onto three rows.
It duplicates the native “Application” menu bar, which already holds every action including
Quit with Ctrl+Q. Quitting is also the job of the window manager, and About does not need a
prominent button. The user wants a compact, visually pleasing row with icons, like gtimelog’s
header bar with its home icon.

Separately, the forward arrow moves into the future. gtimelog disables it instead.

## What the user sees

The header bar arrangement follows gtimelog (variant 1 of the reviewed mockups):

```text
[‹|⌂|›]        Freitag, 4. Dezember 2026 · KW 49        [☰]
```

- Left: a linked group of three icon buttons: previous period, today (home icon), next period.
  Each has a localized tooltip and accessible name, and keeps its shortcut
  (Alt+←, Alt+Home, Alt+→).
- Centre: the period heading, unchanged in content. In a narrow window only the heading wraps,
  within its own space; the buttons stay on one row.
- Right: a menu button (three lines icon) that opens a menu below it:

  ```text
  Log neu einlesen
  Datei im Editor öffnen
  Berichte…
  Einstellungen…
  ──────────────
  Über rs-timelog
  ──────────────
  rs-timelog beenden      Strg+Q
  ```

  The labels are those of the current native menu, in both languages.

- The second row (period, view, search) and everything below are unchanged.

## Menu

- The menu is built in the interface (HTML), not as a native popup, so it looks the same on
  every platform and can be exercised by unit and end-to-end tests. It follows the usual
  menu-button pattern: Enter, Space or ↓ opens it and focuses the first item; ↑/↓, Home/End
  move; Enter activates; Esc or a click outside closes it and returns focus to the button.
  Choosing an item that does not open a dialog returns focus to the entry field, as the
  buttons do today.
- On Linux and Windows the native menu bar is removed, so the window has one row less.
  Ctrl+Q keeps quitting the app through a keyboard handler in the interface. On macOS the
  native menu bar stays as it is, because the system expects it; the menu button is shown
  there too.
- The tray menu is unchanged.
- Amendment to the design: the “Menü” of section 7 is this menu button; “Über” and “Beenden”
  are entries of it, not toolbar buttons.

## Forward navigation

- The view offers no next date when the next period would start after today (the current
  virtual day). The forward button is then disabled and Alt+→ does nothing, as in gtimelog.
- Week and month: if the next period has already begun but the date one step ahead lies after
  today, the target is today instead, so the anchor date never lies in the future. (Builder
  call, made so that switching to the day period cannot land in the future.)
- Computed in Rust, as all dates are; the interface only reads `nextDate`.

## About dialog

Shows, localized:

- the name and version (from the build, currently `0.1.0-rc.1`)
- the existing one-line description
- that rs-timelog is inspired by and compatible with gtimelog, linking to
  <https://github.com/gtimelog/gtimelog>
- the project URL <https://github.com/sercxanto/rs-timelog>
- “License: Apache-2.0”

Links open in the default browser through the opener plugin already in use.

## Approaches considered

- **Header layout:** icon buttons with the native menu bar kept (two rows remain, rejected);
  gtimelog-style header with a menu button and no menu bar (chosen). Of the two arrangements
  shown, the user chose the gtimelog one over “‹ date › ⌂”, in which the heading wraps to
  three lines in a narrow window.
- **Menu:** HTML menu (chosen: same look everywhere, testable) versus a native popup through
  Tauri’s `Menu.popup()` (native look and less code, but not reachable by the tests and
  placed by the compositor on Linux/Wayland).

## Left to the builder

- Icons: four small, self-drawn inline SVGs, no new dependency. Stroke style, size and colours
  that work in light and dark themes.
- Exact styling of the linked group, menu and hover states.
- Update the screenshots in `docs/images` and the affected parts of `docs/usage.md`.

## Non-goals

- No change to the second row, the list, the footer or the entry field.
- No new actions and no change to the tray menu.
