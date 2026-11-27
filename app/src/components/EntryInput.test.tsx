import { act, render, screen } from '@testing-library/react'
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
})
