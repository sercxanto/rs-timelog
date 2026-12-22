import { act, fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { browseHistory, getSuggestions } from '../api'
import type { SuggestionView } from '../bindings/SuggestionView'
import { commandError, deferred } from '../testData'
import { useEntryDraft } from '../useEntryDraft'
import { EntryInput } from './EntryInput'

vi.mock('../api')

type Submit = (text: string) => Promise<void>

function setup(onSubmit = vi.fn<Submit>().mockResolvedValue(undefined)) {
  const user = userEvent.setup()
  function Field() {
    const draft = useEntryDraft()
    return <EntryInput draft={draft} onSubmit={onSubmit} />
  }
  render(<Field />)
  const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
  const button = screen.getByRole('button', { name: 'Add' })
  return { user, field, button, onSubmit }
}

/** What the Rust side suggests for any text starting with "p". */
const suggested: SuggestionView[] = [
  { text: 'Pause', label: 'Pause' },
  { text: 'Projekt A: Review', label: 'Projekt A: Review' },
  { text: 'Projekt B: Planung', label: 'Projekt B: Planung' },
]

/** The list of suggestions, once it is there. */
const suggestionList = () => screen.findByRole('listbox', { name: 'Suggestions' })

/** The labels of the suggestions shown. */
async function labels() {
  const list = await suggestionList()
  return within(list)
    .getAllByRole('option')
    .map((option) => option.textContent)
}

/** The option that is selected, if any. */
function selectedOption() {
  return screen.queryByRole('option', { selected: true })
}

describe('EntryInput', () => {
  beforeEach(() => {
    vi.mocked(getSuggestions).mockImplementation(async (text) =>
      text.toLowerCase().startsWith('p') ? suggested : [],
    )
    vi.mocked(browseHistory).mockResolvedValue({ position: 0, text: null })
    // Not there in jsdom.
    Element.prototype.scrollIntoView = vi.fn()
  })

  it('submits_on_enter_and_clears', async () => {
    const { user, field, onSubmit } = setup()
    await user.type(field, '  Projekt A: Review {Enter}')
    // The text goes out as typed, trimming is up to the Rust side.
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('  Projekt A: Review ')
    expect(field.value).toBe('')
  })

  it('submits_on_the_add_button_and_takes_the_focus_back', async () => {
    const { user, field, button, onSubmit } = setup()
    await user.type(field, 'Mail')
    await user.click(button)
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(field.value).toBe('')
    expect(document.activeElement).toBe(field)
  })

  it('keeps_text_when_submit_fails', async () => {
    const failure = commandError('appendNotWritten', { path: '/logs/timelog.txt' })
    const { user, field, onSubmit } = setup(vi.fn<Submit>().mockRejectedValue(failure))
    await user.type(field, 'Mail{Enter}')
    expect(onSubmit).toHaveBeenCalledOnce()
    expect(field.value).toBe('Mail')
    expect(screen.getByRole('alert').textContent).toBe(
      'Could not save the entry to /logs/timelog.txt. Nothing was written. You can try again.',
    )
    expect(document.activeElement).toBe(field)
  })

  it('removes_the_error_once_a_submit_succeeds', async () => {
    const onSubmit = vi
      .fn<Submit>()
      .mockRejectedValueOnce(
        commandError('appendNotWritten', { path: '/logs/timelog.txt', detail: 'disk full' }),
      )
      .mockResolvedValue(undefined)
    const { user, field } = setup(onSubmit)
    await user.type(field, 'Mail{Enter}')
    expect(screen.getByRole('alert')).toBeTruthy()
    await user.type(field, '{Enter}')
    expect(onSubmit).toHaveBeenCalledTimes(2)
    expect(screen.queryByRole('alert')).toBeNull()
    expect(field.value).toBe('')
  })

  it('ignores_blank_submit', async () => {
    const { user, field, button, onSubmit } = setup()
    await user.type(field, '   {Enter}')
    await user.click(button)
    expect(field.value).toBe('   ')
    expect(onSubmit).not.toHaveBeenCalled()
  })

  it('has_focus_on_mount', () => {
    const { field } = setup()
    expect(document.activeElement).toBe(field)
  })

  it('enter_confirming_a_composition_does_not_submit', () => {
    const { field, onSubmit } = setup()
    fireEvent.change(field, { target: { value: 'Mail' } })
    // WebKit reports the Enter that ends a composition with this key code.
    // The browser must not submit the form with it either, so it is prevented.
    expect(fireEvent.keyDown(field, { key: 'Enter', keyCode: 229 })).toBe(false)
    expect(fireEvent.keyDown(field, { key: 'Enter', isComposing: true })).toBe(false)
    expect(onSubmit).not.toHaveBeenCalled()
    expect(field.value).toBe('Mail')
    fireEvent.keyDown(field, { key: 'Enter', keyCode: 13 })
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('Mail')
  })

  it('enter_right_after_a_composition_ends_does_not_submit', () => {
    const { field, onSubmit } = setup()
    fireEvent.change(field, { target: { value: 'Mail ¨' } })
    // As Safari on macOS reports Option+u followed by Enter: the composition
    // ends first, then the Enter comes with the composed text in its key.
    fireEvent.compositionEnd(field, { data: '¨' })
    expect(fireEvent.keyDown(field, { key: '¨\r', code: 'Enter', keyCode: 13 })).toBe(false)
    fireEvent.keyUp(field, { key: 'Enter', code: 'Enter', keyCode: 13 })
    expect(onSubmit).not.toHaveBeenCalled()
    expect(field.value).toBe('Mail ¨')
    fireEvent.keyDown(field, { key: 'Enter', code: 'Enter', keyCode: 13 })
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('Mail ¨')
  })

  it('enter_after_a_composition_ended_by_a_letter_submits', () => {
    const { field, onSubmit } = setup()
    fireEvent.change(field, { target: { value: 'Müll' } })
    // Option+u, then u: the composition ends while the u is down.
    fireEvent.compositionEnd(field, { data: 'ü' })
    fireEvent.keyUp(field, { key: 'u', code: 'KeyU', keyCode: 85 })
    fireEvent.keyDown(field, { key: 'Enter', code: 'Enter', keyCode: 13 })
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('Müll')
  })

  it('an_enter_is_known_by_its_code_too', () => {
    const { field, onSubmit } = setup()
    fireEvent.change(field, { target: { value: 'Mail' } })
    expect(fireEvent.keyDown(field, { key: 'x\r', code: 'Enter', keyCode: 13 })).toBe(false)
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('Mail')
  })

  it('other_keys_of_a_composition_are_left_to_the_input_method', async () => {
    const { user, field } = setup()
    await user.type(field, 'p')
    await suggestionList()
    // Not prevented either, so that the input method gets them.
    expect(fireEvent.keyDown(field, { key: 'ArrowDown', isComposing: true })).toBe(true)
    expect(fireEvent.keyDown(field, { key: 'ArrowDown', keyCode: 229 })).toBe(true)
    expect(fireEvent.keyDown(field, { key: 'PageUp', isComposing: true })).toBe(true)
    expect(selectedOption()).toBeNull()
    expect(browseHistory).not.toHaveBeenCalled()
    // The list is still open: Escape of a composition does not close it.
    expect(fireEvent.keyDown(field, { key: 'Escape', isComposing: true })).toBe(true)
    expect(screen.queryByRole('listbox')).not.toBeNull()
    // Without a composition the same key is handled.
    await user.keyboard('{ArrowDown}')
    expect(selectedOption()?.textContent).toBe('Pause')
  })

  it('clears_the_field_right_on_enter', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    expect(field.value).toBe('')
    await act(async () => pending.resolve())
    expect(field.value).toBe('')
  })

  it('keeps_what_is_typed_while_a_submit_is_pending', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    await user.type(field, 'Next')
    await act(async () => pending.resolve())
    expect(field.value).toBe('Next')
  })

  it('puts_the_text_back_when_a_submit_fails', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    expect(field.value).toBe('')
    await act(async () =>
      pending.reject(
        commandError('appendNotWritten', { path: '/logs/timelog.txt', detail: 'disk full' }),
      ),
    )
    expect(field.value).toBe('Mail')
    expect(screen.getByRole('alert').textContent).toContain('disk full')
    expect(document.activeElement).toBe(field)
  })

  it('names_the_text_that_was_not_added_when_the_field_has_new_text', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    await user.type(field, 'Next')
    await act(async () =>
      pending.reject(
        commandError('appendNotWritten', { path: '/logs/timelog.txt', detail: 'disk full' }),
      ),
    )
    expect(field.value).toBe('Next')
    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain('disk full')
    expect(alert.textContent).toContain('Not added: Mail')
    expect(document.activeElement).toBe(field)
  })

  it('says_maybe_not_added_when_the_text_may_be_in_the_file', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    await user.type(field, 'Next')
    const failure = commandError('appendMaybeWritten', { path: '/log' }, 'maybeWritten')
    await act(async () => pending.reject(failure))
    expect(field.value).toBe('Next')
    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain('Some or all of it may have been written.')
    expect(alert.textContent).toContain('Maybe not added: Mail')
    expect(alert.textContent).not.toContain('Not added')
  })

  it('submits_only_once_while_a_submit_is_pending', async () => {
    const pending = deferred<void>()
    const { user, field, button, onSubmit } = setup(
      vi.fn<Submit>().mockReturnValueOnce(pending.promise).mockResolvedValue(undefined),
    )
    await user.type(field, 'Mail{Enter}')
    await user.type(field, 'Next{Enter}')
    await user.click(button)
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(field.value).toBe('Next')

    await act(async () => pending.resolve())
    expect(field.value).toBe('Next')
    // Afterwards the next entry can be submitted.
    await user.type(field, '{Enter}')
    expect(onSubmit).toHaveBeenLastCalledWith('Next')
    expect(onSubmit).toHaveBeenCalledTimes(2)
    expect(field.value).toBe('')
  })

  it('shows_suggestions_while_typing', async () => {
    const { user, field } = setup()
    await user.type(field, 'pa')
    expect(getSuggestions).toHaveBeenLastCalledWith('pa')
    expect(await labels()).toEqual(['Pause', 'Projekt A: Review', 'Projekt B: Planung'])
    expect(field.getAttribute('aria-expanded')).toBe('true')
    expect(field.getAttribute('aria-autocomplete')).toBe('list')
    expect(field.getAttribute('aria-controls')).toBe((await suggestionList()).id)
    expect(field.getAttribute('aria-activedescendant')).toBeNull()
  })

  it('names_the_list_only_while_it_is_open', async () => {
    const { user, field } = setup()
    expect(field.getAttribute('aria-controls')).toBeNull()
    await user.type(field, 'p')
    await suggestionList()
    expect(field.getAttribute('aria-controls')).not.toBeNull()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.getAttribute('aria-controls')).toBeNull()
  })

  it('down_and_enter_take_a_suggestion_without_submitting', async () => {
    const { user, field, onSubmit } = setup()
    await user.type(field, '-15 pa')
    vi.mocked(getSuggestions).mockResolvedValue([
      { text: '-15 Pause', label: 'Pause' },
      { text: '-15 Projekt A: Review', label: 'Projekt A: Review' },
    ])
    await user.type(field, 'r')
    expect(await labels()).toEqual(['Pause', 'Projekt A: Review'])
    await user.keyboard('{ArrowDown}{ArrowDown}')
    expect(selectedOption()?.textContent).toBe('Projekt A: Review')
    expect(field.getAttribute('aria-activedescendant')).toBe(selectedOption()?.id)
    await user.keyboard('{Enter}')
    expect(field.value).toBe('-15 Projekt A: Review')
    expect(field.selectionStart).toBe(field.value.length)
    expect(onSubmit).not.toHaveBeenCalled()
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.getAttribute('aria-expanded')).toBe('false')
  })

  it('enter_without_a_selection_submits', async () => {
    const { user, field, onSubmit } = setup()
    await user.type(field, 'pa')
    await suggestionList()
    await user.keyboard('{Enter}')
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('pa')
  })

  it('up_from_the_first_suggestion_goes_back_to_the_field', async () => {
    const { user, field } = setup()
    await user.type(field, 'p')
    await suggestionList()
    await user.keyboard('{ArrowDown}')
    expect(selectedOption()?.textContent).toBe('Pause')
    await user.keyboard('{ArrowUp}')
    expect(selectedOption()).toBeNull()
    expect(field.getAttribute('aria-activedescendant')).toBeNull()
    // The list stays open, and up again goes to the last one, where down stays.
    await user.keyboard('{ArrowUp}')
    expect(selectedOption()?.textContent).toBe('Projekt B: Planung')
    await user.keyboard('{ArrowDown}')
    expect(selectedOption()?.textContent).toBe('Projekt B: Planung')
    expect(field.value).toBe('p')
  })

  it('Escape keeps suggestions closed while a replacement list is pending', async () => {
    const { user, field } = setup()
    await user.type(field, 'p')
    await suggestionList()
    const late = deferred<SuggestionView[]>()
    vi.mocked(getSuggestions).mockReturnValueOnce(late.promise)
    await user.keyboard('r{Escape}')
    await act(async () => late.resolve(suggested))
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.value).toBe('pr')
    await user.keyboard('o')
    expect(await suggestionList()).toBeTruthy()
  })

  it('escape_closes_the_list', async () => {
    const { user, field } = setup()
    await user.type(field, 'p')
    await suggestionList()
    await user.keyboard('{ArrowDown}{Escape}')
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.value).toBe('p')
    expect(field.getAttribute('aria-activedescendant')).toBeNull()
    // Until the user changes the text again.
    await user.type(field, 'a')
    expect(await labels()).toHaveLength(3)
    expect(selectedOption()).toBeNull()
  })

  it('clicking_a_suggestion_takes_it_and_keeps_the_focus', async () => {
    const { user, field, onSubmit } = setup()
    await user.type(field, 'pa')
    await suggestionList()
    await user.click(screen.getByRole('option', { name: 'Projekt A: Review' }))
    expect(field.value).toBe('Projekt A: Review')
    expect(document.activeElement).toBe(field)
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(onSubmit).not.toHaveBeenCalled()
  })

  it('ignores_suggestions_for_an_older_text', async () => {
    const older = deferred<SuggestionView[]>()
    const newer = deferred<SuggestionView[]>()
    vi.mocked(getSuggestions).mockReturnValueOnce(older.promise).mockReturnValueOnce(newer.promise)
    const { user, field } = setup()
    await user.type(field, 'pr')
    expect(getSuggestions).toHaveBeenNthCalledWith(1, 'p')
    expect(getSuggestions).toHaveBeenNthCalledWith(2, 'pr')
    await act(async () => newer.resolve([{ text: 'Projekt A', label: 'Projekt A' }]))
    await act(async () => older.resolve([{ text: 'Pause', label: 'Pause' }]))
    expect(await labels()).toEqual(['Projekt A'])
  })

  it('a_late_answer_does_not_open_a_closed_list', async () => {
    const answer = deferred<SuggestionView[]>()
    vi.mocked(getSuggestions).mockReturnValueOnce(answer.promise)
    const { user, field } = setup()
    await user.type(field, 'p')
    await user.tab()
    await act(async () => answer.resolve(suggested))
    expect(screen.queryByRole('listbox')).toBeNull()
  })

  it('page_up_and_down_browse_the_history', async () => {
    vi.mocked(browseHistory).mockImplementation(async (_typed, position, delta) => {
      const next = Math.max(0, Math.min(2, position + delta))
      return { position: next, text: [null, 'Mittag', 'Migration'][next] }
    })
    const { user, field } = setup()
    await user.type(field, 'Mi')
    await user.keyboard('{PageUp}')
    expect(browseHistory).toHaveBeenLastCalledWith('Mi', 0, 1)
    expect(field.value).toBe('Mittag')
    // What the history has added is selected, so typing replaces it.
    expect(field.selectionStart).toBe(2)
    expect(field.selectionEnd).toBe(6)
    await user.keyboard('{PageUp}')
    expect(browseHistory).toHaveBeenLastCalledWith('Mi', 1, 1)
    expect(field.value).toBe('Migration')
    expect(field.selectionStart).toBe(2)
    await user.keyboard('{PageDown}')
    expect(browseHistory).toHaveBeenLastCalledWith('Mi', 2, -1)
    expect(field.value).toBe('Mittag')
    await user.keyboard('{PageDown}')
    expect(browseHistory).toHaveBeenLastCalledWith('Mi', 1, -1)
    expect(field.value).toBe('Mi')
    // Paging does not ask for suggestions.
    expect(getSuggestions).toHaveBeenCalledTimes(2)
  })

  it('typing_resets_the_history_position', async () => {
    vi.mocked(browseHistory).mockResolvedValue({ position: 1, text: 'Mittag' })
    const { user, field } = setup()
    await user.type(field, 'Mi')
    await user.keyboard('{PageUp}')
    expect(field.value).toBe('Mittag')
    await user.keyboard('x')
    expect(field.value).toBe('Mix')
    await user.keyboard('{PageUp}')
    expect(browseHistory).toHaveBeenLastCalledWith('Mix', 0, 1)
  })

  it('page_up_closes_the_list', async () => {
    const { user, field } = setup()
    await user.type(field, 'p')
    await suggestionList()
    await user.keyboard('{PageUp}')
    expect(screen.queryByRole('listbox')).toBeNull()
  })

  it('the_list_closes_after_submit_and_on_blur', async () => {
    const { user, field, onSubmit } = setup()
    await user.type(field, 'pa')
    await suggestionList()
    await user.click(screen.getByRole('button', { name: 'Add' }))
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('pa')
    expect(screen.queryByRole('listbox')).toBeNull()
    await user.type(field, 'p')
    await suggestionList()
    await user.tab()
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.getAttribute('aria-expanded')).toBe('false')
  })

  it('editing invalidates the selected suggestion immediately', async () => {
    const { user, field, onSubmit } = setup()
    await user.type(field, 'p')
    await suggestionList()
    await user.keyboard('{ArrowDown}')
    expect(selectedOption()?.textContent).toBe('Pause')
    const late = deferred<SuggestionView[]>()
    vi.mocked(getSuggestions).mockReturnValueOnce(late.promise)
    await user.keyboard('x{Enter}')
    await act(async () => late.resolve(suggested))
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('px')
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.getAttribute('aria-activedescendant')).toBeNull()
  })

  describe('text of several lines', () => {
    const refusal =
      'Nothing was inserted: the text has more than one line, but an entry is a single line.'

    /** Text with a line break between parts which are not blank. */
    const severalLines = [
      ['a line feed', 'a\nb'],
      ['CR and LF', 'a\r\nb'],
      ['a carriage return', 'a\rb'],
      ['a blank line', 'a\n\nb'],
      ['breaks at the ends too', '\n a \nb\n'],
    ]

    /** Text which fits into one line once its ends are trimmed. */
    const oneLine = [
      ['no line break', 'Mail'],
      ['a final line feed', 'Mail\n'],
      ['a final CR and LF', 'Mail\r\n'],
      ['a leading line break', '\nMail'],
      ['blank lines around it', '\r\n  \r\nMail \n\n'],
    ]

    /** Drops `text` on `field`. Returns false if the browser is kept from inserting it. */
    function drop(field: HTMLElement, text: string) {
      const dataTransfer = { getData: (type: string) => (type === 'text/plain' ? text : '') }
      return fireEvent.drop(field, { dataTransfer })
    }

    it.each(severalLines)('is_not_pasted_with_%s', async (_name, pasted) => {
      const { user, field, onSubmit } = setup()
      await user.type(field, 'Mail ')
      await user.paste(pasted)
      expect(field.value).toBe('Mail ')
      expect(screen.getByRole('alert').textContent).toBe(refusal)
      expect(onSubmit).not.toHaveBeenCalled()
    })

    it.each(oneLine)('is_not_meant_by_a_paste_with_%s', async (_name, pasted) => {
      const { user, field } = setup()
      await user.paste(pasted)
      // Line breaks at the ends go, as the browser removes them.
      expect(field.value).toBe(pasted.replace(/[\r\n]/g, ''))
      expect(screen.queryByRole('alert')).toBeNull()
    })

    it.each(severalLines)('is_not_dropped_with_%s', (_name, dropped) => {
      const { field } = setup()
      let inserted = true
      act(() => {
        inserted = drop(field, dropped)
      })
      expect(inserted).toBe(false)
      expect(screen.getByRole('alert').textContent).toBe(refusal)
    })

    it.each(oneLine)('is_not_meant_by_a_drop_with_%s', (_name, dropped) => {
      const { field } = setup()
      expect(drop(field, dropped)).toBe(true)
      expect(screen.queryByRole('alert')).toBeNull()
    })

    it('refuses_a_paste_that_would_join_words_across_a_line_break', async () => {
      const { user, field } = setup()
      await user.type(field, 'Review')
      await user.paste('\nMail')
      expect(field.value).toBe('Review')
      expect(screen.getByRole('alert').textContent).toBe(refusal)
    })

    it('takes_a_paste_with_a_line_break_at_the_end_of_the_field', async () => {
      const { user, field } = setup()
      await user.type(field, 'Review ')
      await user.paste('Mail\n')
      expect(field.value).toBe('Review Mail')
      expect(screen.queryByRole('alert')).toBeNull()
    })

    it('refuses_a_paste_over_a_selection_that_leaves_text_around_the_break', async () => {
      const { user, field } = setup()
      await user.type(field, 'Review Mail')
      field.setSelectionRange(2, 6)
      await user.paste('\n')
      expect(field.value).toBe('Review Mail')
      expect(screen.getByRole('alert').textContent).toBe(refusal)
    })

    it('refuses_a_drop_with_a_line_break_into_a_non_empty_field', async () => {
      const { user, field } = setup()
      await user.type(field, 'Review')
      let inserted = true
      act(() => {
        inserted = drop(field, 'Mail\n')
      })
      expect(inserted).toBe(false)
      expect(screen.getByRole('alert').textContent).toBe(refusal)
    })

    it.each([
      ['typing', 'x'],
      ['deleting', '{Backspace}'],
    ])('is_forgotten_on_%s', async (_name, keys) => {
      const { user, field } = setup()
      await user.type(field, 'Mail')
      await user.paste('a\nb')
      await user.type(field, keys)
      expect(screen.queryByRole('alert')).toBeNull()
    })

    it('is_forgotten_on_a_paste_that_fits', async () => {
      const { user, field } = setup()
      await user.paste('a\nb')
      await user.paste('Mail')
      expect(field.value).toBe('Mail')
      expect(screen.queryByRole('alert')).toBeNull()
    })

    it.each([
      ['a_submit', 'Mail', 1],
      ['a_blank_submit', '  ', 0],
    ])('is_forgotten_on_%s', async (_name, typed, submits) => {
      const { user, field, button, onSubmit } = setup()
      await user.type(field, typed)
      await user.paste('a\nb')
      await user.click(button)
      expect(onSubmit).toHaveBeenCalledTimes(submits)
      expect(screen.queryByRole('alert')).toBeNull()
    })

    it('leaves_the_error_of_a_submit_standing', async () => {
      const onSubmit = vi
        .fn<Submit>()
        .mockRejectedValue(
          commandError('appendNotWritten', { path: '/logs/timelog.txt', detail: 'disk full' }),
        )
      const { user, field } = setup(onSubmit)
      await user.type(field, 'Mail{Enter}')
      await user.paste('a\nb')
      expect(screen.getAllByRole('alert').map((alert) => alert.textContent)).toEqual([
        refusal,
        expect.stringContaining('disk full'),
      ])
    })
  })
})
