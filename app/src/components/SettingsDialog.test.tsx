/// <reference types="node" />
import { act, fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, expect, it, vi } from 'vitest'
import { open } from '@tauri-apps/plugin-dialog'
import { getDesktopPlatform, getPreferences, reloadPreferences, savePreferences } from '../api'
import { deferred, preferences } from '../testData'
import { readFileSync } from 'node:fs'
import { SettingsDialog } from './SettingsDialog'

vi.mock('../api')
vi.mock('@tauri-apps/plugin-dialog')

beforeEach(() => {
  vi.mocked(getPreferences).mockResolvedValue(preferences())
  vi.mocked(getDesktopPlatform).mockResolvedValue('linux')
})

async function setup(styles?: string) {
  const user = userEvent.setup()
  const onClose = vi.fn()
  render(
    <>
      {styles && <style>{styles}</style>}
      <SettingsDialog onClose={onClose} />
    </>,
  )
  const dialog = within(screen.getByRole('dialog', { name: 'Settings' }))
  await dialog.findByRole('spinbutton', { name: 'Work per day (hours)' })
  return { user, dialog, onClose }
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
  await user.tab({ shift: true })
  expect(document.activeElement).toBe(dialog.getByRole('button', { name: 'Save' }))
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
  const { user, dialog, onClose } = await setup()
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
  expect(onClose).toHaveBeenCalledOnce()
})

it('marks the loaded value and draft on conflict until the user reloads', async () => {
  vi.mocked(getPreferences).mockResolvedValue(preferences({ name: 'Loaded' }))
  vi.mocked(savePreferences).mockRejectedValue({
    kind: 'conflict',
    failure: { message: 'conflict' },
  })
  vi.mocked(reloadPreferences).mockResolvedValue(preferences({ name: 'On disk' }))
  const { user, dialog } = await setup()
  const name = dialog.getByRole<HTMLInputElement>('textbox', { name: 'Name in reports' })
  await user.clear(name)
  await user.type(name, 'My draft')
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(await dialog.findByText('Loaded settings')).toBeTruthy()
  expect(dialog.getByText('Loaded')).toBeTruthy()
  expect(dialog.getByText('Unsaved changes')).toBeTruthy()
  expect(dialog.getByText('My draft')).toBeTruthy()
  expect(dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' }).disabled).toBe(true)
  await user.click(dialog.getByRole('button', { name: 'Reload settings' }))
  expect(name.value).toBe('On disk')
})

it('shows a damaged file and enables saving after it is repaired and explicitly reloaded', async () => {
  vi.mocked(getPreferences).mockResolvedValue({
    ...preferences(),
    documentError: 'hours at line 2',
  })
  vi.mocked(reloadPreferences).mockResolvedValue(preferences({ hours: 6.5 }))
  const { user, dialog } = await setup()
  expect(dialog.getByRole('alert').textContent).toContain('hours at line 2')
  expect(dialog.getByText('Settings file: /config/settings.toml')).toBeTruthy()
  expect(dialog.getByText('Log file in use: /logs/timelog.txt')).toBeTruthy()
  const save = dialog.getByRole<HTMLButtonElement>('button', { name: 'Save' })
  expect(save.disabled).toBe(true)
  await user.click(dialog.getByRole('button', { name: 'Reload settings' }))
  expect(
    dialog.getByRole<HTMLInputElement>('spinbutton', { name: 'Work per day (hours)' }).value,
  ).toBe('6.5')
  expect(save.disabled).toBe(false)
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

it('shows actual registration and only reconciles an old preference on explicit consent', async () => {
  vi.mocked(getPreferences).mockResolvedValue(preferences({ autostart: true }))
  vi.mocked(savePreferences).mockResolvedValue(preferences({ autostart: true }))
  const { user, dialog } = await setup()
  expect(dialog.getByText('System login startup: Off')).toBeTruthy()
  expect(dialog.getByText('Saved preference: On')).toBeTruthy()
  const save = dialog.getByRole('button', { name: 'Save' })
  const reconcile = dialog.getByRole('checkbox', { name: 'Apply the saved preference on Save' })
  await user.click(save)
  expect(savePreferences).toHaveBeenLastCalledWith(1, expect.objectContaining({ autostart: true }))
  await user.click(reconcile)
  await user.click(save)
  expect(savePreferences).toHaveBeenLastCalledWith(
    1,
    expect.objectContaining({ autostart: true }),
    true,
  )
})

it('displays the rechecked registrations after a failed rollback and keeps the draft', async () => {
  vi.mocked(savePreferences).mockRejectedValue({
    kind: 'autostart',
    failure: {
      message: 'rollback failed',
      status: { kind: 'enabled' },
      saved: false,
      reloadRequired: false,
    },
  })
  const { user, dialog, onClose } = await setup()
  const startup = dialog.getByRole<HTMLInputElement>('checkbox', {
    name: 'Start rs-timelog when I log in',
  })
  await user.click(startup)
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(await dialog.findByText('System login startup: On')).toBeTruthy()
  expect(dialog.getByText('Saved preference: Off')).toBeTruthy()
  expect(dialog.getByRole('alert').textContent).toContain('rollback failed')
  expect(startup.checked).toBe(true)
  expect(onClose).not.toHaveBeenCalled()
})

it('identifies the status as current-account registration on Windows', async () => {
  vi.mocked(getDesktopPlatform).mockResolvedValue('windows')
  const { dialog } = await setup()
  expect(dialog.getByText('Windows account login startup: Off')).toBeTruthy()
})

/** How saving refuses the file at `path` as unrelated to a time log. */
function unrelated(path: string) {
  return {
    kind: 'validation',
    failure: {
      message: `${path} contains no log entries`,
      localized: { code: 'unrelatedLogFile', path, value: null, detail: null, field: null },
    },
  }
}

it('asks before saving an unrelated log file', async () => {
  vi.mocked(open).mockResolvedValue('/home/u/shopping.txt')
  vi.mocked(savePreferences)
    .mockRejectedValueOnce(unrelated('/home/u/shopping.txt'))
    .mockResolvedValue(preferences())
  const { user, dialog, onClose } = await setup()
  await user.click(dialog.getByRole('button', { name: 'Choose file…' }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(dialog.getByRole('alert').textContent).toContain(
    '/home/u/shopping.txt contains no time log entries. New entries would be appended to it.',
  )
  expect(onClose).not.toHaveBeenCalled()

  await user.click(dialog.getByRole('button', { name: 'Use anyway' }))
  expect(savePreferences).toHaveBeenLastCalledWith(
    1,
    expect.objectContaining({ logFile: '/home/u/shopping.txt' }),
    undefined,
    true,
  )
  expect(onClose).toHaveBeenCalledOnce()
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
