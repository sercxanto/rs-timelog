import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { open } from '@tauri-apps/plugin-dialog'
import { describe, expect, it, vi } from 'vitest'
import { completeFirstStart } from '../api'
import type { FirstStartInfo } from '../bindings/FirstStartInfo'
import { commandError, deferred, firstStartInfo } from '../testData'
import { FirstStart } from './FirstStart'

vi.mock('../api')
vi.mock('@tauri-apps/plugin-dialog')

const OLD = '/home/u/.gtimelog/timelog.txt'
const XDG = '/home/u/.local/share/gtimelog/timelog.txt'

/** Renders the dialog showing `info`. */
function setup(info: Partial<FirstStartInfo> = {}) {
  vi.mocked(completeFirstStart).mockResolvedValue(undefined)
  const onDone = vi.fn<() => void>()
  const user = userEvent.setup()
  render(<FirstStart info={firstStartInfo(info)} onDone={onDone} />)
  return { user, onDone }
}

/** The labels of the choices, with the chosen one marked. */
function choices() {
  return screen
    .queryAllByRole<HTMLInputElement>('radio')
    .map((radio) => (radio.checked ? '* ' : '') + radio.labels?.[0].textContent)
}

/** How the first start refuses the file at `path` as unrelated to a time log. */
function unrelated(path: string) {
  return {
    kind: 'failed',
    message: { code: 'unrelatedLogFile', path, value: null, detail: null, field: null },
  }
}

const continueButton = () => screen.getByRole<HTMLButtonElement>('button', { name: 'Continue' })
const chooseButton = () =>
  screen.getByRole<HTMLButtonElement>('button', { name: 'Choose other file…' })

