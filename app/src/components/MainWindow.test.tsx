import { act, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import {
  addEntry,
  getDayView,
  getFooter,
  getSuggestions,
  onLogChanged,
  onWindowFocus,
  openInEditor,
} from '../api'
import type { DayEntryView } from '../bindings/DayEntryView'
import type { DayView } from '../bindings/DayView'
import type { SettingsStatusView } from '../bindings/SettingsStatusView'
import { dayView, deferred, footerView, settingsStatus } from '../testData'
import { MainWindow } from './MainWindow'

vi.mock('../api')

const sample = dayView({
  entries: [
    { line: 3, time: '08:30', durationMinutes: null, text: 'arrived', kind: 'work' },
    { line: 4, time: '09:15', durationMinutes: 45, text: 'Projekt A: Review', kind: 'work' },
    { line: 5, time: '09:35', durationMinutes: 20, text: 'Kaffee **', kind: 'slack' },
  ],
})

/** The day before that of `sample`. */
const yesterday = dayView({
  date: '2026-11-25',
  prevDate: '2026-11-24',
  nextDate: '2026-11-26',
  isToday: false,
})

/** Stand-ins for the functions which end the listening. */
const stopLogChanged = vi.fn<() => void>()
const stopWindowFocus = vi.fn<() => void>()

/**
 * Renders the window showing `view` and waits until it does. Once listening has
 * started the window reads the day a second time, which the counts of calls of
 * `getDayView` in the tests include.
 */
async function setup(view: DayView = sample, settings: SettingsStatusView = settingsStatus()) {
  vi.mocked(getDayView).mockResolvedValue(view)
  const user = userEvent.setup()
  const { unmount } = render(<MainWindow settings={settings} />)
  await screen.findByRole('heading', { name: view.date })
  return { user, unmount }
}

/** Calls what the window has given to `listen`, as the Rust side would. */
async function trigger(listen: typeof onLogChanged) {
  // The window listens once, however often it is rendered.
  expect(listen).toHaveBeenCalledOnce()
  const [callback] = vi.mocked(listen).mock.calls[0]
  await act(async () => callback())
}

/** The texts of the cells of every row of the entry list. */
function rows() {
  const table = screen.getByRole('table', { name: 'Entries' })
  return within(table)
    .queryAllByRole('row')
    .map((row) =>
      within(row)
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    )
}

describe('MainWindow', () => {
  beforeEach(() => {
    vi.mocked(onLogChanged).mockResolvedValue(stopLogChanged)
    vi.mocked(onWindowFocus).mockResolvedValue(stopWindowFocus)
    vi.mocked(getSuggestions).mockResolvedValue([])
    vi.mocked(getFooter).mockResolvedValue(footerView())
  })

  it('asks for today at the start', async () => {
    await setup()
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('shows the entries with time, duration and text', async () => {
    await setup()
    expect(rows()).toEqual([
      ['08:30', '', 'arrived'],
      ['09:15', '0:45', 'Projekt A: Review'],
      ['09:35', '0:20', 'Kaffee **'],
    ])
  })

  it('shows the footer below', async () => {
    await setup()
    const footer = await screen.findByRole('contentinfo')
    expect(within(footer).getByText('Work: 2:00 (10:30 this week, 5:15 per day)')).toBeTruthy()
    expect(within(footer).getByText('Slacking: 0:20 (0:20 this week, 0:10 per day)')).toBeTruthy()
    expect(within(footer).getByText('Time left: 5:35 (until 17:00)')).toBeTruthy()
    expect(within(footer).getByText('At office: 2:45 (6:15 left)')).toBeTruthy()
    expect(getFooter).toHaveBeenCalledWith('2026-11-26', '')
  })

  it('shows the time since the last entry next to the field', async () => {
    await setup()
    const since = await screen.findByLabelText('Time since the last entry')
    expect(since.textContent).toBe('0:25')
  })

  it('shows no time since the last entry without one', async () => {
    vi.mocked(getFooter).mockResolvedValue(footerView({ sinceLastMinutes: null }))
    await setup()
    await screen.findByRole('contentinfo')
    expect(screen.queryByLabelText('Time since the last entry')).toBeNull()
  })

  it('passes_the_typed_text_to_the_footer', async () => {
    const { user } = await setup()
    await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'x **')
    expect(getFooter).toHaveBeenLastCalledWith('2026-11-26', 'x **')
  })

  it('shows_no_footer_when_it_cannot_be_had', async () => {
    vi.mocked(getFooter).mockRejectedValue({ kind: 'io', message: 'Could not read' })
    await setup()
    expect(screen.queryByRole('contentinfo')).toBeNull()
    // The day view reports read errors, the footer does not.
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('switches_to_the_new_day_when_the_footer_says_so', async () => {
    vi.mocked(getFooter).mockResolvedValue(footerView({ isToday: false }))
    await setup()
    // The view stays the same, so no new footer arrives to ask again.
    await act(async () => {})
    await act(async () => {})
    expect(getDayView).toHaveBeenCalledTimes(3)
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('switches_to_the_new_day_and_shows_it', async () => {
    vi.mocked(getFooter).mockImplementation((date) =>
      Promise.resolve(
        date === '2026-11-26'
          ? footerView({ isToday: false })
          : footerView({ date, day: { workMinutes: 0, slackMinutes: 0 } }),
      ),
    )
    // The old day is read twice (see `setup`), then, as the footer says it is
    // over, the new one.
    vi.mocked(getDayView)
      .mockResolvedValueOnce(sample)
      .mockResolvedValueOnce(sample)
      .mockResolvedValue(
        dayView({ date: '2026-11-27', prevDate: '2026-11-26', nextDate: '2026-11-28' }),
      )
    render(<MainWindow settings={settingsStatus()} />)
    // No click: the window reloads by itself.
    expect(await screen.findByRole('heading', { name: '2026-11-27' })).toBeTruthy()
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('does_not_switch_while_showing_another_day', async () => {
    vi.mocked(getFooter).mockResolvedValue(footerView({ date: '2026-11-25', isToday: false }))
    await setup(yesterday)
    await act(async () => {})
    expect(getDayView).toHaveBeenCalledTimes(2)
  })

  it('shows no banner when all is well', async () => {
    await setup()
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByText(/attention/)).toBeNull()
    expect(screen.queryByText(/Settings file/)).toBeNull()
  })

  it('counts the lines that need attention and lists them on demand', async () => {
    const { user } = await setup(
      dayView({
        diagnostics: [
          // Two findings about one line.
          { line: 1, kind: 'byteOrderMark', text: 'first line' },
          { line: 1, kind: 'invalidUtf8', text: 'first line' },
          { line: 7, kind: 'invalidLine', text: 'no timestamp here' },
        ],
      }),
    )
    const summary = screen.getByText('2 lines need attention')
    const details = summary.closest('details')!
    expect(details.open).toBe(false)
    await user.click(summary)
    expect(details.open).toBe(true)
    const found = within(details)
      .getAllByRole('listitem')
      .map((item) => item.textContent)
    expect(found).toEqual([
      'Line 1 (byte order mark): first line',
      'Line 1 (not valid UTF-8): first line',
      'Line 7 (not an entry): no timestamp here',
    ])
    expect(within(details).getByText(/\/logs\/timelog\.txt/)).toBeTruthy()
  })

  it('speaks of a single line in the singular', async () => {
    await setup(dayView({ diagnostics: [{ line: 2, kind: 'outOfOrder', text: 'older' }] }))
    expect(screen.getByText('1 line needs attention')).toBeTruthy()
    expect(screen.getByRole('listitem', { hidden: true }).textContent).toBe(
      'Line 2 (older than a line above): older',
    )
  })

  /** The texts of the lines of a banner. */
  function lines(banner: HTMLElement) {
    return [...banner.children].map((line) => line.textContent)
  }

  it('warns about an invalid settings file and names the log file in use', async () => {
    await setup(sample, settingsStatus({ error: '/config/settings.toml: expected a number' }))
    expect(lines(screen.getByRole('alert'))).toEqual([
      'Settings file is invalid – using defaults.',
      'Log file in use: /logs/timelog.txt',
      '/config/settings.toml: expected a number',
    ])
  })

  it('says that adding is disabled while the settings leave the log file open', async () => {
    await setup(
      sample,
      settingsStatus({ error: '/config/settings.toml: bad escape', addingDisabled: true }),
    )
    // Above the rest, so that a long error does not push it out of sight.
    expect(lines(screen.getByRole('alert'))).toEqual([
      'Settings file is invalid – using defaults.',
      'Adding entries is disabled, because the settings file does not tell which log file to ' +
        'use. Fix it and restart rs-timelog.',
      'Log file in use: /logs/timelog.txt',
      '/config/settings.toml: bad escape',
    ])
  })

  it('keeps the text of a refused entry', async () => {
    const { user } = await setup(
      sample,
      settingsStatus({ error: '/config/settings.toml: bad escape', addingDisabled: true }),
    )
    const message = 'The entry was not added, because of /config/settings.toml'
    vi.mocked(addEntry).mockRejectedValue({ kind: 'io', message })
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'Mail{Enter}')
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(field.value).toBe('Mail')
    expect(screen.getByText(message).getAttribute('role')).toBe('alert')
  })

  it('says that the first entry will create a missing log file', async () => {
    await setup(dayView({ logFileStatus: 'missing' }))
    expect(screen.getByRole('status').textContent).toBe(
      'The log file does not exist yet: /logs/timelog.txt. The first entry will create it.',
    )
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('says that adding fails without the folder of the log file', async () => {
    await setup(dayView({ logFileStatus: 'folderMissing' }))
    expect(screen.getByRole('status').textContent).toBe(
      'The folder of the log file does not exist: /logs/timelog.txt. Adding entries will fail: ' +
        'rs-timelog does not create the folder.',
    )
  })

  it('does not promise to create a missing log file while adding is disabled', async () => {
    await setup(
      dayView({ logFileStatus: 'missing' }),
      settingsStatus({ error: 'bad', addingDisabled: true }),
    )
    expect(screen.getByRole('status').textContent).toBe(
      'The log file does not exist: /logs/timelog.txt.',
    )
  })

  it('shows the notice about the log file along with the settings warning', async () => {
    await setup(dayView({ logFileStatus: 'missing' }), settingsStatus({ error: 'bad' }))
    expect(screen.getByRole('status').textContent).toMatch(/first entry will create it/)
    expect(screen.getByRole('alert')).toBeTruthy()
  })

  it('removes the notice once the first entry has created the log file', async () => {
    const { user } = await setup(dayView({ logFileStatus: 'missing' }))
    vi.mocked(addEntry).mockResolvedValue({ view: dayView(), problem: null })
    await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'arrived{Enter}')
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('goes to the neighbouring days and back to today', async () => {
    const { user } = await setup()
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    expect(getDayView).toHaveBeenLastCalledWith('2026-11-25')
    await user.click(screen.getByRole('button', { name: 'Next day' }))
    expect(getDayView).toHaveBeenLastCalledWith('2026-11-27')
    await user.click(screen.getByRole('button', { name: 'Today' }))
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
    expect(getDayView).toHaveBeenCalledTimes(5)
  })

  it('shows the day it went to', async () => {
    const { user } = await setup()
    vi.mocked(getDayView).mockResolvedValue(dayView({ date: '2026-11-25', isToday: false }))
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    expect(screen.getByRole('heading').textContent).toBe('2026-11-25')
    expect(rows()).toEqual([])
  })

  it('shows the view returned for a new entry', async () => {
    const { user } = await setup()
    vi.mocked(addEntry).mockResolvedValue({
      view: dayView({
        entries: [{ line: 6, time: '10:00', durationMinutes: 25, text: 'Mail', kind: 'work' }],
      }),
      problem: null,
    })
    await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'Mail{Enter}')
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(rows()).toEqual([['10:00', '0:25', 'Mail']])
  })

  it('says why the log file cannot be shown', async () => {
    vi.mocked(getDayView).mockRejectedValue({
      kind: 'io',
      message: 'Could not read /logs/timelog.txt: denied',
    })
    render(<MainWindow settings={settingsStatus()} />)
    expect((await screen.findByRole('alert')).textContent).toBe(
      'Could not read /logs/timelog.txt: denied',
    )
    // Asking for today again is still possible.
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Today' }).disabled).toBe(false)
  })

  it('shows_the_settings_warning_also_when_the_day_cannot_be_read', async () => {
    vi.mocked(getDayView).mockRejectedValue({
      kind: 'io',
      message: 'Could not read /logs/timelog.txt: denied',
    })
    render(
      <MainWindow
        settings={settingsStatus({
          error: '/config/settings.toml: bad escape',
          addingDisabled: true,
        })}
      />,
    )
    await screen.findByText('Could not read /logs/timelog.txt: denied')
    const warning = screen.getByText('Settings file is invalid – using defaults.')
    expect(warning.closest('[role="alert"]')?.textContent).toContain(
      '/config/settings.toml: bad escape',
    )
    expect(screen.getAllByRole('alert')).toHaveLength(2)
  })

  it('removes_the_text_of_an_entry_that_was_added_but_not_read_again', async () => {
    const { user } = await setup()
    const problem = 'The entry was added, but /logs/timelog.txt could not be read again: denied'
    vi.mocked(addEntry).mockResolvedValue({ view: null, problem })
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'Mail{Enter}')
    expect(field.value).toBe('')
    expect(screen.getByText(problem).getAttribute('role')).toBe('alert')
    // The day shown before stays.
    expect(rows()).toHaveLength(3)
    // The watcher notices the new entry and the day is read again: the problem
    // stays all the same.
    await trigger(onLogChanged)
    expect(screen.getByText(problem).getAttribute('role')).toBe('alert')
    expect(rows()).toHaveLength(3)
    // The next entry removes it.
    vi.mocked(addEntry).mockResolvedValue({ view: sample, problem: null })
    await user.type(field, 'Next{Enter}')
    expect(screen.queryByText(problem)).toBeNull()
  })

  it.each([
    ['refetches_on_log_changed', onLogChanged],
    ['refetches_on_focus', onWindowFocus],
  ])('%s', async (_name, listen) => {
    const { user } = await setup()
    vi.mocked(getDayView).mockResolvedValue(
      dayView({
        entries: [
          { line: 1, time: '11:00', durationMinutes: 30, text: 'from outside', kind: 'work' },
        ],
      }),
    )
    await trigger(listen)
    // Today is followed, also over midnight, so no date is named.
    expect(getDayView).toHaveBeenCalledTimes(3)
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
    expect(rows()).toEqual([['11:00', '0:30', 'from outside']])

    vi.mocked(getDayView).mockResolvedValue(yesterday)
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    await trigger(listen)
    expect(getDayView).toHaveBeenCalledTimes(5)
    expect(getDayView).toHaveBeenLastCalledWith('2026-11-25')
  })

  it('keeps_the_typed_text_and_the_focus_over_a_reload', async () => {
    const { user } = await setup()
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'half typ')
    vi.mocked(getDayView).mockResolvedValue(dayView())
    await trigger(onLogChanged)
    await trigger(onWindowFocus)
    expect(rows()).toEqual([])
    expect(field.value).toBe('half typ')
    expect(document.activeElement).toBe(field)
    expect(field.isConnected).toBe(true)
  })

  it('stops_listening_when_it_goes', async () => {
    const { user, unmount } = await setup()
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    expect(stopLogChanged).not.toHaveBeenCalled()
    expect(stopWindowFocus).not.toHaveBeenCalled()
    await act(async () => unmount())
    expect(stopLogChanged).toHaveBeenCalledOnce()
    expect(stopWindowFocus).toHaveBeenCalledOnce()
  })

  it('stops_listening_when_it_goes_before_the_listening_has_started', async () => {
    const logChanged = deferred<() => void>()
    const windowFocus = deferred<() => void>()
    vi.mocked(onLogChanged).mockReturnValue(logChanged.promise)
    vi.mocked(onWindowFocus).mockReturnValue(windowFocus.promise)
    const { unmount } = await setup()
    await act(async () => unmount())
    expect(stopLogChanged).not.toHaveBeenCalled()
    expect(stopWindowFocus).not.toHaveBeenCalled()
    await act(async () => {
      logChanged.resolve(stopLogChanged)
      windowFocus.resolve(stopWindowFocus)
    })
    expect(stopLogChanged).toHaveBeenCalledOnce()
    expect(stopWindowFocus).toHaveBeenCalledOnce()
  })

  it('focuses_the_entry_field_when_the_window_gets_the_focus', async () => {
    await setup()
    const field = screen.getByRole('combobox', { name: 'New entry' })
    // A button which can take the focus by the keyboard.
    const reload = screen.getByRole('button', { name: 'Reload' })
    reload.focus()
    expect(document.activeElement).toBe(reload)
    await trigger(onWindowFocus)
    expect(document.activeElement).toBe(field)
  })

  it('header_buttons_leave_the_focus_in_the_entry_field', async () => {
    const { user } = await setup()
    const field = screen.getByRole('combobox', { name: 'New entry' })
    vi.mocked(openInEditor).mockResolvedValue(undefined)
    for (const name of ['Previous day', 'Today', 'Reload', 'Open in editor']) {
      await user.click(screen.getByRole('button', { name }))
      expect(document.activeElement, name).toBe(field)
    }
  })

  it('reads_the_day_again_once_listening_has_started', async () => {
    const logChanged = deferred<() => void>()
    const windowFocus = deferred<() => void>()
    vi.mocked(onLogChanged).mockReturnValue(logChanged.promise)
    vi.mocked(onWindowFocus).mockReturnValue(windowFocus.promise)
    await setup()
    // A change between the first reading and the listening would be lost.
    expect(getDayView).toHaveBeenCalledOnce()
    await act(async () => logChanged.resolve(stopLogChanged))
    expect(getDayView).toHaveBeenCalledOnce()
    await act(async () => windowFocus.resolve(stopWindowFocus))
    expect(getDayView).toHaveBeenCalledTimes(2)
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('says_when_changes_cannot_be_noticed', async () => {
    vi.mocked(onLogChanged).mockRejectedValue({ kind: 'io', message: 'no event channel' })
    await setup()
    const alert = await screen.findByRole('alert')
    expect(alert.textContent).toBe(
      'Changes of the log file are not noticed by themselves: no event channel. Use Reload.',
    )
    // The rest keeps working, and the window is read again nevertheless.
    expect(getDayView).toHaveBeenCalledTimes(2)
  })

  it('reads_the_day_shown_again_on_the_reload_button', async () => {
    const { user } = await setup()
    const reload = screen.getByRole('button', { name: 'Reload' })
    await user.click(reload)
    expect(getDayView).toHaveBeenCalledTimes(3)
    expect(getDayView).toHaveBeenLastCalledWith(undefined)

    vi.mocked(getDayView).mockResolvedValue(yesterday)
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    await user.click(reload)
    expect(getDayView).toHaveBeenCalledTimes(5)
    expect(getDayView).toHaveBeenLastCalledWith('2026-11-25')
  })

  it('opens_the_log_file_in_the_editor', async () => {
    const { user } = await setup()
    vi.mocked(openInEditor).mockResolvedValue(undefined)
    expect(openInEditor).not.toHaveBeenCalled()
    await user.click(screen.getByRole('button', { name: 'Open in editor' }))
    expect(openInEditor).toHaveBeenCalledOnce()
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('says_why_the_log_file_cannot_be_opened_until_the_next_attempt', async () => {
    const { user } = await setup()
    const message = 'Log file does not exist: /logs/timelog.txt'
    vi.mocked(openInEditor).mockRejectedValueOnce({ kind: 'io', message })
    const open = screen.getByRole('button', { name: 'Open in editor' })
    await user.click(open)
    expect(screen.getByRole('alert').textContent).toBe(message)
    // The window may get the focus again soon after, which must not hide it.
    // Every reload brings a new view.
    vi.mocked(getDayView).mockResolvedValue(structuredClone(sample))
    await trigger(onWindowFocus)
    expect(getDayView).toHaveBeenCalledTimes(3)
    expect(screen.getByRole('alert').textContent).toBe(message)

    vi.mocked(openInEditor).mockResolvedValue(undefined)
    await user.click(open)
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('removes_the_editor_error_on_the_reload_button', async () => {
    const { user } = await setup()
    vi.mocked(openInEditor).mockRejectedValue({ kind: 'io', message: 'no such file' })
    await user.click(screen.getByRole('button', { name: 'Open in editor' }))
    expect(screen.getByRole('alert')).toBeTruthy()
    await user.click(screen.getByRole('button', { name: 'Reload' }))
    expect(screen.queryByRole('alert')).toBeNull()
    expect(getDayView).toHaveBeenCalledTimes(3)
  })

  describe('scrolling of the entry list', () => {
    const later: DayEntryView = {
      line: 6,
      time: '10:00',
      durationMinutes: 25,
      text: 'Mail',
      kind: 'work',
    }

    /** The window with a long list which the user has scrolled to `100`. */
    async function scrolled() {
      const { user } = await setup()
      const list = screen.getByRole('table', { name: 'Entries' }).parentElement!
      // There is no layout in jsdom.
      Object.defineProperty(list, 'scrollHeight', { value: 500 })
      Object.defineProperty(list, 'scrollTop', { value: 100, writable: true })
      return { user, list }
    }

    /** Reloads the window, which then shows `view`. */
    async function reloadWith(view: DayView) {
      vi.mocked(getDayView).mockResolvedValue(view)
      await act(async () => vi.mocked(onLogChanged).mock.calls[0][0]())
    }

    it('stays_where_it_is_when_nothing_has_changed', async () => {
      const { list } = await scrolled()
      await reloadWith(structuredClone(sample))
      expect(list.scrollTop).toBe(100)
    })

    it('stays_where_it_is_when_only_earlier_entries_have_changed', async () => {
      const { list } = await scrolled()
      const added: DayEntryView = {
        line: 3,
        time: '08:00',
        durationMinutes: null,
        text: 'early',
        kind: 'work',
      }
      // The lines below move down, and the former first entry gets a duration.
      const [first, ...rest] = sample.entries.map((entry) => ({ ...entry, line: entry.line + 1 }))
      await reloadWith({
        ...sample,
        entries: [added, { ...first, durationMinutes: 30 }, ...rest],
      })
      expect(rows()).toHaveLength(4)
      expect(list.scrollTop).toBe(100)
    })

    it.each([
      ['another_entry_at_the_end', [...sample.entries, later]],
      // The same text at the same time, a moment later.
      [
        'the_last_entry_twice',
        [...sample.entries, { ...sample.entries[2], line: 6, durationMinutes: 0 }],
      ],
      ['a_changed_text', [...sample.entries.slice(0, 2), { ...sample.entries[2], text: 'Tee **' }]],
      ['a_changed_time', [...sample.entries.slice(0, 2), { ...sample.entries[2], time: '09:40' }]],
      ['the_last_entry_gone', sample.entries.slice(0, 2)],
    ])('goes_to_the_end_for_%s', async (_name, entries) => {
      const { list } = await scrolled()
      await reloadWith({ ...sample, entries })
      expect(list.scrollTop).toBe(500)
    })

    it('goes_to_the_end_for_another_day', async () => {
      const { user, list } = await scrolled()
      // Even if its last entry looks the same.
      vi.mocked(getDayView).mockResolvedValue({ ...yesterday, entries: sample.entries })
      await user.click(screen.getByRole('button', { name: 'Previous day' }))
      expect(list.scrollTop).toBe(500)
    })
  })
})
