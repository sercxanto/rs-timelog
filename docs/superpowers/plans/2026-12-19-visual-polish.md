# Visual Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The interface looks like a tidy GNOME application on every platform: styled controls, an accent colour, dialogs with a header row and ✕ (OP-029).

**Architecture:** `Modal` renders a dialog header (title + ✕) itself, so every dialog gets it from one place. All look changes live in `styles.css`, driven by a small set of custom properties for light and dark. The Linux capture helper gains a review mode that photographs every dialog in light and dark, which is the only visual check.

**Tech Stack:** React 19 + TypeScript, plain CSS, Vitest + Testing Library, WebdriverIO, Python 3 capture helper (WebKitGTK under Xvfb).

**Spec:** [docs/superpowers/specs/2026-12-19-visual-polish-design.md](../specs/2026-12-19-visual-polish-design.md)

## Global Constraints

- No new dependency; no change to window decorations, Tauri config or Rust code.
- No change of behaviour, texts, keyboard handling or accessibility semantics, apart from the ✕ button.
- The ✕ has the accessible name “Close dialog” (en) / “Dialog schließen” (de) and calls the dialog's existing `onDismiss`, exactly like Esc.
- Accent: GNOME blue `#3584e4` (light) / `#78aeed` (dark) for focus rings and accents; the suggested-action button uses `#3584e4` with white text in both themes. Text on every background meets WCAG AA (4.5:1; 3:1 for focus rings and control borders against their background).
- Same look on Linux and Windows: every `button`, `input` (text, search, number, time, date), `select` and `textarea` is fully styled by the app (`appearance: none` for `select` with an own arrow); checkboxes and radio buttons use `accent-color`.
- Commit messages in English, Conventional Commits, ending with the Co-Authored-By line the session's system prompt gives for commits.
- Work on a branch, never on `main`. Do not stage the unrelated change to `.devcontainer/devcontainer-lock.json`; stage by path.
- Before handoff: `mise run check` passes without warnings, the Linux e2e run passes, then [build cache cleanup](../../development.md#build-cache-cleanup).

## Review Focus

- **Disabled controls** (Settings while saving, Archive while running, “Clear search” with an empty query) must still look disabled after the restyle; Task 2's review captures include a disabled button and the capture check in Task 3 asserts one exists.
- **Esc and ✕ while the archive runs:** `ArchiveDialog.cancel` ignores dismissal while busy; the ✕ must do the same, because it calls `onDismiss`. Task 1 pins this.
- **Modal alert banner** (`.modal-alert`, sticky) must stay below the new header and readable; Task 1 pins the DOM order.
- **Focus visibility in dark mode:** the accent ring must be visible on the dark background and on the accented button; Task 3's review captures show a focused control in both themes.
- **Long titles in a narrow window** (German “Tastenkombinationen”, 400 px window) must wrap in the header and keep the ✕ visible; Task 3 captures one dialog at 400 px width.

---

### Task 1: Dialog header with title and ✕ in `Modal`

**Files:**
- Modify: `app/src/components/Modal.tsx`
- Modify: `app/src/components/AboutDialog.tsx`, `ArchiveDialog.tsx`, `ReportDialog.tsx`, `SettingsDialog.tsx`, `ShortcutsDialog.tsx`
- Modify: `app/src/locales/en.ts`, `app/src/locales/de.ts`
- Create: `app/src/components/Modal.test.tsx`
- Modify (only if a query breaks): `app/src/components/*Dialog.test.tsx`, `MainWindow.test.tsx`

**Interfaces:**
- Produces: `Modal({ className: string, title: ReactNode, onDismiss: () => void, children: ReactNode })`. `labelledBy` is removed; `Modal` creates the heading id with `useId()` and sets `aria-labelledby` itself. Rendered order inside `<dialog>`: `<header className="dialog-header"><h2 id=…>{title}</h2><button type="button" className="dialog-close" aria-label={text.closeDialog} onClick={onDismiss}>{svg ✕, aria-hidden}</button></header>`, then the alert banner if any, then `children`.
- Produces: locale key `closeDialog: string` (en `'Close dialog'`, de `'Dialog schließen'`).
- Produces (for Task 2): CSS hooks `.dialog-header`, `.dialog-close`.

- [ ] **Step 1: Write the failing tests** in `Modal.test.tsx` (render `Modal` inside the providers the dialog tests use):
  - `labels_the_dialog_with_its_title`: `screen.getByRole('dialog', { name: 'Report' })` exists for `title="Report"`, and the heading is an `h2` inside `header.dialog-header`.
  - `close_button_dismisses_like_escape`: clicking `getByRole('button', { name: 'Close dialog' })` calls `onDismiss` once.
  - `close_button_is_german`: with language `de`, a button named `Dialog schließen` exists.
  - `alert_follows_the_header`: with a `ModalAlertContext` value, the `role=alert` element comes after `header.dialog-header` in document order (`compareDocumentPosition`).
  - `initial_focus_is_unchanged`: a child with `data-initial-focus` has focus after render, not the ✕.
  - In `ArchiveDialog.test.tsx`, `close_button_is_ignored_while_archiving`: while the archive call is pending, clicking “Close dialog” does not call `onClose` (mirror the existing Esc-while-running test).

- [ ] **Step 2: Run them and confirm they fail**

  Run: `cd app && npx vitest run src/components/Modal.test.tsx src/components/ArchiveDialog.test.tsx`
  Expected: FAIL (`title` prop unknown / no button “Close dialog”).

- [ ] **Step 3: Implement** the `Modal` change and the locale key, then move each dialog's `<h2>` text into `title=` and drop its `useId` heading where it becomes unused. The ✕ icon is an inline 16 px SVG cross in `currentColor`, like the header icons in `MainWindow`.

- [ ] **Step 4: Run all frontend checks**

  Run: `mise run check:frontend`
  Expected: PASS. Fix existing tests only where a query became ambiguous; do not weaken assertions.

- [ ] **Step 5: Run the Linux e2e suite** (it clicks `button=Close` by text, which the ✕ must not match)

  Run: as in [End-to-end tests](../../testing.md#end-to-end-tests), on Linux.
  Expected: PASS.

- [ ] **Step 6: Commit**

  ```bash
  git add -- app/src/components app/src/locales
  git commit -m "feat(ui): give every dialog a header with title and close button" -m "<Co-Authored-By line>"
  ```

### Task 2: Review captures for every dialog, light and dark

Done before the restyle so that Task 3 has “before” images to compare with.

**Files:**
- Modify: `docs/examples/capture-screenshots.py`
- Modify: `docs/development.md` (section “Refreshing screenshots”)

**Interfaces:**
- Produces: `capture-screenshots.py <app> --review <absolute output dir>`. Without `--review` the behaviour is unchanged (publishes `main-window.png` and `report.png` into `docs/images`). With it, nothing in `docs/images` changes and these files are written to the output dir, for `light` and `dark`: `<theme>-main.png`, `<theme>-menu.png`, `<theme>-reports.png`, `<theme>-settings.png`, `<theme>-shortcuts.png`, `<theme>-about.png`, `<theme>-archive.png`, `<theme>-settings-narrow.png` (window 400 × 700).

- [ ] **Step 1: Implement the review mode.** Open each dialog through the header menu (`[data-menu-action=…]` for `reports`, `settings`, `shortcuts`, `about`, `archive`), capture, close it with Esc (WebDriver `actions` key ``) and wait until `dialog[open]` is gone. In `<theme>-main.png` the search field is empty, so the disabled “Clear search” button is visible; assert `document.querySelector('button:disabled')` is not null. Dark mode: run a second app session with `GTK_THEME=Adwaita:dark` in the driver environment and assert `matchMedia('(prefers-color-scheme: dark)').matches` is `true` (and `false` for light); if WebKitGTK does not follow it, try `GTK_THEME=Adwaita-dark` and stop with a clear error if neither works. Keep the existing sample-log hash check: the archive dialog must never be confirmed.

- [ ] **Step 2: Run it and look at every image**

  Run (repository root, after the debug e2e build from development.md):
  `mise -E e2e exec -- python3 docs/examples/capture-screenshots.py "${CARGO_TARGET_DIR:-target}/debug/rs-timelog" --review <scratchpad>/before`
  Expected: 16 PNGs; dark ones have a dark background; `git status docs/images` shows no change.

- [ ] **Step 3: Document `--review`** in development.md in one short paragraph (what it writes, that it leaves `docs/images` alone).

- [ ] **Step 4: Commit**

  ```bash
  git add -- docs/examples/capture-screenshots.py docs/development.md
  git commit -m "docs: capture every dialog in light and dark for visual review" -m "<Co-Authored-By line>"
  ```

### Task 3: GNOME-like styling

**Files:**
- Modify: `app/src/styles.css`
- Modify: `app/src/components/AboutDialog.tsx` (class names only, for the centred layout)
- Modify: `app/src/components/ReportDialog.tsx`, `SettingsDialog.tsx`, `ArchiveDialog.tsx` (only `className="suggested-action"` on the main action)

**Interfaces:**
- Consumes: `.dialog-header`, `.dialog-close` from Task 1; `--review` from Task 2.
- Produces: custom properties in `:root` and the dark block: `--accent`, `--accent-text`, `--header`, `--control`, `--control-hover`, `--control-border`, `--radius` (6px), `--control-height` (32px, as the icon buttons), `--shadow`. Class `.suggested-action` for the main action: Reports “Copy”, Settings submit (“Save”), Archive confirm. About and Shortcuts have none.

- [ ] **Step 1: Tokens and controls.** Add the custom properties; style `button`, text-like `input`, `select` (own chevron via an inline SVG `background-image` in both themes), `textarea`, `fieldset`, plus `:hover`, `:active`, `:disabled` (opacity 0.5, no hover) and `accent-color: var(--accent)` for checkboxes/radios. Replace the global `:focus-visible` outline with `outline: 2px solid var(--accent); outline-offset: 1px`. `.icon-button` uses the same tokens, so header and dialog controls match.

- [ ] **Step 2: Window structure.** `.log-navigation` gets `background: var(--header)`; `.log-controls`, `.entry-input-row`, `.footer` use the same horizontal padding (0.75rem) and a consistent vertical rhythm.

- [ ] **Step 3: Dialogs.** One shared rule for `.report-dialog, .archive-dialog, .settings-dialog` (radius, `--shadow`, no hard border in light mode, `padding: 0` with inner padding on header and body). `.dialog-header`: three-column grid, title centred in the middle column, ✕ as a flat round button on the right, `background: var(--header)`, bottom border, `position: sticky; top: 0` so it stays visible while the dialog scrolls; `.modal-alert` sits below it. Fix the report dialog's empty space (`align-content: start` on the open dialog grid, check whether the preview's `clamp()` height is the cause). About: icon-less centred column, name large, version muted, links on their own lines.

- [ ] **Step 4: Frontend checks**

  Run: `mise run check:frontend`
  Expected: PASS (Prettier formats CSS too).

- [ ] **Step 5: Review captures and compare**

  Rebuild the debug e2e app, then run the Task 2 command with output dir `<scratchpad>/after` (`<scratchpad>` = the session's scratchpad directory). Look at all 16 images next to `before`. Pass when: no default-looking control is left; the report dialog has no gap larger than the grid gap; the ✕ is visible in every dialog including the 400 px one; disabled buttons look disabled; focus is visible in both themes; dark mode has no light patches. Measure contrast of text/background pairs from the token values (a small script in the scratchpad is fine) and record the lowest ratio in the commit message body.

- [ ] **Step 6: Linux e2e** as in Task 1 Step 5. Expected: PASS.

- [ ] **Step 7: Commit**

  ```bash
  git add -- app/src/styles.css app/src/components
  git commit -m "feat(ui): style controls and dialogs after GNOME (OP-029)" -m "<lowest contrast ratio>" -m "<Co-Authored-By line>"
  ```

### Task 4: Documentation images and open points

**Files:**
- Modify: `docs/images/main-window.png`, `docs/images/report.png` (regenerated)
- Modify: `docs/development.md` (capture provenance: date 2026-12-19 and the source commit)
- Modify: `docs/open-points.md` (remove OP-029)
- Modify: `docs/history/acceptance.md` (one entry)
- Modify: `docs/superpowers/specs/2026-12-19-visual-polish-design.md` (status: implemented)

- [ ] **Step 1: Regenerate the documentation images** with the capture helper without `--review` (command in development.md). Expected: both PNGs change; the helper reports the sample log unchanged.

- [ ] **Step 2: Update provenance, open points and history.** The history entry says: restyled after GNOME on 2026-12-19; verified by unit tests, Linux e2e and Linux review captures in light and dark; Windows and macOS not checked visually by the owner's decision; lowest measured contrast ratio.

- [ ] **Step 3: Full check**

  Run: `mise run check`
  Expected: PASS without warnings. Then build-cache cleanup.

- [ ] **Step 4: Commit**

  ```bash
  git add -- docs/images docs/development.md docs/open-points.md docs/history/acceptance.md docs/superpowers
  git commit -m "docs: refresh screenshots and close OP-029" -m "<Co-Authored-By line>"
  ```
