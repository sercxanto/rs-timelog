import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent, { type UserEvent } from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import {
  addEntry,
  archiveOldEntries,
  dismissArchiveInterruption,
  getAppVersion,
  getArchivePreview,
  browseHistory,
  getLogView,
  getDesktopPlatform,
  getReport,
  getAutostartStatus,
  getPreferences,
  savePreferences,
  reloadPreferences,
  getFooter,
  getSuggestions,
  onLogChanged,
  onMenuAction,
  onWindowFocus,
  openArchiveFolder,
  openInEditor,
  quitApp,
} from '../api'
import type { DayEntryView } from '../bindings/DayEntryView'
import type { Preferences } from '../bindings/Preferences'
import type { LogView } from '../bindings/LogView'
import type { LogViewRequest } from '../bindings/LogViewRequest'
import type { SettingsStatusView } from '../bindings/SettingsStatusView'
import {
  commandError,
  chronologicalRows,
  deferred,
  footerView,
  logView,
  preferences,
  settingsStatus,
} from '../testData'
import { useEntryDraft } from '../useEntryDraft'
import { MainWindow } from './MainWindow'

vi.mock('../api')

beforeEach(() => {
  vi.mocked(getAutostartStatus).mockResolvedValue({ kind: 'disabled' })
  vi.mocked(onMenuAction).mockResolvedValue(() => {})
  vi.mocked(getDesktopPlatform).mockResolvedValue('linux')
  vi.mocked(getAppVersion).mockResolvedValue('0.1.0-rc.1')
  vi.mocked(getReport).mockResolvedValue({ text: 'Work report\n', suggestedFileName: 'day.txt' })
})

const sampleEntries: DayEntryView[] = [
  {
    line: 3,
    startTime: '08:30',
    time: '08:30',
    durationMinutes: null,
    text: 'arrived',
    kind: 'work',
  },
  {
    line: 4,
    startTime: '08:30',
    time: '09:15',
    durationMinutes: 45,
    text: 'Projekt A: Review',
    kind: 'work',
  },
  {
    line: 5,
    startTime: '09:15',
    time: '09:35',
    durationMinutes: 20,
    text: 'Kaffee **',
    kind: 'slack',
  },
]
const sample = logView({ entries: sampleEntries })

/** The day before that of `sample`. */
const yesterday = logView({
  anchorDate: '2026-11-25',
  previousDate: '2026-11-24',
  nextDate: '2026-11-26',
  followsToday: false,
})

/** Stand-ins for the functions which end the listening. */
const stopLogChanged = vi.fn<() => void>()
const stopWindowFocus = vi.fn<() => void>()

function TestWindow({ settings }: { settings: SettingsStatusView }) {
  const draft = useEntryDraft()
  return <MainWindow settings={settings} draft={draft} onUnavailable={() => {}} />
}

async function setup(view: LogView = sample, settings: SettingsStatusView = settingsStatus()) {
  vi.mocked(getLogView).mockResolvedValue(view)
  const user = userEvent.setup()
  const { unmount } = render(<TestWindow settings={settings} />)
  await screen.findByRole('heading', { name: view.periodLabel })
  return { user, unmount }
}

/** Calls what the window has given to `listen`, as the Rust side would. */
async function trigger(listen: typeof onLogChanged) {
  // The window listens once, however often it is rendered.
  expect(listen).toHaveBeenCalledOnce()
  const [callback] = vi.mocked(listen).mock.calls[0]
  await act(async () => callback())
}

/** Opens the menu button and chooses the entry `name`, as a user does. */
async function chooseMenu(user: UserEvent, name: string, menu = 'Menu') {
  await user.click(screen.getByRole('button', { name: menu }))
  await user.click(screen.getByRole('menuitem', { name }))
}

