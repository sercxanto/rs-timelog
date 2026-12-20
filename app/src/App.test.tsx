import { act, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  addEntry,
  completeFirstStart,
  getDesktopPlatform,
  getLogView,
  getAutostartStatus,
  getPreferences,
  getSuggestions,
  reloadPreferences,
  getFooter,
  getStartupState,
  onLogChanged,
  onMenuAction,
  onWindowFocus,
  openSettingsFile,
  quitApp,
  retrySettings,
} from './api'
import { App, STARTUP_HINT_DELAY_MS } from './App'
import {
  logView,
  deferred,
  firstStartInfo,
  footerView,
  preferences,
  settingsStatus,
} from './testData'
import type { StartupState } from './bindings/StartupState'

vi.mock('./api')

const entryField = () => screen.queryByRole('combobox', { name: 'New entry' })

const recoveryState = {
  kind: 'recovery',
  language: 'en',
  path: '/config/settings.toml',
  error: {
    code: 'settingsInvalidField',
    path: '/config/settings.toml',
    field: 'hours',
    line: 4,
    value: null,
    detail: null,
  },
} as const

describe('App', () => {
  // What the main window listens to.
  beforeEach(() => {
    vi.mocked(getAutostartStatus).mockResolvedValue({ kind: 'disabled' })
    vi.mocked(onMenuAction).mockResolvedValue(() => {})
    vi.mocked(getDesktopPlatform).mockResolvedValue('linux')
    vi.mocked(onLogChanged).mockResolvedValue(() => {})
    vi.mocked(onWindowFocus).mockResolvedValue(() => {})
    vi.mocked(getFooter).mockResolvedValue(footerView())
    vi.mocked(getSuggestions).mockResolvedValue([])
  })

  it('shows_nothing_of_either_window_until_the_state_is_known', () => {
    vi.mocked(getStartupState).mockReturnValue(deferred<StartupState>().promise)
    render(<App />)
    expect(getStartupState).toHaveBeenCalled()
    expect(screen.queryByRole('button')).toBeNull()
    expect(entryField()).toBeNull()
    // Reading the log would use the file chosen before the user has.
    expect(getLogView).not.toHaveBeenCalled()
  })

  it('shows_the_main_window_after_an_earlier_first_start', async () => {
    vi.mocked(getStartupState).mockResolvedValue({ kind: 'ready', settings: settingsStatus() })
    vi.mocked(getLogView).mockResolvedValue(logView())
    render(<App />)
    expect(await screen.findByRole('heading', { name: '2026-11-26' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Continue' })).toBeNull()
  })

  it.each([
    ['en', 'Open settings file', 'Retry', 'Quit', 'The setting “hours” on line 4'],
    [
      'de',
      'Einstellungsdatei öffnen',
      'Erneut laden',
      'Beenden',
      'Ungültiger Wert für „hours“ in Zeile 4',
    ],
  ] as const)(
    'offers settings recovery in %s without reading a log before repair',
    async (language, open, retry, quit, diagnostic) => {
      const recovery = { ...recoveryState, language }
      vi.mocked(getStartupState).mockResolvedValue(recovery)
      vi.mocked(openSettingsFile).mockRejectedValue(new Error('editor unavailable'))
      vi.mocked(quitApp).mockResolvedValue(undefined)
      vi.mocked(retrySettings)
        .mockResolvedValueOnce({ ...recovery, error: { ...recovery.error, field: 'office-hours' } })
        .mockResolvedValueOnce({ kind: 'ready', settings: settingsStatus() })
      vi.mocked(getLogView).mockResolvedValue(logView())

      const user = userEvent.setup()
      render(<App />)
      const openButton = await screen.findByRole('button', { name: open })
      expect(screen.getByText('/config/settings.toml')).toBeTruthy()
      expect(screen.getByText((text) => text.includes(diagnostic))).toBeTruthy()
      expect(document.documentElement.lang).toBe(language)
      expect(getLogView).not.toHaveBeenCalled()

      await user.click(openButton)
      expect(await screen.findByText(/editor unavailable/)).toBeTruthy()
      await user.click(screen.getByRole('button', { name: quit }))
      expect(quitApp).toHaveBeenCalledOnce()
      await user.click(screen.getByRole('button', { name: retry }))
      expect(await screen.findByText(/office-hours/)).toBeTruthy()
      expect(getLogView).not.toHaveBeenCalled()

      await user.click(screen.getByRole('button', { name: retry }))
      expect(await screen.findByRole('heading', { name: '2026-11-26' })).toBeTruthy()
      expect(getLogView).toHaveBeenCalled()
    },
  )

  it.each(['open', 'reload', 'closed dialog'])(
    'keeps an unsent draft through recovery after %s',
    async (discovered) => {
      const current = deferred<StartupState>()
      const recovered = { kind: 'ready', settings: settingsStatus() } as const
      const late = deferred<ReturnType<typeof logView>>()
      const opening = deferred<null>()
      vi.mocked(getStartupState).mockResolvedValueOnce(recovered).mockReturnValue(current.promise)
      vi.mocked(getLogView).mockResolvedValue(logView())
      vi.mocked(retrySettings).mockResolvedValue(recovered)
      if (discovered === 'reload') {
        vi.mocked(getPreferences).mockResolvedValue(preferences())
        vi.mocked(reloadPreferences).mockResolvedValue(null)
      } else {
        vi.mocked(getPreferences).mockReturnValue(opening.promise)
      }

      const user = userEvent.setup()
      render(<App />)
      await screen.findByRole('heading', { name: '2026-11-26' })
      await user.type(entryField()!, 'Review')
      vi.mocked(getLogView).mockReturnValue(late.promise)
      await user.click(screen.getByRole('button', { name: 'Menu' }))
      await user.click(screen.getByRole('menuitem', { name: 'Reload log' }))
      await user.click(screen.getByRole('button', { name: 'Menu' }))
      await user.click(screen.getByRole('menuitem', { name: 'Settings…' }))
      const dialog = within(screen.getByRole('dialog', { name: 'Settings' }))
      if (discovered === 'reload') {
        await user.click(dialog.getByRole('button', { name: 'Reload settings' }))
      } else {
        if (discovered === 'closed dialog') {
          await user.click(dialog.getByRole('button', { name: 'Cancel' }))
        }
        await act(async () => opening.resolve(null))
      }
      expect(entryField()).toBeNull()
      await act(async () => late.resolve(logView({ periodLabel: 'Stale log' })))
      expect(screen.queryByText('Stale log')).toBeNull()

      await act(async () => current.resolve(recoveryState))
      expect(entryField()).toBeNull()
      vi.mocked(getLogView).mockResolvedValue(logView())
      await user.click(await screen.findByRole('button', { name: 'Retry' }))
      const field = await screen.findByRole<HTMLInputElement>('combobox', { name: 'New entry' })
      expect(field.value).toBe('Review')
      expect(addEntry).not.toHaveBeenCalled()
    },
  )

  it('keeps a late warning about a written entry through settings recovery', async () => {
    const ready = { kind: 'ready', settings: settingsStatus() } as const
    const writing = deferred<Awaited<ReturnType<typeof addEntry>>>()
    vi.mocked(getStartupState).mockResolvedValueOnce(ready).mockResolvedValue(recoveryState)
    vi.mocked(getPreferences).mockResolvedValue(preferences())
    vi.mocked(reloadPreferences).mockResolvedValue(null)
    vi.mocked(getLogView).mockResolvedValue(logView())
    vi.mocked(retrySettings).mockResolvedValue(ready)
    vi.mocked(addEntry).mockReturnValue(writing.promise)
    const user = userEvent.setup()
    render(<App />)
    await screen.findByRole('heading', { name: '2026-11-26' })
    await user.type(entryField()!, 'Written{Enter}')
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Written')
    await user.type(entryField()!, 'Next draft')
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    await user.click(screen.getByRole('menuitem', { name: 'Settings…' }))
    await user.click(await screen.findByRole('button', { name: 'Reload settings' }))
    const retry = await screen.findByRole('button', { name: 'Retry' })

    await act(async () =>
      writing.resolve({
        view: null,
        problem: null,
        warnings: [
          {
            code: 'appendWrittenNotSynced',
            path: '/logs/timelog.txt',
            detail: null,
            field: null,
            value: null,
          },
        ],
      }),
    )
    await user.click(retry)
    const field = await screen.findByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    expect(field.value).toBe('Next draft')
    expect(
      screen.getByText(
        'The entry was added to /logs/timelog.txt, but the system could not confirm that it is safely on disk.',
      ),
    ).toBeTruthy()
    expect(addEntry).toHaveBeenCalledOnce()
  })

  it('goes_from_the_first_start_to_the_main_window', async () => {
    vi.mocked(getStartupState).mockResolvedValueOnce({
      kind: 'firstStart',
      info: firstStartInfo(),
    })
    // Asked again once the settings are saved: what they are is known only then.
    vi.mocked(getStartupState).mockResolvedValue({
      kind: 'ready',
      settings: settingsStatus({ logPath: '/chosen/timelog.txt' }),
    })
    vi.mocked(completeFirstStart).mockResolvedValue(undefined)
    vi.mocked(getLogView).mockResolvedValue(
      logView({ logPath: '/chosen/timelog.txt', logFileStatus: 'missing' }),
    )
    const user = userEvent.setup()
    render(<App />)
    const button = await screen.findByRole('button', { name: 'Continue' })
    expect(entryField()).toBeNull()
    expect(getLogView).not.toHaveBeenCalled()

    await user.click(button)

    expect(await screen.findByRole('heading', { name: '2026-11-26' })).toBeTruthy()
    expect(entryField()).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Continue' })).toBeNull()
    expect(getStartupState).toHaveBeenCalledTimes(2)
    expect(screen.getByRole('status').textContent).toContain('/chosen/timelog.txt')
  })

  it.each([
    ['IPC connection failed', 'IPC connection failed'],
    [
      {
        message: 'Could not open the settings file.',
        localized: {
          code: 'firstStartOpenSettings',
          path: '/config/settings.toml',
          detail: null,
          field: null,
          value: null,
        },
      },
      'Die Einstellungsdatei /config/settings.toml konnte nicht geöffnet werden.',
    ],
  ])(
    'reports a startup failure in German after the German first start',
    async (failure, message) => {
      vi.mocked(getStartupState)
        .mockResolvedValueOnce({ kind: 'firstStart', info: firstStartInfo({ language: 'de' }) })
        .mockRejectedValueOnce(failure)
      vi.mocked(completeFirstStart).mockResolvedValue(undefined)
      const user = userEvent.setup()
      render(<App />)
      await user.click(await screen.findByRole('button', { name: 'Weiter' }))
      const alert = await screen.findByRole('alert')
      expect(alert.textContent).toBe(`rs-timelog konnte nicht gestartet werden. ${message}`)
      expect(document.documentElement.lang).toBe('de')
    },
  )

  it('says_why_it_cannot_start', async () => {
    vi.mocked(getStartupState).mockRejectedValue('command get_startup_state not found')
    render(<App />)
    expect((await screen.findByRole('alert')).textContent).toBe(
      'rs-timelog could not start. command get_startup_state not found',
    )
    expect(getLogView).not.toHaveBeenCalled()
  })

  describe('while the startup state is pending', () => {
    const hint = () => screen.queryByRole('status')

    beforeEach(() => {
      vi.useFakeTimers()
    })

    afterEach(() => {
      vi.useRealTimers()
      vi.restoreAllMocks()
    })

    const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

    it('shows_no_hint_before_the_delay', async () => {
      vi.mocked(getStartupState).mockReturnValue(deferred<StartupState>().promise)
      render(<App />)
      await wait(STARTUP_HINT_DELAY_MS - 1)
      expect(hint()).toBeNull()
    })

    it('shows_a_hint_after_the_delay_and_removes_it_with_the_state', async () => {
      const startup = deferred<StartupState>()
      vi.mocked(getStartupState).mockReturnValue(startup.promise)
      vi.mocked(getLogView).mockResolvedValue(logView())
      render(<App />)
      await wait(STARTUP_HINT_DELAY_MS)
      expect(hint()?.textContent).toBe('Looking for gtimelog settings …')

      startup.resolve({ kind: 'ready', settings: settingsStatus() })
      await wait(0)

      expect(hint()).toBeNull()
    })

    it('shows_no_hint_when_the_state_arrives_in_time', async () => {
      const startup = deferred<StartupState>()
      vi.mocked(getStartupState).mockReturnValue(startup.promise)
      vi.mocked(getLogView).mockResolvedValue(logView())
      render(<App />)
      await wait(STARTUP_HINT_DELAY_MS - 1)
      startup.resolve({ kind: 'ready', settings: settingsStatus() })
      await wait(0)
      await wait(STARTUP_HINT_DELAY_MS * 2)
      expect(hint()).toBeNull()
    })

    it('hint_uses_german_for_a_german_system', async () => {
      vi.spyOn(navigator, 'language', 'get').mockReturnValue('de-DE')
      vi.mocked(getStartupState).mockReturnValue(deferred<StartupState>().promise)
      render(<App />)
      await wait(STARTUP_HINT_DELAY_MS)
      expect(hint()?.textContent).toBe('Einstellungen von gtimelog werden gesucht …')
    })

    it('an_error_replaces_the_hint', async () => {
      const startup = deferred<StartupState>()
      vi.mocked(getStartupState).mockReturnValue(startup.promise)
      render(<App />)
      await wait(STARTUP_HINT_DELAY_MS)
      expect(hint()).not.toBeNull()

      startup.reject('no answer')
      await wait(0)

      expect(screen.getByRole('alert').textContent).toBe('rs-timelog could not start. no answer')
      expect(hint()).toBeNull()
    })
  })
})