describe('FirstStart', () => {
  it('preselects_the_first_candidate_and_continues_with_it', async () => {
    const { user, onDone } = setup({
      candidates: [OLD, XDG],
      defaultNewPath: '/new/timelog.txt',
    })
    expect(choices()).toEqual([`* Use ${OLD}`, `Use ${XDG}`, 'Create new file at /new/timelog.txt'])
    expect(completeFirstStart).not.toHaveBeenCalled()
    await user.click(continueButton())
    expect(completeFirstStart).toHaveBeenCalledExactlyOnceWith({ kind: 'useExisting', path: OLD })
    expect(onDone).toHaveBeenCalledOnce()
  })

  it('continues_with_another_candidate_if_chosen', async () => {
    const { user } = setup({ candidates: [OLD, XDG] })
    await user.click(screen.getByRole('radio', { name: `Use ${XDG}` }))
    await user.click(continueButton())
    expect(completeFirstStart).toHaveBeenCalledExactlyOnceWith({ kind: 'useExisting', path: XDG })
  })

  it('preselects_a_new_file_without_candidates', async () => {
    const { user } = setup()
    expect(choices()).toEqual([`* Create new file at ${XDG}`])
    await user.click(continueButton())
    expect(completeFirstStart).toHaveBeenCalledExactlyOnceWith({ kind: 'createNew', path: XDG })
  })

  it('offers_a_new_file_beside_the_candidates', async () => {
    const { user } = setup({ candidates: [OLD] })
    await user.click(screen.getByRole('radio', { name: `Create new file at ${XDG}` }))
    await user.click(continueButton())
    expect(completeFirstStart).toHaveBeenCalledExactlyOnceWith({ kind: 'createNew', path: XDG })
  })

  it('does_not_offer_to_create_a_file_that_is_a_candidate', () => {
    setup({ candidates: [OLD, XDG] })
    expect(choices()).toEqual([`* Use ${OLD}`, `Use ${XDG}`])
  })

  it('continues_with_a_file_picked_in_the_file_dialog', async () => {
    vi.mocked(open).mockResolvedValue('/elsewhere/log.txt')
    const { user } = setup({ candidates: [OLD] })
    await user.click(chooseButton())
    expect(open).toHaveBeenCalledExactlyOnceWith({
      title: 'Choose log file',
      multiple: false,
      directory: false,
      filters: [
        { name: 'Text files', extensions: ['txt'] },
        { name: 'All files', extensions: ['*'] },
      ],
    })
    expect(choices()).toEqual([
      `Use ${OLD}`,
      '* Use /elsewhere/log.txt',
      `Create new file at ${XDG}`,
    ])
    // Picking does not complete the first start yet.
    expect(completeFirstStart).not.toHaveBeenCalled()
    await user.click(continueButton())
    expect(completeFirstStart).toHaveBeenCalledExactlyOnceWith({
      kind: 'useExisting',
      path: '/elsewhere/log.txt',
    })
  })

  it('keeps_a_picked_file_in_the_list_after_choosing_another_entry', async () => {
    vi.mocked(open).mockResolvedValue('/elsewhere/log.txt')
    const { user } = setup({ candidates: [OLD] })
    await user.click(chooseButton())
    await user.click(screen.getByRole('radio', { name: `Use ${OLD}` }))
    await user.click(screen.getByRole('radio', { name: 'Use /elsewhere/log.txt' }))
    await user.click(continueButton())
    expect(completeFirstStart).toHaveBeenCalledExactlyOnceWith({
      kind: 'useExisting',
      path: '/elsewhere/log.txt',
    })
  })

  it('lists_a_picked_candidate_only_once', async () => {
    vi.mocked(open).mockResolvedValue(XDG)
    const { user } = setup({ candidates: [OLD, XDG] })
    await user.click(chooseButton())
    expect(choices()).toEqual([`Use ${OLD}`, `* Use ${XDG}`])
  })

  it('keeps_the_choice_when_the_file_dialog_is_cancelled', async () => {
    vi.mocked(open).mockResolvedValue(null)
    const { user } = setup({ candidates: [OLD] })
    await user.click(chooseButton())
    expect(open).toHaveBeenCalledOnce()
    expect(choices()).toEqual([`* Use ${OLD}`, `Create new file at ${XDG}`])
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('says_why_the_file_dialog_failed', async () => {
    vi.mocked(open).mockRejectedValue('path contains invalid UTF-8 characters')
    const { user } = setup()
    await user.click(chooseButton())
    expect(screen.getByRole('alert').textContent).toBe('path contains invalid UTF-8 characters')
    expect(choices()).toEqual([`* Create new file at ${XDG}`])
  })

  it('stays_with_the_message_when_it_fails_and_can_be_tried_again', async () => {
    const { user, onDone } = setup({ candidates: [OLD] })
    const failure = commandError('firstStartSaveSettings', { path: '/c/settings.toml' })
    vi.mocked(completeFirstStart).mockRejectedValueOnce(failure)
    await user.click(continueButton())
    expect(screen.getByRole('alert').textContent).toBe(
      'Could not save the settings to /c/settings.toml.',
    )
    expect(onDone).not.toHaveBeenCalled()
    expect(choices()).toEqual([`* Use ${OLD}`, `Create new file at ${XDG}`])

    const pending = deferred<void>()
    vi.mocked(completeFirstStart).mockReturnValue(pending.promise)
    await user.click(continueButton())
    // The old message goes as soon as the next attempt starts.
    expect(screen.queryByRole('alert')).toBeNull()
    await act(async () => pending.resolve())
    expect(completeFirstStart).toHaveBeenCalledTimes(2)
    expect(onDone).toHaveBeenCalledOnce()
  })

  it('asks_before_using_an_unrelated_file', async () => {
    const { user, onDone } = setup({ candidates: [OLD] })
    vi.mocked(completeFirstStart).mockRejectedValueOnce(unrelated(OLD))
    await user.click(continueButton())
    expect(screen.getByRole('alert').textContent).toContain(
      `${OLD} contains no time log entries. New entries would be appended to it.`,
    )
    expect(onDone).not.toHaveBeenCalled()

    await user.click(screen.getByRole('button', { name: 'Use anyway' }))
    expect(completeFirstStart).toHaveBeenLastCalledWith({ kind: 'useExisting', path: OLD }, true)
    expect(onDone).toHaveBeenCalledOnce()
  })

  it('changing_the_choice_clears_the_unrelated_notice', async () => {
    const { user } = setup({ candidates: [OLD, XDG] })
    vi.mocked(completeFirstStart).mockRejectedValueOnce(unrelated(OLD))
    await user.click(continueButton())
    expect(screen.getByRole('button', { name: 'Use anyway' })).toBeTruthy()

    await user.click(screen.getByRole('radio', { name: `Use ${XDG}` }))
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Use anyway' })).toBeNull()
  })

  it('does_nothing_else_while_it_is_completing', async () => {
    const pending = deferred<void>()
    const { user, onDone } = setup({ candidates: [OLD] })
    vi.mocked(completeFirstStart).mockReturnValue(pending.promise)
    await user.dblClick(continueButton())
    expect(completeFirstStart).toHaveBeenCalledOnce()
    const radio = screen.getByRole('radio', { name: `Use ${OLD}` })
    for (const control of [radio, chooseButton(), continueButton()]) {
      expect(control.matches(':disabled')).toBe(true)
    }
    await act(async () => pending.resolve())
    expect(onDone).toHaveBeenCalledOnce()
  })

  it.each([
    [
      { importSource: 'gsettings', importedKeys: ['hours', 'virtual-midnight'] },
      'Settings taken from gtimelog (GSettings): hours, virtual-midnight',
    ],
    [
      {
        importSource: 'gtimelogrc',
        importPath: '/home/u/.config/gtimelog/gtimelogrc',
        importedKeys: ['name'],
      },
      'Settings taken from gtimelog (/home/u/.config/gtimelog/gtimelogrc): name',
    ],
    [{ importSource: 'defaults' }, 'No gtimelog settings found – using defaults'],
    [
      { importSource: 'gtimelogrc', importPath: '/c/gtimelogrc' },
      'No settings to take over from gtimelog (/c/gtimelogrc) – using defaults',
    ],
    [
      { importSource: 'gsettings' },
      'No settings to take over from gtimelog (GSettings) – using defaults',
    ],
  ] satisfies [Partial<FirstStartInfo>, string][])(
    'says_where_the_settings_come_from: %o',
    (info, message) => {
      setup(info)
      expect(screen.getByText(message)).toBeTruthy()
    },
  )

  it('shows_the_values_that_will_apply', () => {
    setup({ hours: 7.5, officeHours: 8.25, virtualMidnight: '03:30' })
    expect(
      screen.getByText('Work per day: 7.5 h · Office hours: 8.25 h · A new day starts at 03:30'),
    ).toBeTruthy()
  })
})

it('renders the German first start and uses the same language for the picker title', async () => {
  vi.mocked(open).mockResolvedValue(null)
  const { user } = setup({ language: 'de' })
  expect(screen.getByRole('heading', { name: 'Willkommen bei rs-timelog' })).toBeTruthy()
  expect(document.documentElement.lang).toBe('de')
  await user.click(screen.getByRole('button', { name: 'Andere Datei auswählen…' }))
  expect(open).toHaveBeenCalledExactlyOnceWith({
    title: 'Logdatei auswählen',
    multiple: false,
    directory: false,
    filters: [
      { name: 'Textdateien', extensions: ['txt'] },
      { name: 'Alle Dateien', extensions: ['*'] },
    ],
  })
})