async function reloadSettings(user: UserEvent, applied: Preferences): Promise<void> {
  vi.mocked(getPreferences).mockResolvedValue(preferences({ name: 'Before' }))
  vi.mocked(reloadPreferences).mockResolvedValue(applied)
  await chooseMenu(user, 'Settings…')
  const dialog = within(screen.getByRole('dialog'))
  const name = await dialog.findByRole<HTMLInputElement>('textbox', { name: 'Name in reports' })
  await user.click(dialog.getByRole('button', { name: 'Reload settings' }))
  await waitFor(() => {
    expect(name.value).toBe(applied.values.name)
    expect(name.matches(':disabled')).toBe(false)
  })
  await user.keyboard('{Escape}')
  expect(screen.queryByRole('dialog')).toBeNull()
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

  it('chooses_a_period_and_detail_and_clears_search', async () => {
    const { user } = await setup()
    vi.mocked(getLogView).mockImplementation(async ({ period, detail, query }) =>
      logView({
        periodLabel: period === 'week' ? '23–29 November' : '2026-11-26',
        detail: detail ?? 'chronological',
        rows: {
          kind: 'aggregated',
          groups: [{ label: 'Projekt A: Review', kind: 'work', durationMinutes: 45 }],
        },
        totals: { workMinutes: 90, slackMinutes: 0 },
        perDay: { workMinutes: 45, slackMinutes: 0 },
        searchTotals:
          query === 'Review' ? { matchingMinutes: 45, perDayMinutes: 22, weekMinutes: null } : null,
      }),
    )
    await user.selectOptions(screen.getByRole('combobox', { name: 'Period' }), 'week')
    await user.selectOptions(screen.getByRole('combobox', { name: 'View' }), 'grouped')
    const search = screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search' })
    await user.type(search, 'Review')
    expect(screen.getByRole('heading', { name: '23–29 November' })).toBeTruthy()
    expect(rows()).toEqual([['0:45', 'Projekt A: Review']])
    expect(await screen.findByText('Matching time: 0:45 (0:22 per day)')).toBeTruthy()
    expect(screen.getByText('Work: 1:30 (0:45 per day)')).toBeTruthy()
    expect(getLogView).toHaveBeenLastCalledWith({
      date: null,
      period: 'week',
      detail: 'grouped',
      query: 'Review',
      refresh: false,
    })
    const clear = screen.getByRole('button', { name: 'Clear search' })
    await user.tab()
    expect(document.activeElement).toBe(clear)
    await user.keyboard('{Enter}')
    expect(search.value).toBe('')
    expect(screen.queryByText(/Matching time:/)).toBeNull()
  })

  it.each([
    ['ArrowLeft', 'Previous day'],
    ['ArrowRight', 'Next day'],
    ['Home', 'Today'],
  ])('navigates with Alt+%s outside an editable field', async (key, button) => {
    const { user } = await setup()
    screen.getByRole('button', { name: 'Menu' }).focus()
    const callsBefore = vi.mocked(getLogView).mock.calls.length
    await user.keyboard(`{Alt>}{${key}}{/Alt}`)
    expect(vi.mocked(getLogView).mock.calls.length).toBe(callsBefore + 1)
    const keyboardRequest = vi.mocked(getLogView).mock.lastCall
    await user.click(screen.getByRole('button', { name: button }))
    expect(vi.mocked(getLogView).mock.lastCall).toEqual(keyboardRequest)
  })

  it('a_followed_week_advances_at_virtual_midnight', async () => {
    vi.useFakeTimers()
    try {
      let today = '2026-11-29'
      const sunday = logView({
        anchorDate: today,
        periodLabel: '23–29 November',
        previousDate: '2026-11-22',
      })
      const monday = logView({
        anchorDate: '2026-11-30',
        periodLabel: '30 November–6 December',
        previousDate: '2026-11-23',
      })
      const historical = logView({
        anchorDate: '2026-11-23',
        periodLabel: '23–29 November',
        followsToday: false,
      })
      vi.mocked(getFooter).mockImplementation(async (date) =>
        footerView({ date, isToday: date === today }),
      )
      vi.mocked(getLogView).mockImplementation(async ({ date, period }: LogViewRequest) => {
        if (period === 'day') return logView({ anchorDate: today })
        if (date === '2026-11-23') return historical
        return today === '2026-11-29' ? sunday : monday
      })
      await act(async () => {
        render(<TestWindow settings={settingsStatus()} />)
      })
      await act(async () => {
        fireEvent.change(screen.getByRole('combobox', { name: 'Period' }), {
          target: { value: 'week' },
        })
      })
      expect(screen.getByRole('heading').textContent).toBe('23–29 November')
      await act(async () => vi.advanceTimersByTimeAsync(5000))
      expect(screen.getByRole('heading').textContent).toBe('23–29 November')
      today = '2026-11-30'
      await act(async () => vi.advanceTimersByTimeAsync(5000))
      expect(screen.getByRole('heading').textContent).toBe('30 November–6 December')

      await act(async () => {
        fireEvent.click(screen.getByRole('button', { name: 'Previous week' }))
      })
      expect(screen.getByRole('heading').textContent).toBe('23–29 November')
      today = '2026-12-01'
      await act(async () => vi.advanceTimersByTimeAsync(5000))
      expect(screen.getByRole('heading').textContent).toBe('23–29 November')
    } finally {
      vi.useRealTimers()
    }
  })

  it('asks for today at the start', async () => {
    await setup()
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
  })

  it('shows the entries with time, duration and text', async () => {
    await setup()
    expect(rows()).toEqual([
      ['0 h 0 min', '(08:30–08:30)', 'arrived'],
      ['0 h 45 min', '(08:30–09:15)', 'Projekt A: Review'],
      ['0 h 20 min', '(09:15–09:35)', 'Kaffee **'],
    ])
  })

  it.each(['day', 'week', 'month'] as const)(
    'shows original intervals in %s search results',
    async (period) => {
      const { user } = await setup(
        logView({
          entries: [
            {
              line: 2,
              startTime: '23:50',
              time: '00:15',
              durationMinutes: 25,
              text: 'Sketch',
              kind: 'work',
            },
          ],
        }),
      )
      await user.selectOptions(screen.getByRole('combobox', { name: 'Period' }), period)
      await user.type(screen.getByRole('searchbox', { name: 'Search' }), 'Sketch')
      const cells = within(screen.getByText('Sketch').closest('tr')!).getAllByRole('cell')
      expect(cells.map((cell) => cell.textContent)).toEqual([
        '0 h 25 min',
        '(23:50–00:15)',
        'Sketch',
      ])
    },
  )

  it('shows the footer below', async () => {
    await setup()
    const footer = await screen.findByRole('contentinfo')
    expect(
      within(footer).getByText('Work: 2 h 0 min (10 h 30 min this week, 5 h 15 min per day)'),
    ).toBeTruthy()
    expect(
      within(footer).getByText('Slacking: 0 h 20 min (0 h 20 min this week, 0 h 10 min per day)'),
    ).toBeTruthy()
    expect(within(footer).getByText('Time left: 5 h 35 min (until 17:00)')).toBeTruthy()
    expect(within(footer).getByText('At office: 2 h 45 min (6 h 15 min left)')).toBeTruthy()
    expect(getFooter).toHaveBeenCalledWith('2026-11-26', '')
  })

  it('shows the time since the last entry next to the field', async () => {
    await setup()
    const since = await screen.findByLabelText('Time since the last entry')
    expect(since.textContent).toBe('0 h 25 min')
    const footer = screen.getByRole('contentinfo')
    const field = screen.getByRole('combobox', { name: 'New entry' })
    const button = screen.getByRole('button', { name: 'Add' })
    for (const [before, after] of [
      [footer, since],
      [since, field],
      [field, button],
    ]) {
      expect(before.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    }
  })

  it('shows no time since the last entry without one', async () => {
    vi.mocked(getFooter).mockResolvedValue(footerView({ sinceLastMinutes: null }))
    const { user } = await setup(logView({ entries: [] }))
    await screen.findByRole('contentinfo')
    expect(screen.queryByLabelText('Time since the last entry')).toBeNull()
    vi.mocked(addEntry).mockResolvedValue({ warnings: [] })
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'Begin sketch')
    await user.click(screen.getByRole('button', { name: 'Add' }))
    expect(addEntry).toHaveBeenLastCalledWith('Begin sketch')
    expect(field.value).toBe('')
    await user.type(field, 'Review sketch{Enter}')
    expect(addEntry).toHaveBeenLastCalledWith('Review sketch')
    expect(field.value).toBe('')
  })

  it('passes_the_typed_text_to_the_footer', async () => {
    const { user } = await setup()
    await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'x **')
    expect(getFooter).toHaveBeenLastCalledWith('2026-11-26', 'x **')
  })

  it('shows_no_footer_when_it_cannot_be_had', async () => {
    vi.mocked(getFooter).mockRejectedValue(commandError('readLog', { path: '/logs/timelog.txt' }))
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
    expect(getLogView).toHaveBeenCalledTimes(2)
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
  })

  it('switches_to_the_new_day_and_shows_it', async () => {
    vi.mocked(getFooter).mockImplementation((date) =>
      Promise.resolve(
        date === '2026-11-26'
          ? footerView({ isToday: false })
          : footerView({ date, day: { workMinutes: 0, slackMinutes: 0 } }),
      ),
    )
    vi.mocked(getLogView)
      .mockResolvedValueOnce(sample)
      .mockResolvedValue(
        logView({ anchorDate: '2026-11-27', previousDate: '2026-11-26', nextDate: '2026-11-28' }),
      )
    render(<TestWindow settings={settingsStatus()} />)
    // No click: the window reloads by itself.
    expect(await screen.findByRole('heading', { name: '2026-11-27' })).toBeTruthy()
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
  })

  it('does_not_switch_while_showing_another_day', async () => {
    vi.mocked(getFooter).mockResolvedValue(footerView({ date: '2026-11-25', isToday: false }))
    await setup(yesterday)
    await act(async () => {})
    expect(getLogView).toHaveBeenCalledTimes(1)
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
      logView({
        diagnostics: [
          // Two findings about one line.
          { line: 1, kind: 'byteOrderMark', text: 'first line' },
          { line: 1, kind: 'invalidUtf8', text: 'first line' },
          { line: 7, kind: 'invalidLine', text: 'no timestamp here' },
        ],
      }),
    )
    const summary = screen.getByText('2 lines need attention · the file is not entirely UTF-8')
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

  it('warns_about_the_encoding_without_blocking_entries', async () => {
    const { user } = await setup(
      logView({
        diagnostics: [
          { line: 2, kind: 'invalidUtf8', text: 'caf\uFFFD' },
          { line: 5, kind: 'nulCharacter', text: 'a\u0000b' },
        ],
      }),
    )
    const summary = screen.getByText('2 lines need attention · the file is not entirely UTF-8')
    await user.click(summary)
    const details = summary.closest('details')!
    expect(
      within(details).getByText(/still adds new entries, in UTF-8. Save the file as UTF-8/),
    ).toBeTruthy()
    expect(within(details).getAllByRole('listitem')[1].textContent).toBe(
      'Line 5 (NUL character, maybe UTF-16 without a byte order mark): a\u0000b',
    )
    expect(screen.getByRole('combobox', { name: 'New entry' })).toHaveProperty('disabled', false)
  })

  it('does_not_speak_of_the_encoding_for_other_findings', async () => {
    await setup(logView({ diagnostics: [{ line: 1, kind: 'byteOrderMark', text: 'x' }] }))
    expect(screen.getByText('1 line needs attention')).toBeTruthy()
    expect(screen.queryByText(/UTF-8/)).toBeNull()
  })

  it('speaks of a single line in the singular', async () => {
    await setup(logView({ diagnostics: [{ line: 2, kind: 'outOfOrder', text: 'older' }] }))
    expect(screen.getByText('1 line needs attention')).toBeTruthy()
    expect(screen.getByRole('listitem', { hidden: true }).textContent).toBe(
      'Line 2 (older than a line above): older',
    )
  })

  it('keeps the text of a refused entry', async () => {
    const { user } = await setup()
    const message =
      'The entry was not added. The log /log and the settings file /config/settings.toml refer to the same file.'
    vi.mocked(addEntry).mockRejectedValue(
      commandError('appendSettingsConflict', {
        path: '/log',
        value: '/config/settings.toml',
        field: 'log-file',
      }),
    )
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'Mail{Enter}')
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(field.value).toBe('Mail')
    expect(screen.getByText(message).getAttribute('role')).toBe('alert')
  })

  it('says that the first entry will create a missing log file', async () => {
    await setup(logView({ logFileStatus: 'missing' }))
    expect(screen.getByRole('status').textContent).toBe(
      'The log file does not exist yet: /logs/timelog.txt. The first entry will create it.',
    )
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('says that adding fails without the folder of the log file', async () => {
    await setup(logView({ logFileStatus: 'folderMissing' }))
    expect(screen.getByRole('status').textContent).toBe(
      'The folder of the log file does not exist: /logs/timelog.txt. Adding entries will fail: ' +
        'rs-timelog does not create the folder.',
    )
  })

  it('removes the notice once the first entry has created the log file', async () => {
    const { user } = await setup(logView({ logFileStatus: 'missing' }))
    vi.mocked(addEntry).mockResolvedValue({ warnings: [] })
    vi.mocked(getLogView).mockResolvedValue(logView())
    await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'arrived{Enter}')
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('goes to the neighbouring days and back to today', async () => {
    const { user } = await setup()
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: '2026-11-25' }))
    await user.click(screen.getByRole('button', { name: 'Next day' }))
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: '2026-11-27' }))
    await user.click(screen.getByRole('button', { name: 'Today' }))
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
    expect(getLogView).toHaveBeenCalledTimes(4)
  })

  it('shows the day it went to', async () => {
    const { user } = await setup()
    vi.mocked(getLogView).mockResolvedValue(
      logView({ anchorDate: '2026-11-25', followsToday: false }),
    )
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    expect(screen.getByRole('heading').textContent).toBe('2026-11-25')
    expect(rows()).toEqual([])
  })

  it('keeps the selected localized heading between the navigation group and the menu', async () => {
    const { user } = await setup(logView({ periodLabel: 'Friday, January 1, 2021 · Week 53' }))
    const previous = screen.getByRole('button', { name: 'Previous day' })
    const next = screen.getByRole('button', { name: 'Next day' })
    const menu = screen.getByRole('button', { name: 'Menu' })
    const heading = screen.getByRole('heading')
    expect(next.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(heading.compareDocumentPosition(menu) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    vi.mocked(getLogView).mockResolvedValue(
      logView({ periodLabel: 'Thursday, December 31, 2020 · Week 53', followsToday: false }),
    )
    await user.click(previous)
    expect(heading.textContent).toBe('Thursday, December 31, 2020 · Week 53')
    vi.mocked(getLogView).mockResolvedValue(
      logView({ periodLabel: 'Donnerstag, 31. Dezember 2020 · KW 53', followsToday: false }),
    )
    await reloadSettings(user, {
      ...preferences({ language: 'de' }),
      revision: 2,
      status: settingsStatus({ language: 'de' }),
    })
    expect(
      await screen.findByRole('heading', { name: 'Donnerstag, 31. Dezember 2020 · KW 53' }),
    ).toBeTruthy()
  })

  it('shows the new entry from the updated cache', async () => {
    const { user } = await setup()
    const entries: DayEntryView[] = [
      {
        line: 6,
        startTime: '09:35',
        time: '10:00',
        durationMinutes: 25,
        text: 'Mail',
        kind: 'work',
      },
    ]
    vi.mocked(addEntry).mockResolvedValue({ warnings: [] })
    vi.mocked(getLogView).mockResolvedValue(logView({ entries }))
    await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'Mail{Enter}')
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(rows()).toEqual([['0 h 25 min', '(09:35–10:00)', 'Mail']])
  })

  it('says why the log file cannot be shown', async () => {
    vi.mocked(getLogView).mockRejectedValue(
      commandError('readLog', { path: '/logs/timelog.txt', detail: 'denied' }),
    )
    render(<TestWindow settings={settingsStatus()} />)
    expect((await screen.findByRole('alert')).textContent).toBe(
      'Could not read /logs/timelog.txt. denied',
    )
    // Asking for today again is still possible.
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Today' }).disabled).toBe(false)
  })

  it('removes_the_text_of_an_entry_that_was_added_but_not_read_again', async () => {
    const { user } = await setup()
    const problem = 'The entry was added, but /logs/timelog.txt could not be read again. denied'
    vi.mocked(addEntry).mockResolvedValue({
      warnings: [
        {
          code: 'appendWrittenNotReread',
          path: '/logs/timelog.txt',
          value: null,
          field: null,
          detail: 'denied',
        },
      ],
    })
    vi.mocked(getLogView).mockRejectedValueOnce(
      commandError('readLog', { path: '/logs/timelog.txt', detail: 'denied' }),
    )
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'Mail{Enter}')
    expect(field.value).toBe('')
    expect(screen.getByText(problem).getAttribute('role')).toBe('alert')
    expect(screen.getByText('Could not read /logs/timelog.txt. denied').getAttribute('role')).toBe(
      'alert',
    )
    // The day shown before stays until the read succeeds.
    expect(rows()).toHaveLength(3)
    // The watcher notices the new entry and the day is read again: the problem
    // stays all the same.
    await trigger(onLogChanged)
    expect(screen.getByText(problem).getAttribute('role')).toBe('alert')
    expect(rows()).toHaveLength(3)
    // The next entry removes it.
    vi.mocked(addEntry).mockResolvedValue({ warnings: [] })
    await user.type(field, 'Next{Enter}')
    expect(screen.queryByText(problem)).toBeNull()
  })

  it.each([
    ['refetches_on_log_changed', onLogChanged],
    ['refetches_on_focus', onWindowFocus],
  ])('%s', async (_name, listen) => {
    const { user } = await setup()
    vi.mocked(getLogView).mockResolvedValue(
      logView({
        entries: [
          {
            line: 1,
            startTime: '10:30',
            time: '11:00',
            durationMinutes: 30,
            text: 'from outside',
            kind: 'work',
          },
        ],
      }),
    )
    await trigger(listen)
    // Today is followed, also over midnight, so no date is named.
    expect(getLogView).toHaveBeenCalledTimes(2)
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
    expect(rows()).toEqual([['0 h 30 min', '(10:30–11:00)', 'from outside']])

    vi.mocked(getLogView).mockResolvedValue(yesterday)
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    await trigger(listen)
    expect(getLogView).toHaveBeenCalledTimes(4)
    expect(getLogView).toHaveBeenLastCalledWith(
      expect.objectContaining({ date: '2026-11-25', refresh: listen === onWindowFocus }),
    )
  })

  it('keeps_the_typed_text_and_the_focus_over_a_reload', async () => {
    const { user } = await setup()
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'half typ')
    vi.mocked(getLogView).mockResolvedValue(logView())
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
    vi.mocked(getLogView).mockResolvedValue(sample)
    const { unmount } = render(<TestWindow settings={settingsStatus()} />)
    await act(async () => unmount())
    expect(stopLogChanged).not.toHaveBeenCalled()
    expect(stopWindowFocus).not.toHaveBeenCalled()
    await act(async () => {
      logChanged.resolve(stopLogChanged)
      windowFocus.resolve(stopWindowFocus)
    })
    expect(stopLogChanged).toHaveBeenCalledOnce()
    expect(stopWindowFocus).toHaveBeenCalledOnce()
    expect(getLogView).not.toHaveBeenCalled()
  })

  it('focuses_the_entry_field_when_the_window_gets_the_focus', async () => {
    await setup()
    const field = screen.getByRole('combobox', { name: 'New entry' })
    // A button which can take the focus by the keyboard.
    const menu = screen.getByRole('button', { name: 'Menu' })
    menu.focus()
    expect(document.activeElement).toBe(menu)
    await trigger(onWindowFocus)
    expect(document.activeElement).toBe(field)
  })

  it('reloads, keeps the draft and focuses the entry when asked to show the window', async () => {
    const { user } = await setup()
    const field = screen.getByRole('combobox', { name: 'New entry' })
    await user.type(field, 'unfinished entry')
    screen.getByRole('searchbox', { name: 'Search' }).focus()
    vi.mocked(getLogView).mockResolvedValue(logView())
    const [[choose]] = vi.mocked(onMenuAction).mock.calls
    await act(async () => choose('show'))
    expect(document.activeElement).toBe(field)
    expect((field as HTMLInputElement).value).toBe('unfinished entry')
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ refresh: true }))
    expect(rows()).toEqual([])
  })

  it('keeps Enter on the selected menu action when an append finishes', async () => {
    const pending = deferred<Awaited<ReturnType<typeof addEntry>>>()
    vi.mocked(addEntry).mockReturnValueOnce(pending.promise).mockResolvedValue({ warnings: [] })
    const { user } = await setup()
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field, 'First{Enter}Next')
    await user.keyboard('{F10}{ArrowDown}{ArrowDown}')
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Reports…' }))
    await act(async () => pending.resolve({ warnings: [] }))
    await user.keyboard('{Enter}')
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('First')
    expect(field.value).toBe('Next')
    expect(screen.getByRole('dialog', { name: 'Reports' })).toBeTruthy()
  })

  it('closes the menu when the returning window focuses the entry', async () => {
    const { user } = await setup()
    await user.keyboard('{F10}')
    expect(screen.getByRole('menu')).toBeTruthy()
    await trigger(onWindowFocus)
    expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'New entry' }))
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it('append finishes behind Reports', async () => {
    const pending = deferred<Awaited<ReturnType<typeof addEntry>>>()
    vi.mocked(addEntry).mockReturnValueOnce(pending.promise)
    const { user } = await setup()
    await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'Review{Enter}')
    await user.keyboard('{Control>}d{/Control}')
    const focused = document.activeElement
    expect(screen.getByRole('dialog', { name: 'Reports' }).contains(focused)).toBe(true)
    vi.mocked(getLogView).mockResolvedValue(yesterday)
    await trigger(onLogChanged)
    await trigger(onWindowFocus)
    await act(async () =>
      pending.resolve({
        warnings: [commandError('appendWrittenNotSynced', { path: '/logs/timelog.txt' }).message],
      }),
    )
    expect(document.activeElement).toBe(focused)
    expect(getReport).toHaveBeenLastCalledWith({
      range: { kind: 'period', period: 'day', date: sample.anchorDate },
      style: 'plain',
    })
    await user.keyboard('{Escape}')
    expect(screen.getByText(/could not confirm that it is safely on disk/)).toBeTruthy()
  })

  it('ignores a late native menu listener from a replaced log', async () => {
    const registration = deferred<() => void>()
    vi.mocked(onMenuAction).mockReturnValueOnce(registration.promise)
    const { user } = await setup()
    const [[oldAction]] = vi.mocked(onMenuAction).mock.calls
    await reloadSettings(user, { ...preferences(), revision: 2 })
    const stop = vi.fn()
    await act(async () => {
      registration.resolve(stop)
      oldAction('show')
      oldAction('about')
    })
    expect(stop).toHaveBeenCalledOnce()
    expect(getLogView).toHaveBeenCalledTimes(2)
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
  })

  it('keeps focus inside an open dialog while showing the window and reloading', async () => {
    const { user } = await setup()
    await chooseMenu(user, 'About rs-timelog')
    const dialog = screen.getByRole('dialog')
    const focused = document.activeElement
    expect(dialog.contains(focused)).toBe(true)
    vi.mocked(getLogView).mockResolvedValue(logView())
    const [[choose]] = vi.mocked(onMenuAction).mock.calls
    await act(async () => choose('show'))
    expect(document.activeElement).toBe(focused)
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ refresh: true }))
    expect(rows()).toEqual([])
  })

  it('keeps the native application menu editor action behind a modal', async () => {
    const { user } = await setup()
    await chooseMenu(user, 'About rs-timelog')
    const [[choose]] = vi.mocked(onMenuAction).mock.calls
    await act(async () => choose('editor'))
    expect(openInEditor).not.toHaveBeenCalled()
  })

  it('shows a tray editor error inside the active settings dialog without moving focus', async () => {
    vi.mocked(getPreferences).mockResolvedValue(preferences())
    vi.mocked(getDesktopPlatform).mockResolvedValue('linux')
    const { user } = await setup()
    await chooseMenu(user, 'Settings…')
    const dialog = await screen.findByRole('dialog', { name: 'Settings' })
    const cancel = await within(dialog).findByRole('button', { name: 'Cancel' })
    cancel.focus()
    const message = 'Could not open /logs/timelog.txt in the editor.'
    vi.mocked(openInEditor).mockRejectedValueOnce(
      commandError('openLog', { path: '/logs/timelog.txt' }),
    )
    const [[choose]] = vi.mocked(onMenuAction).mock.calls
    await act(async () => choose('tray-editor'))
    expect(openInEditor).toHaveBeenCalledOnce()
    expect(within(dialog).getByRole('alert').textContent).toBe(message)
    expect(document.activeElement).toBe(cancel)
    await user.click(cancel)
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.getByRole('alert').textContent).toBe(message)
  })

  it('header_buttons_leave_the_focus_in_the_entry_field', async () => {
    const { user } = await setup()
    const field = screen.getByRole('combobox', { name: 'New entry' })
    vi.mocked(openInEditor).mockResolvedValue(undefined)
    for (const name of ['Previous day', 'Today']) {
      await user.click(screen.getByRole('button', { name }))
      expect(document.activeElement, name).toBe(field)
    }
    for (const name of ['Reload log', 'Open in editor']) {
      await chooseMenu(user, name)
      expect(document.activeElement, name).toBe(field)
    }
  })

  it('renders_the_header_as_navigation_group_heading_and_menu', async () => {
    await setup()
    const header = screen.getByRole('banner')
    const names = ['Previous day', 'Today', 'Next day', 'Menu']
    const [previous, today, next, menu] = names.map((name) =>
      within(header).getByRole('button', { name }),
    )
    const heading = within(header).getByRole('heading')
    const order = [previous, today, next, heading, menu]
    for (let i = 1; i < order.length; i++) {
      expect(
        order[i - 1].compareDocumentPosition(order[i]) & Node.DOCUMENT_POSITION_FOLLOWING,
      ).toBeTruthy()
    }
    expect(within(header).getAllByRole('button')).toHaveLength(4)
    expect(screen.queryByRole('button', { name: /Quit/ })).toBeNull()
    expect(screen.queryByRole('button', { name: 'About rs-timelog' })).toBeNull()
    expect(today.textContent).toBe('')
    expect(today.getAttribute('title')).toBe('Today')
    expect(previous.closest('.nav-group')).toBe(next.closest('.nav-group'))
  })

  it('disables_next_without_a_next_date', async () => {
    await setup(logView({ nextDate: null }))
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Next day' }).disabled).toBe(true)
    screen.getByRole('button', { name: 'Menu' }).focus()
    const calls = vi.mocked(getLogView).mock.calls.length
    const user = userEvent.setup()
    await user.keyboard('{Alt>}{ArrowRight}{/Alt}')
    expect(vi.mocked(getLogView).mock.calls.length).toBe(calls)
  })

  it.each([
    ['Settings…', 'Settings'],
    ['Reports…', 'Reports'],
    ['About rs-timelog', 'About rs-timelog'],
  ])('returns_focus_to_the_menu_button_after_%s', async (item, dialogName) => {
    vi.mocked(getPreferences).mockResolvedValue(preferences())
    const { user } = await setup()
    await chooseMenu(user, item)
    await screen.findByRole('dialog', { name: dialogName })
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
  })

  it('returns_focus_to_the_menu_button_after_closing_a_dialog_with_its_button', async () => {
    const { user } = await setup()
    await chooseMenu(user, 'About rs-timelog')
    await user.click(screen.getByRole('button', { name: 'Close' }))
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
  })

  it('opens_the_menu_and_chooses_with_the_keyboard_only', async () => {
    const { user } = await setup()
    screen.getByRole('button', { name: 'Menu' }).focus()
    await user.keyboard('{Enter}')
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Reload log' }))
    await user.keyboard('{ArrowDown}{Enter}')
    expect(openInEditor).toHaveBeenCalledOnce()
    expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'New entry' }))
  })

  it('native_menu_actions_use_the_same_handlers', async () => {
    vi.mocked(getPreferences).mockResolvedValue(preferences())
    const { user } = await setup()
    const [[choose]] = vi.mocked(onMenuAction).mock.calls
    await act(async () => choose('reports'))
    expect(await screen.findByRole('dialog', { name: 'Reports' })).toBeTruthy()
    await user.keyboard('{Escape}')
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
    await act(async () => choose('about'))
    expect(screen.getByRole('dialog', { name: 'About rs-timelog' })).toBeTruthy()
    // Nothing happens behind an open dialog.
    await act(async () => choose('editor'))
    await act(async () => choose('settings'))
    expect(openInEditor).not.toHaveBeenCalled()
    expect(screen.queryByRole('dialog', { name: 'Settings' })).toBeNull()
    await user.keyboard('{Escape}')
    await act(async () => choose('reload'))
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ refresh: true }))
    vi.mocked(openInEditor).mockResolvedValue(undefined)
    await act(async () => choose('editor'))
    expect(openInEditor).toHaveBeenCalledOnce()
    await act(async () => choose('settings'))
    expect(await screen.findByRole('dialog', { name: 'Settings' })).toBeTruthy()
  })

  it('closes_an_open_menu_for_a_native_menu_action', async () => {
    const { user } = await setup()
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    const [[choose]] = vi.mocked(onMenuAction).mock.calls
    await act(async () => choose('about'))
    expect(screen.getByRole('dialog', { name: 'About rs-timelog' })).toBeTruthy()
    await user.click(screen.getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('menu')).toBeNull()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
  })

  it('quits_with_ctrl_q_except_on_macos', async () => {
    vi.mocked(quitApp).mockResolvedValue(undefined)
    const { user, unmount } = await setup()
    const field = screen.getByRole('combobox', { name: 'New entry' })
    await user.type(field, 'half typed')
    await user.keyboard('{Control>}q{/Control}')
    expect(quitApp).toHaveBeenCalledOnce()
    // Neither the other modifiers nor the other keys quit.
    await user.keyboard('{Control>}{Shift>}q{/Shift}{/Control}')
    await user.keyboard('{Control>}w{/Control}')
    expect(quitApp).toHaveBeenCalledOnce()
    expect((field as HTMLInputElement).value).toBe('half typed')
    await act(async () => unmount())

    vi.mocked(quitApp).mockClear()
    vi.mocked(getDesktopPlatform).mockResolvedValue('macos')
    const { user: macUser } = await setup()
    await macUser.type(screen.getByRole('combobox', { name: 'New entry' }), 'x')
    await macUser.keyboard('{Control>}q{/Control}')
    expect(quitApp).not.toHaveBeenCalled()
  })

  it('shows_the_menu_in_german', async () => {
    const { user } = await setup(logView(), settingsStatus({ language: 'de' }))
    await user.click(screen.getByRole('button', { name: 'Menü' }))
    const menu = screen.getByRole('menu', { name: 'Menü' })
    expect(
      within(menu)
        .getAllByRole('menuitem')
        .map((item) => item.getAttribute('aria-label')),
    ).toEqual([
      'Log neu einlesen',
      'Datei im Editor öffnen',
      'Berichte…',
      'Einstellungen…',
      'Tastenkürzel',
      'Über rs-timelog',
      'rs-timelog beenden',
    ])
    expect(
      within(menu).getByRole('menuitem', { name: 'rs-timelog beenden' }).textContent,
    ).toContain('Strg+Q')
    expect(screen.getByRole('button', { name: 'Heute' }).getAttribute('title')).toBe('Heute')
  })

  it('hides_the_shortcut_hint_on_macos', async () => {
    vi.mocked(getDesktopPlatform).mockResolvedValue('macos')
    const { user } = await setup()
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    expect(screen.getByRole('menuitem', { name: 'Quit rs-timelog' }).textContent).toBe(
      'Quit rs-timelog',
    )
  })

  it('loads_once_after_both_listeners_settle', async () => {
    const logChanged = deferred<() => void>()
    const windowFocus = deferred<() => void>()
    vi.mocked(onLogChanged).mockReturnValue(logChanged.promise)
    vi.mocked(onWindowFocus).mockReturnValue(windowFocus.promise)
    vi.mocked(getLogView).mockResolvedValue(sample)
    render(<TestWindow settings={settingsStatus()} />)
    expect(getLogView).not.toHaveBeenCalled()
    await act(async () => logChanged.resolve(stopLogChanged))
    await trigger(onLogChanged)
    expect(getLogView).not.toHaveBeenCalled()
    await act(async () => windowFocus.resolve(stopWindowFocus))
    expect(getLogView).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ refresh: true }))
  })

  it('late_registration_after_settings_change', async () => {
    const logChanged = deferred<() => void>()
    const windowFocus = deferred<() => void>()
    vi.mocked(onLogChanged).mockReturnValueOnce(logChanged.promise)
    vi.mocked(onWindowFocus).mockReturnValueOnce(windowFocus.promise)
    vi.mocked(getLogView).mockResolvedValue(sample)
    render(<TestWindow settings={settingsStatus()} />)
    await reloadSettings(userEvent.setup(), { ...preferences(), revision: 2 })
    await screen.findByRole('heading', { name: sample.periodLabel })
    const oldStopLog = vi.fn()
    const oldStopFocus = vi.fn()
    await act(async () => {
      logChanged.resolve(oldStopLog)
      windowFocus.resolve(oldStopFocus)
      vi.mocked(onLogChanged).mock.calls[0][0]()
      vi.mocked(onWindowFocus).mock.calls[0][0]()
    })
    expect(oldStopLog).toHaveBeenCalledOnce()
    expect(oldStopFocus).toHaveBeenCalledOnce()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
    expect(getLogView).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ refresh: true }))
  })

  it('says_when_changes_cannot_be_noticed', async () => {
    vi.mocked(onLogChanged).mockRejectedValue(new Error('no event channel'))
    await setup()
    const alert = await screen.findByRole('alert')
    expect(alert.textContent).toBe(
      'Changes of the log file are not noticed by themselves: no event channel. Use “Reload log” in the menu.',
    )
    expect(getLogView).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ refresh: true }))
  })

  it('reads_the_day_shown_again_on_reload_log', async () => {
    const { user } = await setup()
    await chooseMenu(user, 'Reload log')
    expect(getLogView).toHaveBeenCalledTimes(2)
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))

    vi.mocked(getLogView).mockResolvedValue(yesterday)
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    await chooseMenu(user, 'Reload log')
    expect(getLogView).toHaveBeenCalledTimes(4)
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: '2026-11-25' }))
  })

  it('opens_the_log_file_in_the_editor', async () => {
    const { user } = await setup()
    vi.mocked(openInEditor).mockResolvedValue(undefined)
    expect(openInEditor).not.toHaveBeenCalled()
    await chooseMenu(user, 'Open in editor')
    expect(openInEditor).toHaveBeenCalledOnce()
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('says_why_the_log_file_cannot_be_opened_until_the_next_attempt', async () => {
    const { user } = await setup()
    const message = 'Log file does not exist: /logs/timelog.txt.'
    vi.mocked(openInEditor).mockRejectedValueOnce(
      commandError('logMissing', { path: '/logs/timelog.txt' }),
    )
    await chooseMenu(user, 'Open in editor')
    expect(screen.getByRole('alert').textContent).toBe(message)
    // The window may get the focus again soon after, which must not hide it.
    // Every reload brings a new view.
    vi.mocked(getLogView).mockResolvedValue(structuredClone(sample))
    await trigger(onWindowFocus)
    expect(getLogView).toHaveBeenCalledTimes(2)
    expect(screen.getByRole('alert').textContent).toBe(message)

    vi.mocked(openInEditor).mockResolvedValue(undefined)
    await chooseMenu(user, 'Open in editor')
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('removes_the_editor_error_on_reload_log', async () => {
    const { user } = await setup()
    vi.mocked(openInEditor).mockRejectedValue(
      commandError('logMissing', { path: '/logs/timelog.txt' }),
    )
    await chooseMenu(user, 'Open in editor')
    expect(screen.getByRole('alert')).toBeTruthy()
    await chooseMenu(user, 'Reload log')
    expect(screen.queryByRole('alert')).toBeNull()
    expect(getLogView).toHaveBeenCalledTimes(2)
  })

  describe('scrolling of the entry list', () => {
    const later: DayEntryView = {
      line: 6,
      startTime: '09:35',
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
    async function reloadWith(view: LogView) {
      vi.mocked(getLogView).mockResolvedValue(view)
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
        startTime: '08:00',
        time: '08:00',
        durationMinutes: null,
        text: 'early',
        kind: 'work',
      }
      // The lines below move down, and the former first entry gets a duration.
      const [first, ...rest] = sampleEntries.map((entry) => ({ ...entry, line: entry.line + 1 }))
      await reloadWith({
        ...sample,
        rows: chronologicalRows(sample.anchorDate, [
          added,
          { ...first, durationMinutes: 30 },
          ...rest,
        ]),
      })
      expect(rows()).toHaveLength(4)
      expect(list.scrollTop).toBe(100)
    })

    it.each([
      ['another_entry_at_the_end', [...sampleEntries, later]],
      // The same text at the same time, a moment later.
      [
        'the_last_entry_twice',
        [...sampleEntries, { ...sampleEntries[2], line: 6, durationMinutes: 0 }],
      ],
      ['a_changed_text', [...sampleEntries.slice(0, 2), { ...sampleEntries[2], text: 'Tee **' }]],
      ['a_changed_time', [...sampleEntries.slice(0, 2), { ...sampleEntries[2], time: '09:40' }]],
      ['the_last_entry_gone', sampleEntries.slice(0, 2)],
    ])('goes_to_the_end_for_%s', async (_name, entries) => {
      const { list } = await scrolled()
      await reloadWith({ ...sample, rows: chronologicalRows(sample.anchorDate, entries) })
      expect(list.scrollTop).toBe(500)
    })

    it('goes_to_the_end_for_another_day', async () => {
      const { user, list } = await scrolled()
      // Even if its last entry looks the same.
      vi.mocked(getLogView).mockResolvedValue({
        ...yesterday,
        rows: chronologicalRows(yesterday.anchorDate, sampleEntries),
      })
      await user.click(screen.getByRole('button', { name: 'Previous day' }))
      expect(list.scrollTop).toBe(500)
    })
  })

  it('keeps the entry draft and discards delayed suggestions when preferences switch logs', async () => {
    const { user } = await setup()
    const late = deferred<{ text: string; label: string }[]>()
    vi.mocked(getSuggestions).mockReturnValue(late.promise)
    const field = screen.getByRole('combobox', { name: 'New entry' })
    await user.type(field, 'draft')
    const next = logView({ periodLabel: 'Log B' })
    vi.mocked(getLogView).mockResolvedValue(next)
    await reloadSettings(user, { ...preferences({ logFile: '/logs/b.txt' }), revision: 2 })
    expect(await screen.findByRole('heading', { name: 'Log B' })).toBeTruthy()
    await act(() => late.resolve([{ text: 'draft A', label: 'draft A' }]))
    expect(screen.queryByText('draft A')).toBeNull()
    expect((screen.getByRole('combobox', { name: 'New entry' }) as HTMLInputElement).value).toBe(
      'draft',
    )
  })
  it('retains the pending append, draft and warning across a preferences reload', async () => {
    const { user } = await setup()
    const waiting = deferred<Awaited<ReturnType<typeof addEntry>>>()
    vi.mocked(addEntry).mockReturnValue(waiting.promise)
    const field = () => screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field(), 'unfinished{Enter}')
    await reloadSettings(user, { ...preferences({ logFile: '/logs/b.txt' }), revision: 2 })
    await act(() =>
      waiting.reject(commandError('appendMaybeWritten', { path: '/log' }, 'maybeWritten')),
    )
    expect(field().value).toBe('unfinished')
    expect(await screen.findByText(/Check the end of the file before trying again/)).toBeTruthy()
    expect(addEntry).toHaveBeenCalledTimes(1)
  })
  it('ignores a history result from the previous log while retaining the shared draft', async () => {
    const { user } = await setup()
    const late = deferred<Awaited<ReturnType<typeof browseHistory>>>()
    vi.mocked(browseHistory).mockReturnValue(late.promise)
    const field = () => screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field(), 'draft{PageUp}')
    expect(browseHistory).toHaveBeenCalled()
    await reloadSettings(user, { ...preferences({ logFile: '/logs/b.txt' }), revision: 2 })
    await act(() => late.resolve({ text: 'draft from A', position: 1 }))
    expect(field().value).toBe('draft')
  })

  it('receives subsequent log changes through the new listener after applying preferences', async () => {
    const { user } = await setup()
    await reloadSettings(user, { ...preferences({ logFile: '/logs/b.txt' }), revision: 2 })
    await screen.findByRole('heading', { name: sample.periodLabel })
    const listener = vi.mocked(onLogChanged).mock.lastCall![0]
    vi.mocked(getLogView).mockResolvedValue(
      logView({
        entries: [
          {
            line: 2,
            startTime: '09:45',
            time: '10:00',
            durationMinutes: 15,
            text: 'external B',
            kind: 'work',
          },
        ],
      }),
    )
    await act(async () => listener())
    expect(rows()).toEqual([['0 h 15 min', '(09:45–10:00)', 'external B']])
  })

  it('preserves a late durability warning and prevents resubmission while append is pending', async () => {
    const { user } = await setup()
    const writing = deferred<Awaited<ReturnType<typeof addEntry>>>()
    vi.mocked(addEntry).mockReturnValue(writing.promise)
    const field = () => screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })
    await user.type(field(), 'first{Enter}')
    await reloadSettings(user, { ...preferences({ logFile: '/logs/b.txt' }), revision: 2 })
    await user.type(field(), 'second{Enter}')
    expect(addEntry).toHaveBeenCalledTimes(1)
    await act(() =>
      writing.resolve({
        warnings: [
          {
            code: 'appendWrittenNotSynced',
            path: '/logs/timelog.txt',
            value: null,
            field: null,
            detail: null,
          },
        ],
      }),
    )
    expect(field().value).toBe('second')
    expect(screen.getByText(/could not confirm that it is safely on disk/)).toBeTruthy()
  })
})

