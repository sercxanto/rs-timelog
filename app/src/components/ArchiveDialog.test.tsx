import { act, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { archiveOldEntries, getArchivePreview } from '../api'
import type { ArchivePreviewView } from '../bindings/ArchivePreviewView'
import type { LanguageView } from '../bindings/LanguageView'
import { LanguageContext } from '../i18n'
import { deferred } from '../testData'
import { ArchiveDialog } from './ArchiveDialog'

vi.mock('../api', () => ({
  archiveOldEntries: vi.fn(),
  getArchivePreview: vi.fn(),
}))

const due: ArchivePreviewView = {
  kind: 'due',
  due: { first: { year: 2017, month: 1 }, last: { year: 2026, month: 9 }, entries: 34120 },
  folder: '/logs/archive',
}
const nothingDue: ArchivePreviewView = {
  kind: 'nothingDue',
  oldestKept: { year: 2026, month: 10 },
  folder: '/logs/archive',
}
const result = { months: 2, entries: 412, folder: '/logs/archive' }

function setup(preview: ArchivePreviewView = due, language: LanguageView = 'en') {
  vi.mocked(getArchivePreview).mockResolvedValue(preview)
  const onClose = vi.fn<() => void>()
  const onArchived = vi.fn<(done: typeof result) => void>()
  const onFailed = vi.fn<() => void>()
  const user = userEvent.setup()
  render(
    <LanguageContext value={language}>
      <ArchiveDialog onClose={onClose} onArchived={onArchived} onFailed={onFailed} />
    </LanguageContext>,
  )
  return { user, onClose, onArchived, onFailed }
}

const dialog = (name = 'Archive old entries') => within(screen.getByRole('dialog', { name }))

beforeEach(() => {
  vi.mocked(archiveOldEntries).mockResolvedValue(result)
})

describe('ArchiveDialog', () => {
  it('lists months, entries, folder and the advice to close the file elsewhere', async () => {
    setup()
    const body = dialog()
    expect(await body.findByText(/January 2017 to September 2026/)).toBeTruthy()
    expect(body.getByText(/34,120 entries/)).toBeTruthy()
    expect(body.getByText(/\/logs\/archive/)).toBeTruthy()
    expect(body.getByText(/Close timelog\.txt in your editor and in gtimelog first/)).toBeTruthy()
    expect(body.getByRole<HTMLButtonElement>('button', { name: 'Archive' }).disabled).toBe(false)
    expect(body.getByRole('button', { name: 'Cancel' })).toBeTruthy()
  })

  it('names a single month and speaks of a single entry in the singular', async () => {
    setup({
      kind: 'due',
      due: { first: { year: 2026, month: 9 }, last: { year: 2026, month: 9 }, entries: 1 },
      folder: '/a',
    })
    const body = dialog()
    expect(await body.findByText(/September 2026 \(1 entry\)/)).toBeTruthy()
    expect(body.queryByText(/September 2026 to/)).toBeNull()
  })

  it('says nothing is due and names the oldest kept month', async () => {
    setup(nothingDue)
    const body = dialog()
    expect(await body.findByText(/Nothing is due/)).toBeTruthy()
    expect(body.getByText(/October 2026/)).toBeTruthy()
    expect(body.getByRole<HTMLButtonElement>('button', { name: 'Archive' }).disabled).toBe(true)
    expect(body.getByRole('button', { name: 'Cancel' })).toBeTruthy()
  })

  it('keeps Archive disabled while the preview loads', async () => {
    const pending = deferred<ArchivePreviewView>()
    vi.mocked(getArchivePreview).mockReturnValue(pending.promise)
    render(<ArchiveDialog onClose={vi.fn()} onArchived={vi.fn()} onFailed={vi.fn()} />)
    expect(dialog().getByRole<HTMLButtonElement>('button', { name: 'Archive' }).disabled).toBe(true)
    expect(dialog().getByRole('status').textContent).toBe('Loading…')
    await act(async () => pending.resolve(due))
    expect(dialog().getByRole<HTMLButtonElement>('button', { name: 'Archive' }).disabled).toBe(
      false,
    )
  })

  it('archives, reports the result and reloads the view', async () => {
    const running = deferred<typeof result>()
    const { user, onArchived, onClose } = setup()
    await dialog().findByText(/34,120 entries/)
    vi.mocked(archiveOldEntries).mockReturnValue(running.promise)
    await user.click(dialog().getByRole('button', { name: 'Archive' }))
    expect(archiveOldEntries).toHaveBeenCalledOnce()
    // Neither a second run nor cancelling while it runs.
    expect(dialog().getByRole<HTMLButtonElement>('button', { name: 'Archive' }).disabled).toBe(true)
    expect(dialog().getByRole<HTMLButtonElement>('button', { name: 'Cancel' }).disabled).toBe(true)
    await user.keyboard('{Escape}')
    expect(onClose).not.toHaveBeenCalled()
    await act(async () => running.resolve(result))
    expect(onArchived).toHaveBeenCalledExactlyOnceWith(result)
    expect(archiveOldEntries).toHaveBeenCalledOnce()
  })

  it('close_button_is_ignored_while_archiving', async () => {
    const running = deferred<typeof result>()
    const { user, onClose } = setup()
    await dialog().findByText(/34,120 entries/)
    vi.mocked(archiveOldEntries).mockReturnValue(running.promise)
    await user.click(dialog().getByRole('button', { name: 'Archive' }))
    await user.click(dialog().getByRole('button', { name: 'Close dialog' }))
    expect(onClose).not.toHaveBeenCalled()
    await act(async () => running.resolve(result))
  })

  it('shows a refusal in the error area and keeps the dialog open', async () => {
    const { user, onArchived, onFailed, onClose } = setup()
    await dialog().findByText(/34,120 entries/)
    vi.mocked(archiveOldEntries).mockRejectedValue({
      kind: 'io',
      message: 'raw English',
      localized: {
        code: 'archiveOverlap',
        path: '/logs/archive/2026/timelog_2026-09.txt',
        value: '2026-09-30 10:00 / 2026-09-01 08:00',
        detail: null,
        field: null,
      },
    })
    await user.click(dialog().getByRole('button', { name: 'Archive' }))
    const alert = await dialog().findByRole('alert')
    expect(alert.className).toContain('banner-error')
    expect(alert.textContent).toMatch(/^Nothing was archived\. The archive file \/logs\/archive/)
    expect(onFailed).toHaveBeenCalledOnce()
    expect(onArchived).not.toHaveBeenCalled()
    expect(onClose).not.toHaveBeenCalled()
    // Archive can be tried again, and Cancel closes.
    expect(dialog().getByRole<HTMLButtonElement>('button', { name: 'Archive' }).disabled).toBe(
      false,
    )
    await user.click(dialog().getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('shows why the preview cannot be had and cannot archive', async () => {
    vi.mocked(getArchivePreview).mockRejectedValue({
      kind: 'io',
      message: 'off',
      localized: {
        code: 'archiveDisabled',
        path: null,
        value: null,
        detail: null,
        field: null,
      },
    })
    render(<ArchiveDialog onClose={vi.fn()} onArchived={vi.fn()} onFailed={vi.fn()} />)
    expect((await dialog().findByRole('alert')).textContent).toBe(
      'Archiving is turned off in the settings.',
    )
    expect(dialog().getByRole<HTMLButtonElement>('button', { name: 'Archive' }).disabled).toBe(true)
  })

  it('closes with Cancel without archiving', async () => {
    const { user, onClose, onArchived } = setup()
    await dialog().findByText(/34,120 entries/)
    await user.click(dialog().getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalledOnce()
    expect(archiveOldEntries).not.toHaveBeenCalled()
    expect(onArchived).not.toHaveBeenCalled()
  })

  it('closes with Escape', async () => {
    const { user, onClose } = setup()
    await dialog().findByText(/34,120 entries/)
    await user.keyboard('{Escape}')
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('speaks German with the number format of the language', async () => {
    setup(due, 'de')
    const body = dialog('Alte Einträge archivieren')
    expect(await body.findByText(/Januar 2017 bis September 2026/)).toBeTruthy()
    expect(body.getByText(/34\.120 Einträge/)).toBeTruthy()
    expect(body.getByText(/Schließe timelog\.txt zuerst im Editor und in gtimelog/)).toBeTruthy()
    expect(body.getByRole('button', { name: 'Archivieren' })).toBeTruthy()
    expect(body.getByRole('button', { name: 'Abbrechen' })).toBeTruthy()
  })

  it('names the oldest kept month in German', async () => {
    setup(nothingDue, 'de')
    const body = dialog('Alte Einträge archivieren')
    expect(await body.findByText(/Oktober 2026/)).toBeTruthy()
    expect(body.getByText(/Nichts zu archivieren/)).toBeTruthy()
  })
})
