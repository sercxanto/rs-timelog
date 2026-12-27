/// <reference types="node" />
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, expect, it, vi } from 'vitest'
import { open } from '@tauri-apps/plugin-dialog'
import {
  getDesktopPlatform,
  setAutostart,
  getAutostartStatus,
  getPreferences,
  reloadPreferences,
  savePreferences,
} from '../api'
import type { AutostartStatus } from '../bindings/AutostartStatus'
import type { AutostartChange } from '../bindings/AutostartChange'
import { commandError, deferred, preferences } from '../testData'
import { readFileSync } from 'node:fs'
import { SettingsDialog } from './SettingsDialog'

vi.mock('../api')
vi.mock('@tauri-apps/plugin-dialog')

beforeEach(() => {
  vi.mocked(getAutostartStatus).mockResolvedValue({ kind: 'disabled' })
  vi.mocked(getPreferences).mockResolvedValue(preferences())
  vi.mocked(getDesktopPlatform).mockResolvedValue('linux')
})

async function setup(styles?: string) {
  const user = userEvent.setup()
  const onClose = vi.fn()
  const onApplied = vi.fn()
  const { unmount } = render(
    <>
      {styles && <style>{styles}</style>}
      <SettingsDialog onApplied={onApplied} onClose={onClose} onUnavailable={() => {}} />
    </>,
  )
  const dialog = within(screen.getByRole('dialog', { name: 'Settings' }))
  await dialog.findByRole('spinbutton', { name: 'Work per day (hours)' })
  return { user, dialog, onClose, onApplied, unmount }
}

it('focuses the first field, follows form order and wraps at the dialog edges', async () => {
  const { user, dialog } = await setup(readFileSync('src/styles.css', 'utf8'))
  const hours = dialog.getByRole('spinbutton', { name: 'Work per day (hours)' })
  expect(document.activeElement).toBe(hours)
  await user.tab()
  const office = dialog.getByRole('spinbutton', { name: 'Office hours per day' })
  expect(document.activeElement).toBe(office)
  expect(getComputedStyle(office).outline).toMatch(/^2px solid /)
  await user.tab({ shift: true })
  expect(document.activeElement).toBe(hours)
  // The close button of the dialog header comes before the first field.
  await user.tab({ shift: true })
  expect(document.activeElement).toBe(dialog.getByRole('button', { name: 'Close dialog' }))
  await user.tab({ shift: true })
  expect(document.activeElement).toBe(dialog.getByRole('button', { name: 'Save' }))
  await user.tab()
  expect(document.activeElement).toBe(dialog.getByRole('button', { name: 'Close dialog' }))
  await user.tab()
  expect(document.activeElement).toBe(hours)
})

it.each(['Escape', 'Cancel'])('discards edits with %s', async (action) => {
  const { user, dialog, onClose } = await setup()
  await user.type(dialog.getByRole('textbox', { name: 'Name in reports' }), 'draft')
  if (action === 'Escape') await user.keyboard('{Escape}')
  else await user.click(dialog.getByRole('button', { name: 'Cancel' }))
  expect(onClose).toHaveBeenCalledOnce()
  expect(savePreferences).not.toHaveBeenCalled()
})

it('warns that saving removes unknown settings before any edit', async () => {
  vi.mocked(getPreferences).mockResolvedValue({ ...preferences(), unknownKeys: ['extra'] })
  const { user, dialog } = await setup()
  expect(dialog.getByText('Saving removes these unknown settings: extra')).toBeTruthy()
  await user.click(dialog.getByRole('button', { name: 'Cancel' }))
  expect(savePreferences).not.toHaveBeenCalled()
})