describe('MainWindow archiving', () => {
  const oneMonth = {
    first: { year: 2026, month: 9 },
    last: { year: 2026, month: 9 },
    entries: 412,
  }
  const severalMonths = {
    first: { year: 2017, month: 1 },
    last: { year: 2026, month: 9 },
    entries: 34120,
  }

  beforeEach(() => {
    vi.mocked(onLogChanged).mockResolvedValue(stopLogChanged)
    vi.mocked(onWindowFocus).mockResolvedValue(stopWindowFocus)
    vi.mocked(getSuggestions).mockResolvedValue([])
    vi.mocked(getFooter).mockResolvedValue(footerView())
  })

  const bar = () => screen.getByRole('status')

  it('shows the due bar with one month or a range', async () => {
    const { unmount } = await setup(logView({ archiveEnabled: true, archiveDue: oneMonth }))
    expect(bar().textContent).toContain('September 2026 can be archived (412 entries).')
    expect(within(bar()).getByRole('button', { name: 'Archive…' })).toBeTruthy()
    await act(async () => unmount())

    await setup(logView({ archiveEnabled: true, archiveDue: severalMonths }))
    expect(bar().textContent).toContain(
      'January 2017 to September 2026 can be archived (34,120 entries).',
    )
  })

  it('hides the bar with Later until the next start, also over reloads', async () => {
    const view = logView({ archiveEnabled: true, archiveDue: severalMonths })
    const { user, unmount } = await setup(view)
    await user.click(within(bar()).getByRole('button', { name: 'Later' }))
    expect(screen.queryByRole('status')).toBeNull()
    // The entry field gets the focus back from the button that went.
    expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'New entry' }))
    // A new view with the months still due does not bring it back.
    const [[choose]] = vi.mocked(onMenuAction).mock.calls
    await act(async () => choose('reload'))
    await act(async () => trigger(onLogChanged))
    // Nor do changed settings, which show the window afresh.
    await reloadSettings(user, { ...preferences({ logFile: '/logs/b.txt' }), revision: 2 })
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Archive…' })).toBeNull()
    await act(async () => unmount())

    // A start of the app shows it again.
    await setup(view)
    expect(bar().textContent).toContain('can be archived')
  })

  it('speaks of a single entry in the singular', async () => {
    await setup(logView({ archiveEnabled: true, archiveDue: { ...oneMonth, entries: 1 } }))
    expect(bar().textContent).toContain('September 2026 can be archived (1 entry).')
  })

  it('shows no bar without due months', async () => {
    await setup(logView({ archiveEnabled: true, archiveDue: null }))
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Archive…' })).toBeNull()
  })

  it('shows the bar above the diagnostics', async () => {
    await setup(
      logView({
        archiveEnabled: true,
        archiveDue: oneMonth,
        diagnostics: [{ line: 3, kind: 'invalidLine', text: 'x' }],
      }),
    )
    const details = document.querySelector('details.diagnostics')
    expect(details).not.toBeNull()
    expect(
      bar().compareDocumentPosition(details as Element) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy()
  })

  it('shows the bar in German', async () => {
    await setup(
      logView({ archiveEnabled: true, archiveDue: severalMonths }),
      settingsStatus({ language: 'de' }),
    )
    expect(bar().textContent).toContain(
      'Januar 2017 bis September 2026 können archiviert werden (34.120 Einträge).',
    )
    expect(within(bar()).getByRole('button', { name: 'Archivieren…' })).toBeTruthy()
    expect(within(bar()).getByRole('button', { name: 'Später' })).toBeTruthy()
  })

  it('offers the menu item only while archiving is on', async () => {
    const { user, unmount } = await setup(logView({ archiveEnabled: false }))
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    expect(screen.queryByRole('menuitem', { name: 'Archive old entries…' })).toBeNull()
    await act(async () => unmount())

    const second = await setup(logView({ archiveEnabled: true }))
    await second.user.click(screen.getByRole('button', { name: 'Menu' }))
    const labels = screen.getAllByRole('menuitem').map((item) => item.getAttribute('aria-label'))
    expect(labels.indexOf('Archive old entries…')).toBeGreaterThan(-1)
    expect(labels.indexOf('Archive old entries…')).toBe(labels.indexOf('Settings…') - 1)
  })

  it('shows the menu item in German', async () => {
    const { user } = await setup(
      logView({ archiveEnabled: true }),
      settingsStatus({ language: 'de' }),
    )
    await user.click(screen.getByRole('button', { name: 'Menü' }))
    expect(screen.getByRole('menuitem', { name: 'Alte Einträge archivieren…' })).toBeTruthy()
  })

  it('archives from the bar, shows the result and reads the log again', async () => {
    vi.mocked(getArchivePreview).mockResolvedValue({
      kind: 'due',
      due: oneMonth,
      folder: '/logs/archive',
    })
    vi.mocked(archiveOldEntries).mockResolvedValue({
      months: 1,
      entries: 412,
      folder: '/logs/archive',
    })
    const { user } = await setup(logView({ archiveEnabled: true, archiveDue: oneMonth }))
    await user.click(within(bar()).getByRole('button', { name: 'Archive…' }))
    const dialog = within(await screen.findByRole('dialog', { name: 'Archive old entries' }))
    await dialog.findByText(/September 2026 \(412 entries\)/)
    vi.mocked(getLogView).mockClear()
    vi.mocked(getLogView).mockResolvedValue(logView({ archiveEnabled: true, archiveDue: null }))
    await user.click(dialog.getByRole('button', { name: 'Archive' }))
    expect(archiveOldEntries).toHaveBeenCalledOnce()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(getLogView).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ refresh: false }))
    const status = await screen.findByText('412 entries moved to /logs/archive.')
    expect(status.className).toBe('settings-saved')
    expect(status.getAttribute('role')).toBe('status')
    // The bar is gone with the due months, and the focus is somewhere useful.
    expect(screen.queryByRole('button', { name: 'Archive…' })).toBeNull()
    expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'New entry' }))
  })

  it('archive_failure_requests_a_normal_view', async () => {
    vi.mocked(getArchivePreview).mockResolvedValue({
      kind: 'due',
      due: oneMonth,
      folder: '/logs/archive',
    })
    vi.mocked(archiveOldEntries).mockRejectedValueOnce(
      commandError('archiveChanged', { path: '/logs/timelog.txt' }),
    )
    const { user } = await setup(logView({ archiveEnabled: true, archiveDue: oneMonth }))
    await user.click(within(bar()).getByRole('button', { name: 'Archive…' }))
    const dialog = within(await screen.findByRole('dialog', { name: 'Archive old entries' }))
    vi.mocked(getLogView).mockClear()
    await user.click(await dialog.findByRole('button', { name: 'Archive' }))
    expect(getLogView).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ refresh: false }))
    expect(screen.getByRole('dialog')).toBeTruthy()
    expect(dialog.getByRole('alert')).toBeTruthy()
  })

  it('opens the same dialog from the menu and Cancel closes it without archiving', async () => {
    vi.mocked(getArchivePreview).mockResolvedValue({
      kind: 'nothingDue',
      oldestKept: { year: 2026, month: 10 },
      folder: '/logs/archive',
    })
    const { user } = await setup(logView({ archiveEnabled: true }))
    await chooseMenu(user, 'Archive old entries…')
    const dialog = within(await screen.findByRole('dialog', { name: 'Archive old entries' }))
    await dialog.findByText(/Nothing is due/)
    await user.click(dialog.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(archiveOldEntries).not.toHaveBeenCalled()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
  })

  it('shows the interruption notice with the backup path and dismisses it', async () => {
    vi.mocked(dismissArchiveInterruption).mockResolvedValue(undefined)
    vi.mocked(openArchiveFolder).mockResolvedValue(undefined)
    const { user } = await setup(
      logView({ archiveEnabled: true, archiveInterrupted: '/logs/archive/timelog-backup.txt' }),
    )
    const notice = screen.getByText(/Archiving was interrupted/).closest('.banner-error')
    expect(notice).not.toBeNull()
    expect(notice?.textContent).toContain('/logs/archive/timelog-backup.txt')
    expect(notice?.textContent).toMatch(/stays there until you delete it/)
    const inside = within(notice as HTMLElement)

    await user.click(inside.getByRole('button', { name: 'Open archive folder' }))
    expect(openArchiveFolder).toHaveBeenCalledOnce()
    expect(dismissArchiveInterruption).not.toHaveBeenCalled()

    vi.mocked(getLogView).mockClear()
    vi.mocked(getLogView).mockResolvedValue(logView({ archiveEnabled: true }))
    await user.click(inside.getByRole('button', { name: 'Dismiss' }))
    expect(dismissArchiveInterruption).toHaveBeenCalledOnce()
    expect(getLogView).toHaveBeenCalledWith(expect.objectContaining({ refresh: true }))
    await waitFor(() => expect(screen.queryByText(/Archiving was interrupted/)).toBeNull())
    expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'New entry' }))
  })

  it('shows failures of the notice actions in the error area and keeps the notice', async () => {
    vi.mocked(openArchiveFolder).mockRejectedValue(
      commandError('archiveIo', { path: '/logs/archive', detail: 'no file manager' }),
    )
    vi.mocked(dismissArchiveInterruption).mockRejectedValue(
      commandError('archiveIo', { path: '/logs/archive', detail: 'cannot remove the note' }),
    )
    const { user } = await setup(
      logView({ archiveEnabled: true, archiveInterrupted: '/logs/archive/timelog-backup.txt' }),
    )
    await user.click(screen.getByRole('button', { name: 'Open archive folder' }))
    expect((await screen.findByText(/no file manager/)).getAttribute('role')).toBe('alert')
    await user.click(screen.getByRole('button', { name: 'Dismiss' }))
    expect(await screen.findByText(/cannot remove the note/)).toBeTruthy()
    expect(screen.queryByText(/no file manager/)).toBeNull()
    expect(screen.getByText(/Archiving was interrupted/)).toBeTruthy()
  })

  it('shows the interruption notice in German', async () => {
    await setup(
      logView({ archiveInterrupted: '/logs/archive/timelog-backup.txt' }),
      settingsStatus({ language: 'de' }),
    )
    const notice = screen.getByText(/Das Archivieren wurde unterbrochen/).closest('.banner-error')
    expect(notice?.textContent).toContain('/logs/archive/timelog-backup.txt')
    const inside = within(notice as HTMLElement)
    expect(inside.getByRole('button', { name: 'Archivordner öffnen' })).toBeTruthy()
    expect(inside.getByRole('button', { name: 'Ausblenden' })).toBeTruthy()
  })
})

