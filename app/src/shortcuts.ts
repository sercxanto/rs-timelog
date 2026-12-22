/**
 * The keyboard shortcuts of the main window that gtimelog has too. Off macOS they
 * are gtimelog's own; on macOS, Command takes the place of Alt and Ctrl, as Option
 * with a digit types a character there.
 */

export type Navigation = 'previous' | 'next' | 'today'

export type ShortcutAction =
  | Navigation
  | 'quit'
  | 'chronological'
  | 'grouped'
  | 'summary'
  | 'day'
  | 'week'
  | 'month'
  | 'search'
  | 'entry'
  | 'editor'
  | 'reports'
  | 'settings'
  | 'menu'
  | 'shortcuts'

type Shortcut = {
  action: ShortcutAction
  /** Off macOS: the modifier held with the key, if any. */
  modifier: 'alt' | 'ctrl' | null
  /** The key, as written in the label: a digit, a capital letter, `?` or `F10`. */
  key: string
  /** On macOS, with Command: the key, or `null` if there is no shortcut. */
  macKey: string | null
  /** On macOS the native menu bar has the shortcut, so the window leaves it alone. */
  macMenuBar?: boolean
}

export const SHORTCUTS: readonly Shortcut[] = [
  { action: 'chronological', modifier: 'alt', key: '1', macKey: '1' },
  { action: 'grouped', modifier: 'alt', key: '2', macKey: '2' },
  { action: 'summary', modifier: 'alt', key: '3', macKey: '3' },
  { action: 'day', modifier: 'alt', key: '4', macKey: '4' },
  { action: 'week', modifier: 'alt', key: '5', macKey: '5' },
  { action: 'month', modifier: 'alt', key: '6', macKey: '6' },
  { action: 'search', modifier: 'ctrl', key: 'F', macKey: 'F' },
  { action: 'entry', modifier: 'ctrl', key: 'L', macKey: 'L' },
  { action: 'editor', modifier: 'ctrl', key: 'E', macKey: 'E' },
  { action: 'reports', modifier: 'ctrl', key: 'D', macKey: 'D' },
  { action: 'settings', modifier: 'ctrl', key: 'P', macKey: ',', macMenuBar: true },
  { action: 'quit', modifier: 'ctrl', key: 'Q', macKey: 'Q', macMenuBar: true },
  { action: 'menu', modifier: null, key: 'F10', macKey: null },
  { action: 'shortcuts', modifier: 'ctrl', key: '?', macKey: '?' },
]

/** What of a key press decides the shortcut. */
export type KeyPress = Pick<
  KeyboardEvent,
  'key' | 'code' | 'altKey' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'isComposing'
>

/** The shortcut that `event` stands for, if any. `mac` says whether this is macOS. */
export function shortcutFor(
  event: KeyPress,
  mac: boolean,
  editable = false,
): ShortcutAction | null {
  if (event.isComposing) return null
  if (event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && !(mac && editable)) {
    if (event.key === 'ArrowLeft') return 'previous'
    if (event.key === 'ArrowRight') return 'next'
    if (event.key === 'Home') return 'today'
  }
  const found = SHORTCUTS.find((shortcut) => {
    if (mac && shortcut.macMenuBar) return false
    const key = mac ? shortcut.macKey : shortcut.key
    if (key === null || !isKey(event, key)) return false
    // The question mark needs Shift on most layouts.
    if (event.shiftKey && key !== '?') return false
    const modifier = mac ? 'meta' : shortcut.modifier
    return (
      event.altKey === (modifier === 'alt') &&
      event.ctrlKey === (modifier === 'ctrl') &&
      event.metaKey === (modifier === 'meta')
    )
  })
  return found?.action ?? null
}

function isKey(event: KeyPress, key: string): boolean {
  // A digit by its place on the keyboard: some layouts print other characters
  // there, or need Shift for the digits.
  if (/^\d$/.test(key)) return event.code === `Digit${key}`
  if (/^[A-Z]$/.test(key)) return event.key.toUpperCase() === key
  return event.key === key
}

/**
 * How the shortcut of `action` is written, or `null` if there is none on this
 * platform. `ctrl` is the name of the Ctrl key in the language of the interface.
 */
export function shortcutLabel(action: ShortcutAction, mac: boolean, ctrl: string): string | null {
  const shortcut = SHORTCUTS.find((candidate) => candidate.action === action)
  if (!shortcut) return null
  if (mac) return shortcut.macKey === null ? null : `⌘${shortcut.macKey}`
  if (shortcut.modifier === null) return shortcut.key
  return `${shortcut.modifier === 'alt' ? 'Alt' : ctrl}+${shortcut.key}`
}
