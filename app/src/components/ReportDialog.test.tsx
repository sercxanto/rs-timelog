import { StrictMode, useState } from 'react'
import { act, fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { copyReport, getReport, saveReport } from '../api'
import { LanguageContext } from '../i18n'
import { commandError, deferred } from '../testData'
import { ReportDialog } from './ReportDialog'

vi.mock('../api', () => ({
  copyReport: vi.fn(),
  getReport: vi.fn(),
  saveReport: vi.fn(),
}))

const firstReport = { text: 'Work report\nCafé: 1:00\n', suggestedFileName: 'week-2026-11-29.txt' }
const latestReport = { text: 'Monthly work report\n', suggestedFileName: 'month-2026-11.txt' }

function setup() {
  function Window() {
    const [open, setOpen] = useState(false)
    return (
      <>
        <button type="button" onClick={() => setOpen(true)}>
          Reports…
        </button>
        {open && (
          <ReportDialog
            period="week"
            anchorDate="2026-11-29"
            reportStyle="categorized"
            onClose={() => setOpen(false)}
          />
        )}
      </>
    )
  }
  vi.mocked(getReport).mockResolvedValue(firstReport)
  vi.mocked(copyReport).mockResolvedValue(undefined)
  vi.mocked(saveReport).mockResolvedValue(true)
  const user = userEvent.setup()
  render(
    <StrictMode>
      <Window />
    </StrictMode>,
  )
  const opener = screen.getByRole('button', { name: 'Reports…' })
  return { user, opener }
}

const dialog = () => within(screen.getByRole('dialog', { name: 'Reports' }))
const preview = () => dialog().getByRole<HTMLTextAreaElement>('textbox', { name: 'Report preview' })
const choice = (name: string) => dialog().getByRole<HTMLSelectElement>('combobox', { name })
const button = (name: string) => dialog().getByRole<HTMLButtonElement>('button', { name })

describe('ReportDialog', () => {
  it('copies_and_saves_exactly_the_preview', async () => {
    const { user, opener } = setup()
    await user.click(opener)
    expect(choice('Period').value).toBe('week')
    expect(choice('Style').value).toBe('categorized')
    expect(getReport).toHaveBeenLastCalledWith({
      range: { kind: 'period', period: 'week', date: '2026-11-29' },
      style: 'categorized',
    })
    expect(preview().readOnly).toBe(true)
    expect(preview().value).toBe('Work report\nCafé: 1:00\n')

    await user.click(button('Copy'))
    expect(copyReport).toHaveBeenCalledExactlyOnceWith('Work report\nCafé: 1:00\n')
    expect(dialog().getByRole('status').textContent).toBe('Report copied.')
    await user.click(button('Save…'))
    expect(saveReport).toHaveBeenCalledExactlyOnceWith({
      text: 'Work report\nCafé: 1:00\n',
      suggestedFileName: 'week-2026-11-29.txt',
    })
    expect(dialog().getByRole('status').textContent).toBe('Report saved.')
  })

  it('a_stale_preview_cannot_be_exported', async () => {
    const { user, opener } = setup()
    await user.click(opener)
    const earlier = deferred<typeof firstReport>()
    const latest = deferred<typeof latestReport>()
    vi.mocked(getReport).mockReturnValueOnce(earlier.promise).mockReturnValueOnce(latest.promise)
    await user.selectOptions(choice('Style'), 'plain')
    expect(preview().value).toBe('')
    expect(button('Copy').disabled).toBe(true)
    expect(button('Save…').disabled).toBe(true)
    await user.selectOptions(choice('Period'), 'month')
    await act(async () => latest.resolve(latestReport))
    await act(async () => earlier.resolve(firstReport))
    expect(preview().value).toBe('Monthly work report\n')
    await user.click(button('Copy'))
    expect(copyReport).toHaveBeenCalledExactlyOnceWith('Monthly work report\n')
  })

  it('keeps_export_unavailable_for_incomplete_and_rejected_dates', async () => {
    const { user, opener } = setup()
    await user.click(opener)
    await user.selectOptions(choice('Period'), 'custom')
    const first = dialog().getByLabelText('From')
    const last = dialog().getByLabelText('To')
    expect((first as HTMLInputElement).value).toBe('2026-11-29')
    expect((last as HTMLInputElement).value).toBe('2026-11-29')
    const calls = vi.mocked(getReport).mock.calls.length
    fireEvent.change(first, { target: { value: '' } })
    expect(getReport).toHaveBeenCalledTimes(calls)
    expect(button('Copy').disabled).toBe(true)
    expect(button('Save…').disabled).toBe(true)

    vi.mocked(getReport).mockRejectedValueOnce(commandError('reportInvalidRange'))
    fireEvent.change(first, { target: { value: '2026-11-30' } })
    expect(getReport).toHaveBeenLastCalledWith({
      range: { kind: 'custom', first: '2026-11-30', last: '2026-11-29' },
      style: 'categorized',
    })
    expect((await dialog().findByRole('alert')).textContent).toBe(
      'The report end date must be on or after its start date.',
    )
    expect(button('Copy').disabled).toBe(true)
    expect(button('Save…').disabled).toBe(true)
  })

  it('shows_save_errors_and_returns_to_the_preview_after_canceling', async () => {
    const { user, opener } = setup()
    await user.click(opener)
    vi.mocked(saveReport).mockRejectedValueOnce(commandError('reportSave', { path: '/report' }))
    await user.click(button('Save…'))
    expect(dialog().getByRole('alert').textContent).toBe('Could not save /report.')

    vi.mocked(saveReport).mockResolvedValueOnce(false)
    await user.click(button('Save…'))
    expect(dialog().queryByRole('alert')).toBeNull()
    expect(dialog().getByRole('status').textContent).toBe('')
    expect(preview().value).toBe('Work report\nCafé: 1:00\n')
    expect(button('Save…').disabled).toBe(false)
  })

  it('restores_focus_to_the_opener_when_closed', async () => {
    const { user, opener } = setup()
    await user.click(opener)
    expect(document.activeElement).toBe(choice('Period'))
    await user.click(button('Close'))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(document.activeElement).toBe(opener)
  })
})

it('blocks exporting the previous language until a fresh preview arrives', async () => {
  vi.mocked(getReport).mockResolvedValue(firstReport)
  const pending = deferred<typeof firstReport>()
  const onClose = vi.fn()
  const renderDialog = (language: 'en' | 'de') => (
    <LanguageContext value={language}>
      <ReportDialog period="week" anchorDate="2026-11-29" reportStyle="plain" onClose={onClose} />
    </LanguageContext>
  )
  const { rerender } = render(renderDialog('en'))
  await screen.findByDisplayValue(/Work report/)
  vi.mocked(getReport).mockReturnValueOnce(pending.promise)
  rerender(renderDialog('de'))
  const save = screen.getByRole<HTMLButtonElement>('button', { name: 'Speichern…' })
  expect(save.disabled).toBe(true)
  expect(screen.getByRole('status').textContent).toBe('Bericht wird geladen…')
  await act(async () => pending.resolve({ ...firstReport, text: 'Arbeitsbericht' }))
  expect(screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Berichtsvorschau' }).value).toBe(
    'Arbeitsbericht',
  )
  expect(save.disabled).toBe(false)
})