it('applies saved preferences immediately and restores focus without clearing either text field', async () => {
  vi.mocked(onLogChanged).mockResolvedValue(stopLogChanged)
  vi.mocked(onWindowFocus).mockResolvedValue(stopWindowFocus)
  vi.mocked(getSuggestions).mockResolvedValue([])
  vi.mocked(getFooter).mockResolvedValue(footerView())
  vi.mocked(getDesktopPlatform).mockResolvedValue('linux')
  vi.mocked(getPreferences).mockResolvedValue(preferences())
  const { user } = await setup()
  await user.type(screen.getByRole('searchbox', { name: 'Search' }), 'Review')
  await user.type(screen.getByRole('combobox', { name: 'New entry' }), 'Draft')
  await chooseMenu(user, 'Settings…')
  const dialog = within(screen.getByRole('dialog', { name: 'Settings' }))
  await dialog.findByRole('spinbutton', { name: 'Work per day (hours)' })
  await user.selectOptions(dialog.getByRole('combobox', { name: 'Language' }), 'de')
  await user.selectOptions(dialog.getByRole('combobox', { name: 'Default view' }), 'grouped')
  const changed = preferences({ language: 'de', detailLevel: 'grouped' })
  changed.revision = 2
  changed.status.language = 'de'
  const pending = deferred<typeof changed>()
  vi.mocked(savePreferences).mockReturnValue(pending.promise)
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  vi.mocked(getLogView).mockResolvedValue(
    logView({ detail: 'grouped', logPath: '/logs/other.log' }),
  )
  vi.mocked(getFooter).mockResolvedValue(footerView({ atOffice: null, timeLeft: null }))
  await act(async () => pending.resolve(changed))
  expect(savePreferences).toHaveBeenCalledExactlyOnceWith(
    1,
    expect.objectContaining({ language: 'de', detailLevel: 'grouped' }),
  )
  expect(document.documentElement.lang).toBe('de')
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menü' }))
  expect(screen.getByRole<HTMLInputElement>('searchbox', { name: 'Suchen' }).value).toBe('Review')
  expect(screen.getByRole<HTMLInputElement>('combobox', { name: 'Neuer Eintrag' }).value).toBe(
    'Draft',
  )
  expect(screen.getByRole<HTMLSelectElement>('combobox', { name: 'Ansicht' }).value).toBe('grouped')
  expect(await screen.findByText(/Arbeit: 2 h 0 min/)).toBeTruthy()
  expect(screen.queryByText(/Verbleibende Arbeitszeit/)).toBeNull()
  expect(getLogView).toHaveBeenLastCalledWith(
    expect.objectContaining({ query: 'Review', detail: null, refresh: true }),
  )
  expect(await screen.findByText('Einstellungen gespeichert.')).toBeTruthy()
})

