import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { addEntry, getDayView } from '../api'
import type { DayView } from '../bindings/DayView'
import { dayView } from '../testData'
import { MainWindow } from './MainWindow'

vi.mock('../api')

const sample = dayView({
  entries: [
    { line: 3, time: '08:30', durationMinutes: null, text: 'arrived', kind: 'work' },
    { line: 4, time: '09:15', durationMinutes: 45, text: 'Projekt A: Review', kind: 'work' },
    { line: 5, time: '09:35', durationMinutes: 20, text: 'Kaffee **', kind: 'slack' },
  ],
  totals: { workMinutes: 120, slackMinutes: 20 },
})

/** Renders the window showing `view` and waits until it does. */
async function setup(view: DayView = sample) {
  vi.mocked(getDayView).mockResolvedValue(view)
  const user = userEvent.setup()
  render(<MainWindow />)
  await screen.findByRole('heading', { name: view.date })
  return { user }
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

  it('shows the totals of the day below', async () => {
    await setup()
    const footer = screen.getByRole('contentinfo')
    expect(within(footer).getByText('Work 2:00')).toBeTruthy()
    expect(within(footer).getByText('Slacking 0:20')).toBeTruthy()
  })

  it('shows no banner when all is well', async () => {
    await setup()
    expect(screen.queryByRole('alert')).toBeNull()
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

  it('warns about an invalid settings file', async () => {
    await setup(dayView({ settingsError: '/config/settings.toml: expected a number' }))
    expect(screen.getByRole('alert').textContent).toBe(
      'Settings file is invalid – using defaults: /config/settings.toml: expected a number',
    )
  })

  it('goes to the neighbouring days and back to today', async () => {
    const { user } = await setup()
    await user.click(screen.getByRole('button', { name: 'Previous day' }))
    expect(getDayView).toHaveBeenLastCalledWith('2026-11-25')
    await user.click(screen.getByRole('button', { name: 'Next day' }))
    expect(getDayView).toHaveBeenLastCalledWith('2026-11-27')
    await user.click(screen.getByRole('button', { name: 'Today' }))
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
    expect(getDayView).toHaveBeenCalledTimes(4)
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
    vi.mocked(addEntry).mockResolvedValue(
      dayView({
        entries: [{ line: 6, time: '10:00', durationMinutes: 25, text: 'Mail', kind: 'work' }],
        totals: { workMinutes: 145, slackMinutes: 20 },
      }),
    )
    await user.type(screen.getByRole('textbox', { name: 'New entry' }), 'Mail{Enter}')
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(rows()).toEqual([['10:00', '0:25', 'Mail']])
    expect(screen.getByText('Work 2:25')).toBeTruthy()
  })

  it('says why the log file cannot be shown', async () => {
    vi.mocked(getDayView).mockRejectedValue({
      kind: 'io',
      message: 'Could not read /logs/timelog.txt: denied',
    })
    render(<MainWindow />)
    expect((await screen.findByRole('alert')).textContent).toBe(
      'Could not read /logs/timelog.txt: denied',
    )
    // Asking for today again is still possible.
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Today' }).disabled).toBe(false)
  })
})
