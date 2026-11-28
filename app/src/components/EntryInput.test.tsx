import { act, fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { deferred } from '../testData'
import { EntryInput } from './EntryInput'

type Submit = (text: string) => Promise<void>

/** Renders the entry field with `onSubmit`. */
function setup(onSubmit = vi.fn<Submit>().mockResolvedValue(undefined)) {
  const user = userEvent.setup()
  render(<EntryInput onSubmit={onSubmit} />)
  const field = screen.getByRole<HTMLInputElement>('textbox', { name: 'New entry' })
  const button = screen.getByRole('button', { name: 'Add' })
  return { user, field, button, onSubmit }
}

describe('EntryInput', () => {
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
    const failure = { kind: 'io', message: 'Could not save the entry to /logs/timelog.txt' }
    const { user, field, onSubmit } = setup(vi.fn<Submit>().mockRejectedValue(failure))
    await user.type(field, 'Mail{Enter}')
    expect(onSubmit).toHaveBeenCalledOnce()
    expect(field.value).toBe('Mail')
    expect(screen.getByRole('alert').textContent).toBe(failure.message)
    expect(document.activeElement).toBe(field)
  })

  it('removes_the_error_once_a_submit_succeeds', async () => {
    const onSubmit = vi
      .fn<Submit>()
      .mockRejectedValueOnce({ kind: 'io', message: 'disk full' })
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

  it('submits_only_once_while_a_submit_is_pending', async () => {
    const pending = deferred<void>()
    const { user, field, button, onSubmit } = setup(
      vi.fn<Submit>().mockReturnValueOnce(pending.promise).mockResolvedValue(undefined),
    )
    await user.type(field, 'Mail{Enter}{Enter}')
    await user.click(button)
    expect(onSubmit).toHaveBeenCalledExactlyOnceWith('Mail')

    await act(async () => pending.resolve())
    expect(field.value).toBe('')
    // Afterwards the next entry can be submitted.
    await user.type(field, 'Review{Enter}')
    expect(onSubmit).toHaveBeenLastCalledWith('Review')
    expect(onSubmit).toHaveBeenCalledTimes(2)
  })

  it('keeps_what_is_typed_while_a_submit_is_pending', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    await user.type(field, 'Review')
    expect(field.value).toBe('MailReview')
    await act(async () => pending.resolve())
    // Only what has been entered goes.
    expect(field.value).toBe('Review')
  })

  it('keeps_a_text_replaced_while_a_submit_is_pending', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    await user.clear(field)
    await user.type(field, 'Review')
    await act(async () => pending.resolve())
    expect(field.value).toBe('Review')
  })

  it('keeps_everything_when_a_pending_submit_fails', async () => {
    const pending = deferred<void>()
    const { user, field } = setup(vi.fn<Submit>().mockReturnValue(pending.promise))
    await user.type(field, 'Mail{Enter}')
    await user.type(field, ' and more')
    await act(async () => pending.reject({ kind: 'io', message: 'disk full' }))
    expect(field.value).toBe('Mail and more')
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
      const onSubmit = vi.fn<Submit>().mockRejectedValue({ kind: 'io', message: 'disk full' })
      const { user, field } = setup(onSubmit)
      await user.type(field, 'Mail{Enter}')
      await user.paste('a\nb')
      expect(screen.getAllByRole('alert').map((alert) => alert.textContent)).toEqual([
        refusal,
        'disk full',
      ])
    })
  })
})