it('opens Settings from the native application menu', async () => {
  vi.mocked(onLogChanged).mockResolvedValue(stopLogChanged)
  vi.mocked(onWindowFocus).mockResolvedValue(stopWindowFocus)
  vi.mocked(getFooter).mockResolvedValue(footerView())
  vi.mocked(getPreferences).mockResolvedValue(preferences())
  vi.mocked(getDesktopPlatform).mockResolvedValue('linux')
  await setup()
  const [[choose]] = vi.mocked(onMenuAction).mock.calls
  await act(async () => choose('settings'))
  expect(await screen.findByRole('dialog', { name: 'Settings' })).toBeTruthy()
})

describe('MainWindow shortcuts', () => {
  beforeEach(() => {
    vi.mocked(onLogChanged).mockResolvedValue(stopLogChanged)
    vi.mocked(onWindowFocus).mockResolvedValue(stopWindowFocus)
    vi.mocked(getSuggestions).mockResolvedValue([])
    vi.mocked(getFooter).mockResolvedValue(footerView())
    vi.mocked(getPreferences).mockResolvedValue(preferences())
    vi.mocked(openInEditor).mockResolvedValue(undefined)
  })

  const entryField = () => screen.getByRole<HTMLInputElement>('combobox', { name: 'New entry' })

  it.each([
    ['1', { detail: 'chronological' }],
    ['2', { detail: 'grouped' }],
    ['3', { detail: 'summary' }],
    ['4', { period: 'day' }],
    ['5', { period: 'week' }],
    ['6', { period: 'month' }],
  ])('alt_%s_chooses_the_view_from_the_entry_field', async (digit, request) => {
    const { user } = await setup()
    await user.type(entryField(), 'half typed')
    await user.keyboard(`{Alt>}${digit}{/Alt}`)
    await waitFor(() =>
      expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining(request)),
    )
    expect(entryField().value).toBe('half typed')
    expect(document.activeElement).toBe(entryField())
  })

  it.each(['linux', 'windows'] as const)(
    'navigates from entry and search on %s',
    async (platform) => {
      vi.mocked(getDesktopPlatform).mockResolvedValue(platform)
      const { user } = await setup()
      const search = screen.getByRole<HTMLInputElement>('searchbox')
      await user.type(entryField(), 'Review')
      await user.type(search, 'Review')
      for (const period of ['day', 'week', 'month']) {
        await user.selectOptions(screen.getByRole('combobox', { name: 'Period' }), period)
        for (const field of [entryField(), search]) {
          field.focus()
          field.setSelectionRange(1, 4)
          for (const [key, name] of [
            ['ArrowLeft', 'Previous ' + period],
            ['ArrowRight', 'Next ' + period],
            ['Home', 'Today'],
          ]) {
            const before = vi.mocked(getLogView).mock.calls.length
            await user.keyboard(`{Alt>}{${key}}{/Alt}`)
            expect(getLogView).toHaveBeenCalledTimes(before + 1)
            expect(document.activeElement).toBe(field)
            expect([field.value, field.selectionStart, field.selectionEnd]).toEqual([
              'Review',
              1,
              4,
            ])
            const request = vi.mocked(getLogView).mock.lastCall
            expect(request?.[0]).toMatchObject({ period, query: 'Review' })
            await user.click(screen.getByRole('button', { name }))
            expect(getLogView).toHaveBeenCalledTimes(before + 2)
            expect(vi.mocked(getLogView).mock.lastCall).toEqual(request)
          }
        }
      }
    },
  )

  it('leaves navigation to the input method when WebKit reports key code 229', async () => {
    await setup()
    const before = vi.mocked(getLogView).mock.calls.length
    expect(
      fireEvent.keyDown(entryField(), {
        key: 'ArrowLeft',
        keyCode: 229,
        altKey: true,
        isComposing: false,
      }),
    ).toBe(true)
    expect(getLogView).toHaveBeenCalledTimes(before)
  })

  it('consumes unavailable next', async () => {
    const { user } = await setup(logView({ nextDate: null }))
    const field = entryField()
    await user.type(field, 'Review')
    field.setSelectionRange(1, 4)
    const before = vi.mocked(getLogView).mock.calls.length
    expect(fireEvent.keyDown(field, { key: 'ArrowRight', altKey: true, cancelable: true })).toBe(
      false,
    )
    expect(getLogView).toHaveBeenCalledTimes(before)
    expect(document.activeElement).toBe(field)
    expect([field.selectionStart, field.selectionEnd]).toEqual([1, 4])
  })

  it.each([
    'Settings…',
    'Archive old entries…',
    'Reports…',
    'About rs-timelog',
    'Keyboard shortcuts',
  ])('blocks window keys in every dialog — %s', async (item) => {
    vi.mocked(quitApp).mockResolvedValue(undefined)
    vi.mocked(getArchivePreview).mockResolvedValue({
      kind: 'nothingDue',
      oldestKept: { year: 2026, month: 10 },
      folder: '/logs/archive',
    })
    const { user } = await setup(logView({ archiveEnabled: true }))
    await chooseMenu(user, item)
    expect(screen.getByRole('dialog')).toBeTruthy()
    const before = vi.mocked(getLogView).mock.calls.length
    await user.keyboard('{Control>}qe{/Control}{Alt>}{ArrowLeft}{/Alt}')
    expect(quitApp).not.toHaveBeenCalled()
    expect(openInEditor).not.toHaveBeenCalled()
    expect(getLogView).toHaveBeenCalledTimes(before)
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it.each(['en', 'de'] as const)(
    'shows the navigation restriction only on macOS in %s',
    async (language) => {
      const note =
        language === 'en'
          ? 'Navigation keys work while the focus is outside a text field.'
          : 'Die Tasten zum Blättern wirken, solange kein Textfeld den Fokus hat.'
      for (const platform of ['macos', 'linux', 'windows'] as const) {
        vi.mocked(getDesktopPlatform).mockResolvedValue(platform)
        const { user, unmount } = await setup(sample, settingsStatus({ language }))
        await user.keyboard(platform === 'macos' ? '{Meta>}?{/Meta}' : '{Control>}?{/Control}')
        expect(!!within(screen.getByRole('dialog')).queryByText(note)).toBe(platform === 'macos')
        unmount()
      }
    },
  )

  it('reload keeps Settings open and returns to search', async () => {
    vi.mocked(reloadPreferences).mockResolvedValue({
      ...preferences({ name: 'On disk' }),
      revision: 2,
    })
    const { user } = await setup()
    const old = screen.getByRole('searchbox')
    await user.type(old, 'Review')
    await user.keyboard('{Control>}p{/Control}')
    const dialog = screen.getByRole('dialog')
    await within(dialog).findByRole('textbox', { name: 'Name in reports' })
    await user.click(within(dialog).getByRole('button', { name: 'Reload settings' }))
    expect(await within(dialog).findByDisplayValue('On disk')).toBeTruthy()
    expect(dialog.contains(document.activeElement)).toBe(true)
    await user.keyboard('{Escape}')
    const search = screen.getByRole('searchbox', { name: 'Search' })
    expect(search).not.toBe(old)
    expect(document.activeElement).toBe(search)
    expect(getLogView).toHaveBeenLastCalledWith({
      date: null,
      period: 'day',
      detail: null,
      query: 'Review',
      refresh: true,
    })
    expect(screen.queryByText('Settings saved.')).toBeNull()
  })

  it('late open cannot replace the reopened form', async () => {
    const first = deferred<Preferences>()
    const second = deferred<Preferences>()
    vi.mocked(getPreferences).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise)
    const { user } = await setup()
    await chooseMenu(user, 'Settings…')
    await user.keyboard('{Escape}')
    await chooseMenu(user, 'Settings…')
    await act(async () => second.resolve({ ...preferences(), revision: 2 }))
    const name = screen.getByRole<HTMLInputElement>('textbox', { name: 'Name in reports' })
    await user.type(name, 'My draft')
    await act(async () => first.resolve(preferences({ name: 'Old' })))
    expect(name.value).toBe('My draft')
  })

  it('ctrl_f_goes_to_the_search_and_ctrl_l_back_to_the_entry_field', async () => {
    const { user } = await setup()
    const search = screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search' })
    await user.type(search, 'Review')
    entryField().focus()
    await user.keyboard('{Control>}f{/Control}')
    expect(document.activeElement).toBe(search)
    expect([search.selectionStart, search.selectionEnd]).toEqual([0, 6])
    await user.keyboard('{Control>}l{/Control}')
    expect(document.activeElement).toBe(entryField())
  })

  it('ctrl_e_opens_the_editor', async () => {
    const { user } = await setup()
    await user.keyboard('{Control>}e{/Control}')
    expect(openInEditor).toHaveBeenCalledOnce()
    expect(document.activeElement).toBe(entryField())
  })

  it.each([
    ['d', 'Reports'],
    ['p', 'Settings'],
    ['{Shift>}?{/Shift}', 'Keyboard shortcuts'],
  ])('ctrl_%s_opens_%s_and_hands_the_focus_back', async (key, name) => {
    const { user } = await setup()
    entryField().focus()
    await user.keyboard(`{Control>}${key}{/Control}`)
    const dialog = await screen.findByRole('dialog', { name })
    // No shortcut acts while a dialog is open.
    await user.keyboard('{Control>}e{/Control}')
    expect(openInEditor).not.toHaveBeenCalled()
    await act(async () => fireEvent.keyDown(dialog, { key: 'Escape' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(document.activeElement).toBe(entryField())
  })

  it('f10_opens_and_closes_the_menu', async () => {
    const { user } = await setup()
    const button = screen.getByRole('button', { name: 'Menu' })
    await user.keyboard('{F10}')
    expect(screen.getByRole('menu', { name: 'Menu' })).toBeTruthy()
    expect(document.activeElement?.getAttribute('role')).toBe('menuitem')
    await user.keyboard('{F10}')
    expect(screen.queryByRole('menu')).toBeNull()
    expect(document.activeElement).toBe(button)
  })

  it('a_shortcut_closes_the_open_menu_first', async () => {
    const { user } = await setup()
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    await user.keyboard('{Control>}e{/Control}')
    expect(screen.queryByRole('menu')).toBeNull()
    expect(openInEditor).toHaveBeenCalledOnce()
  })

  it('shows_the_shortcuts_in_the_menu_and_lists_them_in_a_dialog', async () => {
    const { user } = await setup()
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    const shortcut = (name: string) =>
      screen.getByRole('menuitem', { name }).querySelector('kbd')?.textContent
    expect(shortcut('Open in editor')).toBe('Ctrl+E')
    expect(shortcut('Reports…')).toBe('Ctrl+D')
    expect(shortcut('Settings…')).toBe('Ctrl+P')
    expect(shortcut('Keyboard shortcuts')).toBe('Ctrl+?')
    await user.click(screen.getByRole('menuitem', { name: 'Keyboard shortcuts' }))
    const dialog = await screen.findByRole('dialog', { name: 'Keyboard shortcuts' })
    const row = (name: string) =>
      within(dialog).getByRole('rowheader', { name }).nextElementSibling?.textContent
    expect(row('Grouped by title')).toBe('Alt+2')
    expect(row('Month')).toBe('Alt+6')
    expect(row('Previous period')).toBe('Alt+←')
    expect(row('Open the menu')).toBe('F10')
    expect(row('Quit rs-timelog')).toBe('Ctrl+Q')
    await user.click(within(dialog).getByRole('button', { name: 'Close' }))
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))
  })

  it('lists_the_shortcuts_in_german', async () => {
    const { user } = await setup(logView(), settingsStatus({ language: 'de' }))
    await user.keyboard('{Control>}{Shift>}?{/Shift}{/Control}')
    const dialog = await screen.findByRole('dialog', { name: 'Tastenkürzel' })
    const row = (name: string) =>
      within(dialog).getByRole('rowheader', { name }).nextElementSibling?.textContent
    expect(row('Suchen')).toBe('Strg+F')
    expect(row('Zurück zu heute')).toBe('Alt+Pos1')
  })

  it('uses_command_on_macos', async () => {
    vi.mocked(getDesktopPlatform).mockResolvedValue('macos')
    const { user } = await setup()
    await user.type(entryField(), 'x')
    const calls = vi.mocked(getLogView).mock.calls.length
    // Option with a digit types a character on a Mac.
    await user.keyboard('{Alt>}2{/Alt}')
    await user.keyboard('{Control>}e{/Control}')
    expect(vi.mocked(getLogView).mock.calls.length).toBe(calls)
    expect(openInEditor).not.toHaveBeenCalled()
    await user.keyboard('{Meta>}2{/Meta}')
    await waitFor(() =>
      expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ detail: 'grouped' })),
    )
    await user.keyboard('{Meta>}e{/Meta}')
    expect(openInEditor).toHaveBeenCalledOnce()
    // Cmd+, belongs to the native menu bar.
    await user.keyboard('{Meta>},{/Meta}')
    await user.keyboard('{F10}')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.queryByRole('menu')).toBeNull()
    await user.keyboard('{Meta>}{Shift>}?{/Shift}{/Meta}')
    const dialog = await screen.findByRole('dialog', { name: 'Keyboard shortcuts' })
    const row = (name: string) =>
      within(dialog).queryByRole('rowheader', { name })?.nextElementSibling?.textContent
    expect(row('Grouped by title')).toBe('⌘2')
    expect(row('Settings')).toBe('⌘,')
    expect(row('Previous period')).toBe('⌥←')
    expect(row('Quit rs-timelog')).toBe('⌘Q')
    expect(row('Open the menu')).toBeUndefined()
  })
})
