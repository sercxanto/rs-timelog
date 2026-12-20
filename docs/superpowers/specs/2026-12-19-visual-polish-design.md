# Visual polish of the interface (OP-029)

Short design for a small change. Status: approved by the owner on 2026-12-19; implemented on 2026-12-19.

## Intent

The owner finds the interface plain, “like HTML pages from the nineties”. They noticed it first in
the dialogs on Windows, but it applies to the whole window. They want it to look more like a native
application while still following gtimelog (GNOME/GTK), with as little effort as possible and no
manual checks: the owner will not look at the result on Windows and trusts the automated review.

The main cause: [styles.css](../../../app/src/styles.css) styles layout and the header icon buttons,
but leaves buttons, inputs, selects, checkboxes and radio buttons to the webview. WebKitGTK on Linux
draws them roughly GTK-like; WebView2 on Windows draws bare Chromium controls. The app therefore
looks different per platform without a decision to that effect.

## Goals

- **Tokens:** an accent colour (GNOME blue), uniform corner radii, control height and spacing, a
  slightly tinted header bar; light and dark variants.
- **Controls styled by the app:** buttons, text fields, selects, textareas, checkboxes and radio
  buttons get their own appearance (`appearance: none` where needed, `accent-color` for
  checkboxes and radio buttons), so WebKitGTK and WebView2 render them nearly alike. The main action
  of a dialog is accented. Focus shows as a thin accent ring instead of the thick black outline;
  it stays clearly visible.
- **Dialogs:** a header row with the centred title and a close button (✕, accessible name “Close
  dialog”/“Dialog schließen”, distinct from the existing “Close” buttons), a shadow and rounded corners. The ✕ dismisses like Esc. The
  existing buttons stay. The About dialog is laid out centred, like GTK’s About dialog.
- **Layout fixes:** the empty space above and below the report preview goes away; spacing between
  rows is consistent.
- **Evidence:** the [capture helper](../../examples/capture-screenshots.py) also captures every
  dialog and dark mode, for review during the work. The documentation images are refreshed.
- **OP-029** is removed from the open points once the captures look right; the history records that
  Windows was not checked visually, by the owner’s decision.

## Non-goals and anti-goals

- No change to window decorations: the header bar is not merged into the title bar, because that
  would need native testing on every platform.
- No per-platform look (Fluent on Windows, Adwaita on Linux).
- No CSS framework or other new dependency.
- No change of behaviour, texts, keyboard handling or accessibility semantics, apart from the added
  ✕ button. Failure: anything that makes focus harder to see, lowers contrast below WCAG AA, or
  breaks an existing unit or end-to-end test.

## Approaches

- **A. Style the in-page interface after GNOME (chosen).** CSS plus a small change to
  [Modal.tsx](../../../app/src/components/Modal.tsx). Same look everywhere, testable in the Linux
  container, cheap.
- **B. Dialogs as separate native windows.** Real title bars, but the content still needs A’s
  styling, plus multi-window state, modality and new end-to-end tests. Rejected: much more effort
  and native testing.
- **C. A look per platform.** Most native on each system, but three looks to maintain and against
  the orientation on gtimelog. Rejected.

## Left to the builder

Exact colours and sizes, within the GNOME look and WCAG AA contrast in both themes; how the dialog
header is passed to `Modal` (prop or child); which captures are kept for the documentation.
