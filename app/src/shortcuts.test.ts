import { describe, expect, it } from 'vitest'
import { SHORTCUTS, type ShortcutAction, shortcutFor, shortcutLabel } from './shortcuts'

/** The parts of a key press that decide the shortcut. */
function press(
  key: string,
  modifiers: { alt?: boolean; ctrl?: boolean; meta?: boolean; shift?: boolean } = {},
  code = '',
) {
  return {
    key,
    code,
    altKey: modifiers.alt ?? false,
    ctrlKey: modifiers.ctrl ?? false,
    metaKey: modifiers.meta ?? false,
    shiftKey: modifiers.shift ?? false,
    isComposing: false,
  }
}

const digits: [string, ShortcutAction][] = [
  ['1', 'chronological'],
  ['2', 'grouped'],
  ['3', 'summary'],
  ['4', 'day'],
  ['5', 'week'],
  ['6', 'month'],
]

const letters: [string, ShortcutAction][] = [
  ['f', 'search'],
  ['l', 'entry'],
  ['e', 'editor'],
  ['d', 'reports'],
]

describe('shortcutFor on Linux and Windows', () => {
  it.each(digits)('takes_alt_%s_as_%s', (digit, action) => {
    expect(shortcutFor(press(digit, { alt: true }, `Digit${digit}`), false)).toBe(action)
  })

  it('takes_the_digit_row_whatever_the_layout_prints', () => {
    // On an AZERTY layout the key of 1 prints & without Shift.
    expect(shortcutFor(press('&', { alt: true }, 'Digit1'), false)).toBe('chronological')
  })

  it.each(letters)('takes_ctrl_%s_as_%s', (letter, action) => {
    expect(shortcutFor(press(letter, { ctrl: true }), false)).toBe(action)
    // With Caps Lock the key comes as a capital.
    expect(shortcutFor(press(letter.toUpperCase(), { ctrl: true }), false)).toBe(action)
  })

  it('takes_ctrl_p_as_settings_f10_as_menu_and_ctrl_question_mark_as_shortcuts', () => {
    expect(shortcutFor(press('p', { ctrl: true }), false)).toBe('settings')
    expect(shortcutFor(press('F10'), false)).toBe('menu')
    // The question mark needs Shift on most layouts.
    expect(shortcutFor(press('?', { ctrl: true, shift: true }), false)).toBe('shortcuts')
    expect(shortcutFor(press('?', { ctrl: true }), false)).toBe('shortcuts')
  })

  it('ignores_other_modifiers_and_keys', () => {
    expect(shortcutFor(press('1', {}, 'Digit1'), false)).toBeNull()
    expect(shortcutFor(press('1', { ctrl: true }, 'Digit1'), false)).toBeNull()
    expect(shortcutFor(press('!', { alt: true, shift: true }, 'Digit1'), false)).toBeNull()
    expect(shortcutFor(press('7', { alt: true }, 'Digit7'), false)).toBeNull()
    expect(shortcutFor(press('f', { alt: true }), false)).toBeNull()
    expect(shortcutFor(press('f', { ctrl: true, shift: true }), false)).toBeNull()
    expect(shortcutFor(press('f', { ctrl: true, alt: true }), false)).toBeNull()
    expect(shortcutFor(press('f', { meta: true }), false)).toBeNull()
    expect(shortcutFor(press('F10', { shift: true }), false)).toBeNull()
  })

  it('leaves_a_composition_alone', () => {
    expect(shortcutFor({ ...press('f', { ctrl: true }), isComposing: true }, false)).toBeNull()
  })
})

it('leaves quitting to the native menu only on macOS', () => {
  expect(shortcutFor(press('q', { ctrl: true }), false)).toBe('quit')
  expect(shortcutFor(press('q', { ctrl: true }), true)).toBeNull()
  expect(shortcutFor(press('q', { meta: true }), true)).toBeNull()
})

it.each([
  ['ArrowLeft', 'previous'],
  ['ArrowRight', 'next'],
  ['Home', 'today'],
])('matches only plain Alt+%s and respects macOS editing', (key, action) => {
  const alt = press(key, { alt: true })
  expect(shortcutFor(alt, true, true)).toBeNull()
  expect(shortcutFor(alt, true)).toBe(action)
  expect(shortcutFor(alt, false, true)).toBe(action)
  expect(shortcutFor({ ...alt, isComposing: true }, false)).toBeNull()
  expect(shortcutFor({ ...alt, shiftKey: true }, false)).toBeNull()
  expect(shortcutFor({ ...alt, ctrlKey: true }, false)).toBeNull()
  expect(shortcutFor({ ...alt, metaKey: true }, false)).toBeNull()
})

describe('shortcutFor on macOS', () => {
  it.each(digits)('takes_cmd_%s_as_%s', (digit, action) => {
    expect(shortcutFor(press(digit, { meta: true }, `Digit${digit}`), true)).toBe(action)
  })

  it.each(letters)('takes_cmd_%s_as_%s', (letter, action) => {
    expect(shortcutFor(press(letter, { meta: true }), true)).toBe(action)
  })

  it('takes_cmd_question_mark_and_leaves_settings_and_the_menu_to_the_menu_bar', () => {
    expect(shortcutFor(press('?', { meta: true, shift: true }), true)).toBe('shortcuts')
    // Cmd+, belongs to the native menu bar, which has no F10.
    expect(shortcutFor(press(',', { meta: true }), true)).toBeNull()
    expect(shortcutFor(press('p', { meta: true }), true)).toBeNull()
    expect(shortcutFor(press('F10'), true)).toBeNull()
  })

  it('ignores_the_keys_of_linux_and_windows', () => {
    // Option with a digit types a character on a Mac.
    expect(shortcutFor(press('¡', { alt: true }, 'Digit1'), true)).toBeNull()
    expect(shortcutFor(press('f', { ctrl: true }), true)).toBeNull()
  })
})

describe('shortcutLabel', () => {
  it('names_the_keys_for_the_platform_and_language', () => {
    expect(shortcutLabel('grouped', false, 'Ctrl')).toBe('Alt+2')
    expect(shortcutLabel('search', false, 'Strg')).toBe('Strg+F')
    expect(shortcutLabel('menu', false, 'Ctrl')).toBe('F10')
    expect(shortcutLabel('shortcuts', false, 'Ctrl')).toBe('Ctrl+?')
    expect(shortcutLabel('grouped', true, 'Ctrl')).toBe('⌘2')
    expect(shortcutLabel('editor', true, 'Ctrl')).toBe('⌘E')
    expect(shortcutLabel('settings', true, 'Ctrl')).toBe('⌘,')
    expect(shortcutLabel('menu', true, 'Ctrl')).toBeNull()
  })

  it('has_a_label_for_every_shortcut_off_macos', () => {
    for (const { action } of SHORTCUTS) expect(shortcutLabel(action, false, 'Ctrl')).toBeTruthy()
  })
})