it('keeps the custom path when the picker is cancelled and prevents duplicate actions', async () => {
  vi.mocked(getPreferences).mockResolvedValue(preferences({ logFile: '/logs/custom.log' }))
  const pending = deferred<null>()
  vi.mocked(open).mockReturnValue(pending.promise)
  const { user, dialog, onClose } = await setup()
  const choose = dialog.getByRole('button', { name: 'Choose file…' })
  await user.click(choose)
  fireEvent.click(choose)
  await user.keyboard('{Escape}')
  expect(open).toHaveBeenCalledOnce()
  expect(onClose).not.toHaveBeenCalled()
  expect(dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' }).disabled).toBe(true)
  await act(async () => pending.resolve(null))
  expect(dialog.getByText('/logs/custom.log')).toBeTruthy()
  expect(
    dialog.getByRole<HTMLInputElement>('radio', { name: 'Use a different log file' }).checked,
  ).toBe(true)
})

it('keeps edits on a failed save and allows an explicit retry', async () => {
  const pending = deferred<ReturnType<typeof preferences>>()
  vi.mocked(savePreferences).mockReturnValueOnce(pending.promise).mockResolvedValue(preferences())
  const { user, dialog, onApplied } = await setup()
  const name = dialog.getByRole<HTMLInputElement>('textbox', { name: 'Name in reports' })
  await user.type(name, 'Ada')
  const save = dialog.getByRole('button', { name: 'Save' })
  await user.click(save)
  fireEvent.click(save)
  expect(savePreferences).toHaveBeenCalledOnce()
  await act(async () => pending.reject(new Error('disk busy')))
  expect(dialog.getByRole('alert').textContent).toContain('disk busy')
  expect(name.value).toBe('Ada')
  await user.click(save)
  expect(savePreferences).toHaveBeenLastCalledWith(1, expect.objectContaining({ name: 'Ada' }))
  expect(onApplied).toHaveBeenCalledExactlyOnceWith(preferences(), 'save')
})

it('keeps a conflicting draft through failed reload', async () => {
  vi.mocked(getPreferences).mockResolvedValue(preferences({ archive: true }))
  vi.mocked(savePreferences).mockRejectedValue(commandError('preferenceConflict', {}, 'conflict'))
  vi.mocked(reloadPreferences)
    .mockRejectedValueOnce(new Error('offline'))
    .mockResolvedValue(preferences({ name: 'On disk' }))
  const { user, dialog } = await setup()
  const name = dialog.getByRole<HTMLInputElement>('textbox', { name: 'Name in reports' })
  const months = dialog.getByRole<HTMLInputElement>('spinbutton', { name: 'Months to keep' })
  const save = dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' })
  const reload = dialog.getByRole('button', { name: 'Reload settings' })
  await user.type(name, 'My draft')
  await user.clear(months)
  await user.type(months, '5')
  function expectBlockedDraft() {
    expect(dialog.queryByRole('table')).toBeNull()
    expect(
      dialog.getByText('Reload settings to discard this draft and open the current file.'),
    ).toBeTruthy()
    expect([name.value, months.value, save.disabled]).toEqual(['My draft', '5', true])
  }
  await user.click(save)
  expect(
    await dialog.findByText('Settings have changed. Reload settings before saving.'),
  ).toBeTruthy()
  expectBlockedDraft()
  await user.click(reload)
  expect(dialog.getByRole('alert').textContent).toContain('offline')
  expectBlockedDraft()
  await user.click(reload)
  expect(name.value).toBe('On disk')
  expect(save.disabled).toBe(false)
})

it('applies a reload even if platform lookup fails', async () => {
  vi.mocked(getDesktopPlatform).mockRejectedValue(new Error('no platform'))
  vi.mocked(getPreferences).mockRejectedValueOnce(new Error('offline'))
  const applied = { ...preferences({ name: 'Reloaded' }), revision: 2 }
  vi.mocked(reloadPreferences).mockResolvedValue(applied)
  const onApplied = vi.fn()
  const user = userEvent.setup()
  render(<SettingsDialog onApplied={onApplied} onClose={() => {}} onUnavailable={() => {}} />)
  await screen.findByRole('alert')
  await user.click(screen.getByRole('button', { name: 'Reload settings' }))
  expect(onApplied).toHaveBeenCalledExactlyOnceWith(applied, 'reload')
  expect(screen.getByDisplayValue('Reloaded')).toBeTruthy()
})

it('remembers the last picked path', async () => {
  vi.mocked(open).mockResolvedValueOnce('/logs/b.txt').mockResolvedValueOnce(null)
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  const custom = dialog.getByRole('radio', { name: 'Use a different log file' })
  const choose = dialog.getByRole('button', { name: 'Choose file…' })
  const save = dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' })
  await user.click(custom)
  expect(save.disabled).toBe(true)
  await user.click(choose)
  await user.click(dialog.getByRole('radio', { name: /Use default log file/ }))
  await user.click(custom)
  await user.click(choose)
  await user.click(save)
  expect(savePreferences).toHaveBeenCalledWith(
    1,
    expect.objectContaining({ logFile: '/logs/b.txt' }),
  )
})

it('explains the Dock convention and preserves the existing tray setting on macOS', async () => {
  vi.mocked(getDesktopPlatform).mockResolvedValue('macos')
  vi.mocked(getPreferences).mockResolvedValue(preferences({ closeToTray: true }))
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  expect(await dialog.findByText(/available in the Dock/)).toBeTruthy()
  expect(dialog.queryByRole('checkbox', { name: /system tray/ })).toBeNull()
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(savePreferences).toHaveBeenCalledWith(1, expect.objectContaining({ closeToTray: true }))
})

it('can reset an unsupported language value to the system preference', async () => {
  vi.mocked(getPreferences).mockResolvedValue({
    ...preferences({ language: 'system' }),
    unsupportedLanguage: 'system',
  })
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  const language = dialog.getByRole<HTMLSelectElement>('combobox', { name: 'Language' })
  expect(language.selectedOptions[0].disabled).toBe(true)
  expect(dialog.getByRole('status').textContent).toContain('unsupported language')
  await user.selectOptions(language, dialog.getByRole('option', { name: 'System language' }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(savePreferences).toHaveBeenCalledWith(1, expect.objectContaining({ language: null }))
})

it('preserves an empty legacy language until the user chooses a supported option', async () => {
  vi.mocked(getPreferences).mockResolvedValue({
    ...preferences({ language: '' }),
    unsupportedLanguage: '',
  })
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  const language = dialog.getByRole<HTMLSelectElement>('combobox', { name: 'Language' })
  expect(language.selectedOptions[0].disabled).toBe(true)
  expect(dialog.getByRole('status').textContent).toContain('unsupported language')
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(savePreferences).toHaveBeenCalledWith(1, expect.objectContaining({ language: '' }))
})

const startup = { name: 'Start rs-timelog when I log in' }

async function readyStartup() {
  const box = screen.getByRole<HTMLInputElement>('checkbox', startup)
  await waitFor(() => expect(box.disabled).toBe(false))
  return box
}

const readError = {
  code: 'autostartStatusRead',
  path: null,
  value: null,
  detail: null,
  field: null,
} as const
const writeError = { ...readError, code: 'autostartChange' } as const

it.each([true, false])(
  'uses the opposite system state with obsolete autostart = %s',
  async (legacy) => {
    vi.mocked(getPreferences).mockResolvedValue({ ...preferences(), unknownKeys: ['autostart'] })
    vi.mocked(getAutostartStatus).mockResolvedValue({ kind: legacy ? 'disabled' : 'enabled' })
    const { user, dialog } = await setup()
    expect(dialog.getByText('Saving removes these unknown settings: autostart')).toBeTruthy()
    expect((await readyStartup()).checked).toBe(!legacy)
    await user.click(dialog.getByRole('button', { name: 'Cancel' }))
    expect(savePreferences).not.toHaveBeenCalled()
    expect(setAutostart).not.toHaveBeenCalled()
  },
)

it.each([true, false])(
  'keeps preferences usable while loading and on unknown status (lost = %s)',
  async (lost) => {
    const pending = deferred<AutostartStatus>()
    vi.mocked(getAutostartStatus).mockReturnValueOnce(pending.promise)
    const { dialog } = await setup()
    const box = dialog.getByRole<HTMLInputElement>('checkbox', startup)
    const save = dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' })
    expect(box.disabled).toBe(true)
    expect(save.disabled).toBe(false)
    await act(async () =>
      lost
        ? pending.reject(new Error('lost'))
        : pending.resolve({ kind: 'unavailable', message: readError }),
    )
    expect(dialog.getByText(/Unknown/)).toBeTruthy()
    expect(dialog.getByText(/System login startup could not be checked/)).toBeTruthy()
    expect(box.disabled).toBe(true)
    expect(save.disabled).toBe(false)
  },
)

it('changes startup immediately by keyboard and preserves an invalid draft until Cancel', async () => {
  const pending = deferred<AutostartChange>()
  vi.mocked(setAutostart).mockReturnValueOnce(pending.promise)
  const { user, dialog, onClose } = await setup()
  const name = dialog.getByRole<HTMLInputElement>('textbox', { name: 'Name in reports' })
  await user.type(name, 'draft')
  const hours = dialog.getByRole<HTMLInputElement>('spinbutton', { name: 'Work per day (hours)' })
  await user.clear(hours)
  const box = await readyStartup()
  expect(
    dialog.getByText('Changes take effect immediately, even if you select Cancel.'),
  ).toBeTruthy()
  box.focus()
  await user.keyboard(' ')
  expect(setAutostart).toHaveBeenCalledExactlyOnceWith(true)
  expect(box.disabled).toBe(true)
  expect(box.checked).toBe(false)
  await act(async () => pending.resolve({ status: { kind: 'enabled' }, error: null }))
  expect(box.checked).toBe(true)
  expect(name.value).toBe('draft')
  expect(hours.value).toBe('')
  await user.click(dialog.getByRole('button', { name: 'Cancel' }))
  expect(onClose).toHaveBeenCalledOnce()
  expect(savePreferences).not.toHaveBeenCalled()
})

it('shows the changed registration even on failure and permits a retry', async () => {
  vi.mocked(setAutostart)
    .mockResolvedValueOnce({ status: { kind: 'enabled' }, error: writeError })
    .mockResolvedValueOnce({ status: { kind: 'disabled' }, error: null })
  const { user, dialog } = await setup()
  const box = await readyStartup()
  await user.click(box)
  expect(box.checked).toBe(true)
  expect(box.disabled).toBe(false)
  expect(dialog.getByText(/System login startup could not be changed/)).toBeTruthy()
  await user.click(box)
  expect(setAutostart).toHaveBeenLastCalledWith(false)
  expect(box.checked).toBe(false)
  expect(dialog.queryByText(/could not be changed/)).toBeNull()
})

it.each([true, false])(
  'disables startup on failed readback or lost change response (lost = %s)',
  async (lost) => {
    if (lost) vi.mocked(setAutostart).mockRejectedValueOnce(new Error('lost'))
    else
      vi.mocked(setAutostart).mockResolvedValueOnce({
        status: { kind: 'unavailable', message: readError },
        error: writeError,
      })
    const { user, dialog } = await setup()
    const box = await readyStartup()
    await user.click(box)
    expect(box.disabled).toBe(true)
    expect(dialog.getByText(/Unknown/)).toBeTruthy()
    expect(dialog.getByText(/could not be checked/)).toBeTruthy()
    if (!lost) expect(dialog.getByText(/could not be changed/)).toBeTruthy()
  },
)

it('ignores a late result after closing and reopening during a write', async () => {
  const pending = deferred<AutostartChange>()
  vi.mocked(setAutostart).mockReturnValueOnce(pending.promise)
  const first = await setup()
  await first.user.click(await readyStartup())
  expect(setAutostart).toHaveBeenCalledExactlyOnceWith(true)
  await first.user.click(first.dialog.getByRole('button', { name: 'Cancel' }))
  expect(first.onClose).toHaveBeenCalledOnce()
  first.unmount()
  await setup()
  const box = await readyStartup()
  expect(getAutostartStatus).toHaveBeenCalledTimes(2)
  await act(async () => pending.resolve({ status: { kind: 'enabled' }, error: null }))
  expect(box.checked).toBe(false)
  expect(box.disabled).toBe(false)
})

/** How saving refuses the file at `path` as unrelated to a time log. */
function unrelated(path: string) {
  return commandError('unrelatedLogFile', { path })
}

it('asks before saving an unrelated log file', async () => {
  vi.mocked(open).mockResolvedValue('/home/u/shopping.txt')
  vi.mocked(savePreferences)
    .mockRejectedValueOnce(unrelated('/home/u/shopping.txt'))
    .mockResolvedValue(preferences())
  const { user, dialog, onApplied } = await setup()
  await user.click(dialog.getByRole('button', { name: 'Choose file…' }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(dialog.getByRole('alert').textContent).toContain(
    '/home/u/shopping.txt contains no time log entries. New entries would be appended to it.',
  )
  expect(onApplied).not.toHaveBeenCalled()

  await user.click(dialog.getByRole('button', { name: 'Use anyway' }))
  expect(savePreferences).toHaveBeenLastCalledWith(
    1,
    expect.objectContaining({ logFile: '/home/u/shopping.txt' }),
    true,
  )
  expect(setAutostart).not.toHaveBeenCalled()
  expect(onApplied).toHaveBeenCalledExactlyOnceWith(preferences(), 'save')
})

it.each([
  ['Work per day (hours)', 'hours'],
  ['Office hours per day', 'officeHours'],
])('validates %s before confirming an unrelated file', async (label, key) => {
  vi.mocked(open).mockResolvedValue('/home/u/shopping.txt')
  vi.mocked(savePreferences)
    .mockRejectedValueOnce(unrelated('/home/u/shopping.txt'))
    .mockResolvedValue(preferences())
  const { user, dialog, onApplied } = await setup()
  await user.click(dialog.getByRole('button', { name: 'Choose file…' }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))

  const field = dialog.getByRole('spinbutton', { name: label })
  const confirm = dialog.getByRole('button', { name: 'Use anyway' })
  await user.clear(field)
  await user.click(confirm)
  expect(savePreferences).toHaveBeenCalledTimes(1)
  expect(onApplied).not.toHaveBeenCalled()

  await user.type(field, '0')
  await user.click(confirm)
  expect(savePreferences).toHaveBeenCalledTimes(2)
  expect(savePreferences).toHaveBeenLastCalledWith(
    1,
    expect.objectContaining({ logFile: '/home/u/shopping.txt', [key]: 0 }),
    true,
  )
})

it('editing the log file clears the unrelated notice', async () => {
  vi.mocked(open).mockResolvedValue('/home/u/shopping.txt')
  vi.mocked(savePreferences).mockRejectedValueOnce(unrelated('/home/u/shopping.txt'))
  const { user, dialog } = await setup()
  await user.click(dialog.getByRole('button', { name: 'Choose file…' }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(dialog.getByRole('button', { name: 'Use anyway' })).toBeTruthy()

  await user.click(
    dialog.getByRole('radio', { name: 'Use default log file: /default/timelog.txt' }),
  )
  expect(dialog.queryByRole('alert')).toBeNull()
  expect(dialog.queryByRole('button', { name: 'Use anyway' })).toBeNull()
})

it('the picker prefers text files', async () => {
  vi.mocked(open).mockResolvedValue(null)
  const { user, dialog } = await setup()
  await user.click(dialog.getByRole('button', { name: 'Choose file…' }))
  expect(open).toHaveBeenCalledExactlyOnceWith({
    title: 'Choose log file',
    multiple: false,
    directory: false,
    filters: [
      { name: 'Text files', extensions: ['txt'] },
      { name: 'All files', extensions: ['*'] },
    ],
  })
})

const archiveCheckbox = 'Archive old entries'

it('shows months and folder only while archiving is ticked', async () => {
  const { user, dialog } = await setup()
  const tick = dialog.getByRole<HTMLInputElement>('checkbox', { name: archiveCheckbox })
  expect(tick.checked).toBe(false)
  expect(dialog.queryByRole('spinbutton', { name: 'Months to keep' })).toBeNull()
  expect(dialog.queryByText('Default folder: /logs/archive')).toBeNull()
  expect(dialog.queryByRole('button', { name: 'Choose folder…' })).toBeNull()

  await user.click(tick)
  expect(dialog.getByRole<HTMLInputElement>('spinbutton', { name: 'Months to keep' }).value).toBe(
    '2',
  )
  expect(dialog.getByText('Default folder: /logs/archive')).toBeTruthy()
  expect(dialog.getByRole('button', { name: 'Choose folder…' })).toBeTruthy()

  await user.click(tick)
  expect(dialog.queryByRole('spinbutton', { name: 'Months to keep' })).toBeNull()
})

it('saves archive, folder and months', async () => {
  vi.mocked(open).mockResolvedValue('/x/archive')
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog, onApplied } = await setup()
  await user.click(dialog.getByRole('checkbox', { name: archiveCheckbox }))
  const months = dialog.getByRole('spinbutton', { name: 'Months to keep' })
  await user.clear(months)
  await user.type(months, '3')
  await user.click(dialog.getByRole('button', { name: 'Choose folder…' }))
  expect(open).toHaveBeenCalledExactlyOnceWith({
    title: 'Choose archive folder',
    multiple: false,
    directory: true,
  })
  expect(dialog.getByText('/x/archive')).toBeTruthy()
  expect(dialog.queryByText('Default folder: /logs/archive')).toBeNull()
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(savePreferences).toHaveBeenCalledExactlyOnceWith(
    1,
    expect.objectContaining({ archive: true, archiveMonths: 3, archiveFolder: '/x/archive' }),
  )
  expect(onApplied).toHaveBeenCalledExactlyOnceWith(preferences(), 'save')
})

it.each(['0', '100', '', '1.5', '-1'])(
  'blocks saving with months outside 1 to 99 (%j)',
  async (value) => {
    const { user, dialog } = await setup()
    await user.click(dialog.getByRole('checkbox', { name: archiveCheckbox }))
    const months = dialog.getByRole('spinbutton', { name: 'Months to keep' })
    const save = dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' })
    expect(save.disabled).toBe(false)
    await user.clear(months)
    if (value) await user.type(months, value)
    expect(save.disabled).toBe(true)
    await user.clear(months)
    await user.type(months, '99')
    expect(save.disabled).toBe(false)
  },
)

it('ignores invalid months once archiving is unticked and keeps the saved value', async () => {
  vi.mocked(getPreferences).mockResolvedValue(preferences({ archive: true, archiveMonths: 5 }))
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  await user.clear(dialog.getByRole('spinbutton', { name: 'Months to keep' }))
  const save = dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' })
  expect(save.disabled).toBe(true)
  await user.click(dialog.getByRole('checkbox', { name: archiveCheckbox }))
  expect(save.disabled).toBe(false)
  await user.click(save)
  expect(savePreferences).toHaveBeenCalledExactlyOnceWith(
    1,
    expect.objectContaining({ archive: false, archiveMonths: 5 }),
  )
})

it('shows the chosen archive folder instead of the default and keeps settings when unticked', async () => {
  vi.mocked(getPreferences).mockResolvedValue(
    preferences({ archive: true, archiveFolder: '/a/old', archiveMonths: 5 }),
  )
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  expect(dialog.getByText('/a/old')).toBeTruthy()
  expect(dialog.queryByText(/Default folder/)).toBeNull()
  expect(dialog.getByRole<HTMLInputElement>('spinbutton', { name: 'Months to keep' }).value).toBe(
    '5',
  )
  await user.click(dialog.getByRole('checkbox', { name: archiveCheckbox }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(savePreferences).toHaveBeenCalledExactlyOnceWith(
    1,
    expect.objectContaining({ archive: false, archiveFolder: '/a/old', archiveMonths: 5 }),
  )
})

it('goes back to the default archive folder', async () => {
  vi.mocked(getPreferences).mockResolvedValue(
    preferences({ archive: true, archiveFolder: '/a/old' }),
  )
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  await user.click(dialog.getByRole('button', { name: 'Use default folder' }))
  expect(dialog.getByText('Default folder: /logs/archive')).toBeTruthy()
  expect(dialog.queryByText('/a/old')).toBeNull()
  expect(dialog.queryByRole('button', { name: 'Use default folder' })).toBeNull()
  expect(document.activeElement).toBe(dialog.getByRole('button', { name: 'Choose folder…' }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(savePreferences).toHaveBeenCalledWith(1, expect.objectContaining({ archiveFolder: null }))
})

it('does not offer the way back while the default folder is in use', async () => {
  vi.mocked(getPreferences).mockResolvedValue(preferences({ archive: true }))
  const { dialog } = await setup()
  expect(dialog.queryByRole('button', { name: 'Use default folder' })).toBeNull()
})

it('changes nothing when the archive folder dialog is cancelled', async () => {
  vi.mocked(getPreferences).mockResolvedValue(
    preferences({ archive: true, archiveFolder: '/a/old' }),
  )
  vi.mocked(open).mockResolvedValue(null)
  vi.mocked(savePreferences).mockResolvedValue(preferences())
  const { user, dialog } = await setup()
  await user.click(dialog.getByRole('button', { name: 'Choose folder…' }))
  expect(dialog.getByText('/a/old')).toBeTruthy()
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(savePreferences).toHaveBeenCalledWith(
    1,
    expect.objectContaining({ archiveFolder: '/a/old' }),
  )
})
