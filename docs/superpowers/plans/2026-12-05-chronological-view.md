# Chronological view and entry field implementation plan

> **For agentic workers:** Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Checkboxes track the work.

**Goal.** Display activity intervals, the day heading and the entry row as specified in the [approved design](../specs/2026-12-05-chronological-view-design.md).

**Architecture.** Rust uses chrono to supply the start and end times and the localized date heading through Tauri. React and TypeScript format durations for display. The elapsed-time indicator uses the existing timer interface.

**Constraints.** Use synthetic data for every example and test run. Generate TypeScript bindings from Rust with ts-rs. The display changes apply to the main window. Reports, the CLI and the log file keep their existing formats.

**Review focus.** Check zero duration at the start of a virtual day, a search that hides the preceding entry, ISO week numbers at New Year, the entry field before today's first entry, and the color of an entire break row in both themes.

## Task 1: Show intervals in the chronological list

- [x] In `app/src-tauri/src/view.rs`, test that the first entry starts and ends at the same time. For a search result ending at 00:15 whose preceding entry was at 23:50 on the same virtual day, assert a start of 23:50 and a duration of 25 minutes. In `app/src/components/MainWindow.test.tsx`, check the three cells in order, for example `['0 h 25 min', '(23:50–00:15)', 'Sketch']`. In `app/src/format.test.ts`, check the formatted durations for 0, 60 and 125 minutes.
- [x] Run `mise exec -- cargo test -p rs-timelog view::tests` and `mise -C app exec -- npm test -- src/components/MainWindow.test.tsx src/format.test.ts`. Confirm that the new assertions fail on the current display.
- [x] Add `start_time: String` to `DayEntryView` in `app/src-tauri/src/dto.rs`. In `entry_view`, populate it with `format_hhmm(entry.start.time())`. Preserve the meanings of `time` and the optional duration for existing callers. Run the Rust tests, include the generated `app/src/bindings/DayEntryView.ts` and update typed test fixtures.
- [x] Add `formatDuration(minutes: number): string` in `app/src/format.ts` for hours and minutes. Reorder the chronological cells in `app/src/components/EntryList.tsx`, display a missing day-start duration as zero minutes and join the start and end times with an en dash. In `app/src/styles.css`, color the duration and time range in work rows. Let all three cells of a break row inherit its gray text color. Preserve the existing styling for ignored entries.
- [x] Rerun both test commands. In light and dark themes, check all three periods, a filtered result and a full break row using synthetic entries. Commit as `feat: show activity intervals in chronological views`.

## Task 2: Show the selected weekday and ISO week between the navigation arrows

- [x] In `app/src-tauri/src/view.rs`, assert the German heading `Mittwoch, 3. Juni 2026 · KW 23`. With January 1, 2021 selected and a different date supplied as today, assert the English heading `Friday, January 1, 2021 · Week 53`. Run `mise exec -- cargo test -p rs-timelog view::tests` and confirm that the current date-only heading fails these assertions.
- [x] In the `Period::Day` branch of `build_log_view`, build the localized heading from `anchor` and `anchor.iso_week().week()`. Reuse the German weekday and month names. React continues to display `periodLabel` between the arrows. Cover the change of year, language switching and date navigation in the Rust and component tests.
- [x] Rerun the Rust view tests and `mise -C app exec -- npm test -- src/components/MainWindow.test.tsx`. Commit as `feat: show weekday and ISO week in the day heading`.

## Task 3: Place daily totals above the entry row

- [x] In `app/src/components/Footer.test.tsx`, expect daily totals, weekly figures in the day footer, time left and time at the office to use the new duration format. Expect projected clock times in `HH:MM`. In `app/src/components/MainWindow.test.tsx`, assert document order from totals to timer, entry field and button. With no entry today, verify that the field and button work while the timer is absent. Run `mise -C app exec -- npm test -- src/components/Footer.test.tsx src/components/MainWindow.test.tsx` to confirm that the new format and ordering assertions fail.
- [x] In `app/src/components/Footer.tsx`, use `formatDuration` for durations in the day footer, including search totals. Keep the existing formatter for week and month summaries and grouped rows. In `app/src/components/MainWindow.tsx`, place totals above the entry row and the existing timer before the form. Align the timer with the field in `app/src/styles.css`. Use the existing localized submit button and keep the suggestions menu above the field.
- [x] Update “Reviewing entries” and the field position described under “Footer” in `README.md`. Rerun both component test files, then `mise run check`. With a temporary profile and a narrow window, check submission by Enter and by button, the suggestions menu and the timer. Commit as `feat: place elapsed time beside the entry field below daily totals`.
