# Header Bar, Menu Button and About Dialog Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the wrapping row of text buttons with a gtimelog-style header bar (‹ ⌂ › group, heading, ☰ menu), stop forward navigation at today, drop the native menu bar on Linux/Windows and extend the About dialog.

**Architecture:** Rust decides the next date (`timelog-core` `Period::next_until`, used by `view.rs`). The interface gets an `AppMenu` component (HTML menu button), self-drawn SVG icons and an `AboutDialog`; `MainWindow` routes HTML menu choices, macOS native menu actions and Ctrl+Q through one action map. Links in the About dialog open through a new Rust command restricted to two fixed URLs.

**Tech Stack:** Rust (chrono, Tauri 2.13, ts-rs, tauri-plugin-opener), React 19 + TypeScript, Vitest + Testing Library, WebdriverIO E2E.

**Spec:** [docs/superpowers/specs/2026-12-08-header-bar-design.md](../specs/2026-12-08-header-bar-design.md). Read it and [CONTRIBUTING.md](../../../CONTRIBUTING.md) before starting.

## Global Constraints

- Menu entries, in order, with a separator before “About” and before “Quit”:
  en `Reload log`, `Open in editor`, `Reports…`, `Settings…`, `About rs-timelog`, `Quit rs-timelog` (shortcut text `Ctrl+Q`);
  de `Log neu einlesen`, `Datei im Editor öffnen`, `Berichte…`, `Einstellungen…`, `Über rs-timelog`, `rs-timelog beenden` (shortcut text `Strg+Q`).
- Menu button accessible name: en `Menu`, de `Menü`.
- URLs: project `https://github.com/sercxanto/rs-timelog`, gtimelog `https://github.com/gtimelog/gtimelog`. License text: en `License: Apache-2.0`, de `Lizenz: Apache-2.0`.
- No new npm or Cargo dependency. Icons are self-drawn inline SVG (clean room: nothing copied from gtimelog or icon sets).
- The interface does no date arithmetic; it only reads `nextDate`/`previousDate`.
- Keyboard shortcuts stay: Alt+←, Alt+Home, Alt+→; Ctrl+Q quits on Linux and Windows; macOS keeps its native menu bar (Cmd+Q).
- Code, comments, docs and commit messages in English, Conventional Commits, with the session’s attribution trailer.
- Checks: `mise run check` must pass without warnings. Regenerate TypeScript bindings after DTO changes ([docs/development.md#typescript-bindings](../../development.md#typescript-bindings)) and commit them.

## Review Focus

1. **Virtual midnight:** at 01:00 with the default virtual midnight 02:00, “today” is still the previous calendar day, so the forward button must already be disabled on that day and enabled on the day before it. Test in Task 1 (`next_date_follows_the_virtual_day`).
2. **Keyboard-only use:** opening the menu with Enter/Space/↓, moving with arrows, leaving with Esc or Tab, and focus returning to the menu button after Settings, Reports and About close. Tests in Task 2 and Task 3.
3. **macOS native menu actions** still open Reports/Settings/About and reload when the HTML menu is closed, and are ignored while a dialog is open. Test in Task 3 (`native_menu_actions_use_the_same_handlers`).
4. **Ctrl+Q while typing** in the entry field quits on Linux/Windows (the old native accelerator did) and does nothing in the interface on macOS. Test in Task 3 (`quits_with_ctrl_q_except_on_macos`).
5. **Narrow window:** at about 420 px the header stays one row; only the heading wraps. E2E check in Task 6.

---

### Task 1: Forward navigation stops at today

**Files:**

- Modify: `crates/timelog-core/src/time.rs` (add method next to `Period::adjacent`, tests in `mod tests`)
- Modify: `app/src-tauri/src/view.rs:127-132` and its tests
- Test: `app/src-tauri/src/commands.rs` (`mod tests`)

**Interfaces:**

- Produces: `impl Period { pub fn next_until(self, anchor: NaiveDate, today: NaiveDate) -> Option<NaiveDate> }` — the anchor one period ahead; `None` if that period starts after `today` or the step leaves the supported years; otherwise never later than `today`.
- `LogView.next_date` keeps its type `Option<String>`; no binding change.

- [ ] **Step 1: Write failing core tests** in `time.rs` (2026-12-07 is a Monday):

```rust
#[test]
fn next_until_stops_at_today() {
    let today = d(2026, 12, 9); // Wednesday
    assert_eq!(Period::Day.next_until(d(2026, 12, 8), today), Some(today));
    assert_eq!(Period::Day.next_until(today, today), None);
    assert_eq!(Period::Day.next_until(d(2026, 12, 10), today), None);
    // The next week has begun, but a week ahead lies in the future.
    assert_eq!(Period::Week.next_until(d(2026, 12, 4), today), Some(today));
    assert_eq!(Period::Week.next_until(d(2026, 11, 30), today), Some(d(2026, 12, 7)));
    assert_eq!(Period::Week.next_until(today, today), None);
    assert_eq!(Period::Month.next_until(d(2026, 11, 20), today), Some(d(2026, 12, 1)));
    assert_eq!(Period::Month.next_until(d(2026, 12, 1), today), None);
    assert_eq!(Period::Day.next_until(d(9999, 12, 31), d(9999, 12, 31)), None);
}
```

- [ ] **Step 2:** `cargo test -p timelog-core next_until` → FAIL (no method).
- [ ] **Step 3: Implement** `next_until`: take `self.adjacent(anchor, Direction::Next)?`; return `None` if `self.bounds(next).first > today`, else `Some(next.min(today))`.
- [ ] **Step 4:** `cargo test -p timelog-core` → PASS.
- [ ] **Step 5: Use it in `build_log_view`:** `next_date: period.next_until(anchor, today).map(|date| date.to_string())`. Add test `offers_no_next_date_beyond_today` in `view.rs`: for Day, Week and Month with `anchor == today == d(2026, 12, 9)`, `view.next_date == None`, `view.previous_date.is_some()` and `view.follows_today`. Existing tests (today `2026-12-05`, anchors in 2021) must still pass unchanged.
- [ ] **Step 6: Add `next_date_follows_the_virtual_day`** in `commands.rs` tests, using `config`, `LOG` and `at`: with `now = at(26, 1, 0)` (before the default virtual midnight 02:00, so today is 2026-11-25), date `"2026-11-25"` gives `next_date == None` and date `"2026-11-24"` gives `next_date == Some("2026-11-25")`.
- [ ] **Step 7:** `cargo test --locked --workspace` → PASS. Run the [compatibility test](../../testing.md#compatibility-test) only if it touches navigation (it does not today; note this in the commit body).
- [ ] **Step 8: Commit** `fix: stop forward navigation at the current virtual day`.

### Task 2: `AppMenu` component and icons

**Files:**

- Create: `app/src/components/icons.tsx`
- Create: `app/src/components/AppMenu.tsx`
- Test: `app/src/components/AppMenu.test.tsx`
- Modify: `app/src/styles.css` (menu and icon-button styles)

**Interfaces:**

- Produces (`icons.tsx`): `export function Icon({ name }: { name: 'previous' | 'next' | 'today' | 'menu' }): JSX.Element` — an inline `<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">` using `stroke="currentColor"`, no fill; shapes: chevron left, chevron right, house, three horizontal lines.
- Produces (`AppMenu.tsx`):

```ts
export type AppMenuAction =
  | "reload"
  | "editor"
  | "reports"
  | "settings"
  | "about"
  | "quit";
export type AppMenuItem = {
  action: AppMenuAction;
  label: string;
  disabled?: boolean;
  shortcut?: string;
  separatorBefore?: boolean;
};
export function AppMenu(props: {
  label: string;
  items: AppMenuItem[];
  onChoose: (action: AppMenuAction) => void;
  buttonRef: RefObject<HTMLButtonElement | null>;
}): JSX.Element;
```

The button: `type="button"`, `className="icon-button"`, `aria-label={label}`, `title={label}`, `aria-haspopup="menu"`, `aria-expanded`, `aria-controls` (via `useId`), content `<Icon name="menu" />`. When open, a `role="menu"` element labelled by `label` holds one `<button role="menuitem" data-menu-action={action}>` per item (label, and the shortcut in a `<kbd>`), with a `role="separator"` element before items marked `separatorBefore`. Disabled items carry `aria-disabled="true"` and are skipped by arrow keys.

Behaviour: Enter, Space or ↓ on the button and a click open the menu and focus the first enabled item; ↑/↓ move with wrap-around, Home/End go to the first/last enabled item; Enter or click on an item closes the menu, focuses the button, then calls `onChoose(action)`; Esc closes and focuses the button; Tab closes without preventing the default; a `pointerdown` outside the menu and button closes it without moving focus.

- [ ] **Step 1: Write failing tests** in `AppMenu.test.tsx` rendering `AppMenu` with items `Reload log`, `Reports…` (disabled), `About rs-timelog` (`separatorBefore`) and `Quit rs-timelog` (`shortcut: 'Ctrl+Q'`, `separatorBefore`):
  - `it.each(['{Enter}', ' ', '{ArrowDown}'])('opens with %s and focuses the first item')` → `screen.getByRole('menu', { name: 'Menu' })` exists, `document.activeElement` is menuitem `Reload log`, button has `aria-expanded="true"`.
  - `moves_with_arrows_skipping_disabled_items`: ↓ from `Reload log` → `About rs-timelog`; ↑ from `Reload log` wraps to `Quit rs-timelog`; End → `Quit rs-timelog`; Home → `Reload log`.
  - `escape_closes_and_returns_focus` → no `menu` role, focus on the button.
  - `click_outside_closes`.
  - `choosing_closes_focuses_the_button_and_reports_the_action`: clicking `Quit rs-timelog` → `onChoose` called once with `'quit'`, menu gone, focus on the button; clicking the disabled `Reports…` does not call `onChoose`.
  - `shows_separators_and_shortcuts`: two `separator` roles; text `Ctrl+Q` inside the quit item.
- [ ] **Step 2:** `npm --prefix app test -- AppMenu` → FAIL.
- [ ] **Step 3: Implement** `icons.tsx`, `AppMenu.tsx` and the styles: `.icon-button` 32 × 32 px with 18 px icons and `title` tooltips; `.nav-group` joins its buttons (shared borders, outer corners rounded); `.app-menu` positioned under the button, right-aligned, using `--background`, `--line`, `--text` so light and dark themes both work; hovered and focused items use `--highlight`; disabled buttons visibly greyed.
- [ ] **Step 4:** `npm --prefix app test -- AppMenu` → PASS; `npm --prefix app run lint` clean.
- [ ] **Step 5: Commit** `feat: add a menu button component and header icons`.

### Task 3: New header bar in the main window

**Files:**

- Modify: `app/src/components/MainWindow.tsx` (header, menu wiring, keyboard handler, remove inline About modal)
- Modify: `app/src/locales/en.ts`, `app/src/locales/de.ts`
- Modify: `app/src/api.ts` (`MenuAction` type comment only if needed)
- Modify: `app/src/styles.css` (`.log-navigation`)
- Test: `app/src/components/MainWindow.test.tsx`

**Interfaces:**

- Consumes: `AppMenu`, `AppMenuAction`, `AppMenuItem`, `Icon` (Task 2); `AboutDialog` arrives in Task 4: in this task keep the existing About modal content, moved unchanged behind the new menu.
- Locale keys: `menu` becomes `'Menu'` / `'Menü'`; `quit` becomes `'Quit rs-timelog'` / `'rs-timelog beenden'`; new `openSettings: 'Settings…'` / `'Einstellungen…'` and `quitShortcut: 'Ctrl+Q'` / `'Strg+Q'`; menu items use `reloadLog`, `openEditor`, `openReports`, `openSettings`, `about`, `quit`. en `watchFailed` ends with `Use “Reload log” in the menu.` instead of `Use Reload.` Remove keys left unused (`reload` if nothing else uses it).

- [ ] **Step 1: Adapt and add tests** in `MainWindow.test.tsx`. Add a helper `async function chooseMenu(user: UserEvent, name: string)` that clicks the `Menu` button and then the `menuitem` named `name`. Update every test that clicks or focuses `Reload`, `Open in editor`, `Settings` or `About rs-timelog` to use `chooseMenu` (for “Reload” focus targets in the Alt-key and window-focus tests, focus the `Menu` button instead). Replace `header_buttons_leave_the_focus_in_the_entry_field` so it covers `Previous day`, `Today` and the menu items `Reload log` and `Open in editor`. New tests:
  - `renders_the_header_as_navigation_group_heading_and_menu`: in document order `Previous day`, `Today`, `Next day`, heading, `Menu`; no button named `Quit` or `About rs-timelog` outside the menu; `Today` has no visible text but `title="Today"`.
  - `disables_next_without_a_next_date`: `logView({ nextDate: null })` → `Next day` disabled; Alt+→ from the `Menu` button causes no new `getLogView` call.
  - `returns_focus_to_the_menu_button_after_dialogs`: for `Settings…`, `Reports…`, `About rs-timelog`, open via `chooseMenu`, close with Esc/Close, `document.activeElement` is the `Menu` button.
  - `native_menu_actions_use_the_same_handlers`: with the HTML menu closed, `choose('reports')` from the mocked `onMenuAction` opens the report dialog, `choose('about')` opens About, `choose('reload')` calls `getLogView` with `refresh: true`; while About is open `choose('editor')` does not call `openInEditor` (existing test, adapted).
  - `quits_with_ctrl_q_except_on_macos`: with `getDesktopPlatform` resolving `'linux'`, Ctrl+Q typed in the entry field calls `quitApp` once; with `'macos'` it does not.
  - German: menu named `Menü` lists `Log neu einlesen`, `Datei im Editor öffnen`, `Berichte…`, `Einstellungen…`, `Über rs-timelog`, `rs-timelog beenden`, `Strg+Q`.
- [ ] **Step 2:** `npm --prefix app test -- MainWindow` → FAIL.
- [ ] **Step 3: Implement.** Header markup: `<header className="log-navigation">` containing `<div className="nav-group">` with the three `icon-button`s (each with `aria-label`, `title`, existing `aria-keyshortcuts` and `onMouseDown={keepFocus}`), the `<h1>`, and `<AppMenu>`. One function `chooseAction(action: AppMenuAction)` in `LogWindow` replaces the `data-menu-action` click lookup: `reload` → `reloadAfresh()` then focus the entry field; `editor` → `runMenuAction(openInEditor)` then focus the entry field; `reports`, `settings`, `about` open their dialogs as today; `quit` → `runMenuAction(quitApp)`. `onMenuAction` keeps handling `show` and `tray-editor` as today and passes the other actions to `chooseAction` unless a dialog is open. The `settingsButton` ref becomes the menu button ref passed to `AppMenu` (Settings returns focus there). Ctrl+Q: a `keydown` listener on `window` that, when `ctrlKey` without Alt/Meta/Shift and `key.toLowerCase() === 'q'` and the platform from `getDesktopPlatform()` (requested once on mount) is not `'macos'`, prevents the default and runs `quit`. CSS: `.log-navigation` becomes `flex-wrap: nowrap`; the heading takes the free space (`flex: 1; min-width: 0`) and may wrap; drop the old `.app-menu` row rules.
- [ ] **Step 4:** `npm --prefix app test` → PASS (all suites, including `App.test.tsx`); `npm --prefix app run lint && npm --prefix app run typecheck && npm --prefix app run format:check` clean.
- [ ] **Step 5: Commit** `feat: gtimelog-style header bar with a menu button`.

### Task 4: About dialog with version, gtimelog, project link and licence

**Files:**

- Create: `app/src/components/AboutDialog.tsx`
- Test: `app/src/components/AboutDialog.test.tsx`
- Modify: `app/src/components/MainWindow.tsx` (render `AboutDialog`)
- Modify: `app/src/api.ts`, locales
- Modify: `app/src-tauri/src/dto.rs`, `app/src-tauri/src/commands.rs`, `app/src-tauri/src/lib.rs` (register command)
- Generated: `app/src/bindings/AboutLinkView.ts`, `app/src/bindings/MessageCode.ts`

**Interfaces:**

- Produces (Rust): `pub enum AboutLinkView { Project, Gtimelog }` (ts-exported, `rename_all = "camelCase"`); `pub(crate) fn about_url(link: AboutLinkView) -> &'static str`; `#[tauri::command] pub fn open_about_link(app: AppHandle, link: AboutLinkView) -> Result<(), CommandError>` that calls `app.opener().open_url(about_url(link), None::<&str>)` and maps failure to `CommandError::io` with new `MessageCode::OpenLink` carrying the URL as `path` and the reason as `detail`.
- Produces (Rust): `#[tauri::command] pub fn app_version() -> &'static str` returning `env!("CARGO_PKG_VERSION")` (no extra capability needed).
- Produces (TS): `getAppVersion(): Promise<string>` (invokes `app_version`); `openAboutLink(link: AboutLinkView): Promise<void>`; `export function AboutDialog({ onClose }: { onClose: () => void })`.
- Locale keys: `` aboutVersion: (v) => `Version ${v}` `` / same in de; `aboutInspired: 'Inspired by and compatible with'` / `'Inspiriert von und kompatibel mit'` followed by the link text `gtimelog`; `aboutWebsite: 'Website'` / `'Website'`; `aboutLicense: 'License: Apache-2.0'` / `'Lizenz: Apache-2.0'`; message `` openLink: ({ path }) => `Could not open ${path}.` `` / `` `${path} konnte nicht geöffnet werden.` ``.

- [ ] **Step 1: Write failing Rust test** `about_urls_are_fixed` in `commands.rs`: `about_url(AboutLinkView::Project) == "https://github.com/sercxanto/rs-timelog"`, `about_url(AboutLinkView::Gtimelog) == "https://github.com/gtimelog/gtimelog"`. Run `cargo test -p rs-timelog about_urls` → FAIL.
- [ ] **Step 2: Implement** the enum, `about_url`, `open_about_link`, `app_version`, `MessageCode::OpenLink`, register both commands; regenerate and commit bindings per the development guide. `cargo test --locked --workspace` → PASS.
- [ ] **Step 3: Write failing UI tests** in `AboutDialog.test.tsx` (mock `getAppVersion` → `'0.1.0-rc.1'`, `openAboutLink` → resolved):
  - `shows_version_description_and_licence`: dialog named `About rs-timelog` contains `Version 0.1.0-rc.1`, `Record your working time in a plain-text log.`, `License: Apache-2.0`, a link named `gtimelog` with `href` `https://github.com/gtimelog/gtimelog`, a link with text and `href` `https://github.com/sercxanto/rs-timelog`.
  - `opens_links_through_the_app`: clicking `gtimelog` calls `openAboutLink('gtimelog')` and nothing navigates the webview (`preventDefault`); clicking the website link calls `openAboutLink('project')`.
  - `shows_a_failure_to_open_a_link`: rejected `openAboutLink` → the localized message appears as `role="alert"` inside the dialog.
  - `is_german_in_german`: `Lizenz: Apache-2.0`, `Inspiriert von und kompatibel mit`.
  - Close button and Esc call `onClose`.
- [ ] **Step 4:** `npm --prefix app test -- AboutDialog` → FAIL; implement `AboutDialog` using the existing `Modal` (class `report-dialog`, initial focus on Close); version shown once resolved. Replace the inline About modal in `MainWindow`. Tests → PASS; full `npm --prefix app test`, lint, typecheck, format → clean.
- [ ] **Step 5: Commit** `feat: show version, gtimelog, website and licence in About`.

### Task 5: No native menu bar on Linux and Windows

**Files:**

- Modify: `app/src-tauri/src/app_menu.rs`

**Interfaces:**

- `app_menu::update(app, language, ready)` keeps its signature; on Linux and Windows it does nothing, on macOS it installs the menu as today. `handle_event` and `emit_action` stay (the tray and macOS use them).

- [ ] **Step 1: Implement** by gating the menu construction (and constants only it uses) behind `#[cfg(target_os = "macos")]`, without `allow(dead_code)`.
- [ ] **Step 2: Verify:** `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo test --locked --workspace` on Linux → clean. macOS is verified in CI (`check` matrix); note in the commit body that the macOS path is unchanged.
- [ ] **Step 3: Commit** `feat: drop the native menu bar on Linux and Windows`.

### Task 6: End-to-end test, screenshots and documentation

**Files:**

- Modify: `app/e2e/specs/main.e2e.ts`
- Modify: `docs/examples/capture-screenshots.py:139`
- Modify: `docs/usage.md` (“Reviewing entries”, mentions of **Reload**, **Open in editor**, **Settings**, **Reports…**), `README.md:69` if wording needs “menu”
- Modify: `docs/images/main-window.png`, `docs/images/report.png`, `docs/development.md` (capture commit/date)
- Modify: `docs/open-points.md`, `docs/history/acceptance.md` only with evidence

- [ ] **Step 1: Update E2E selectors:** `button=Today` → `button[aria-label="Today"]`; `button=Settings` / `button=Reports…` / `button=Berichte…` → click `button[aria-label="Menu"]` (de `Menü`) then `[role="menuitem"]=Settings…` / `Reports…` / `Berichte…`. Add check `keeps_the_header_on_one_row_in_a_narrow_window`: set the window rect to width 420, then the `Previous day`, `Today`, `Next day` and `Menu` buttons report the same `y` from `getLocation()`; also `Next day` is disabled on today.
- [ ] **Step 2: Run E2E** per [docs/testing.md#end-to-end-tests](../../testing.md#end-to-end-tests) (`mise -C app -E e2e ...`). If the tools cannot run in this environment, say so in the handoff and rely on CI.
- [ ] **Step 3: Screenshot helper:** before clicking `[data-menu-action=reports]`, click `button[aria-label="Menu"]`. Refresh both images with the recipe in [docs/development.md#refreshing-screenshots](../../development.md#refreshing-screenshots) and update the recorded commit and date there. If the recipe cannot run here, leave the images and say so in the handoff.
- [ ] **Step 4: Docs:** in `usage.md` describe the header (arrow buttons, home button for today, disabled forward button on the current period, menu button with its entries, Ctrl+Q). Replace “**Reload**” with “**Reload log** in the menu”. Check links and run `npx --prefix app prettier --check` on changed Markdown.
- [ ] **Step 5: Final checks:** `mise run check` → all pass, no warnings. Then [build-cache cleanup](../../development.md#build-cache-cleanup) and report its result.
- [ ] **Step 6: Commit** `docs: describe the header bar and refresh screenshots` (screenshots in the same commit when refreshed).
