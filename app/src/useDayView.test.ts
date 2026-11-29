import { act, renderHook, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { addEntry, getDayView } from './api'
import type { AddEntryResult } from './bindings/AddEntryResult'
import type { DayView } from './bindings/DayView'
import { dayView, deferred } from './testData'
import { useDayView } from './useDayView'

vi.mock('./api')

const today = dayView()
const yesterday = dayView({
  date: '2026-11-25',
  prevDate: '2026-11-24',
  nextDate: '2026-11-26',
  isToday: false,
})
const tomorrow = dayView({
  date: '2026-11-27',
  prevDate: '2026-11-26',
  nextDate: '2026-11-28',
})
/** Today with the entry that has just been added. */
const added = dayView({
  entries: [{ line: 1, time: '09:30', durationMinutes: 30, text: 'added', kind: 'work' }],
})

/** Answers as the Rust side would on the 26th. */
function onThe26th(date?: string): Promise<DayView> {
  return Promise.resolve(date === yesterday.date ? yesterday : today)
}

/** Renders the hook and waits for the first view. */
async function setup() {
  const hook = renderHook(() => useDayView())
  await waitFor(() => expect(hook.result.current.view).not.toBeNull())
  return hook.result
}

describe('useDayView', () => {
  beforeEach(() => {
    vi.mocked(getDayView).mockImplementation(onThe26th)
    vi.mocked(addEntry).mockResolvedValue({ view: added, problem: null })
  })

  it('starts with today', async () => {
    const result = await setup()
    expect(getDayView).toHaveBeenCalledExactlyOnceWith(undefined)
    expect(result.current.view).toEqual(today)
  })

  it('follows today when reloading, also over midnight', async () => {
    const result = await setup()
    vi.mocked(getDayView).mockResolvedValue(tomorrow)
    await act(() => result.current.reload())
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
    expect(result.current.view).toEqual(tomorrow)
  })

  it('stays on another day when reloading', async () => {
    const result = await setup()
    await act(() => result.current.show(yesterday.date))
    await act(() => result.current.reload())
    expect(getDayView).toHaveBeenCalledTimes(3)
    expect(getDayView).toHaveBeenLastCalledWith(yesterday.date)
    expect(result.current.view).toEqual(yesterday)
  })

  it('follows again after going back onto today', async () => {
    const result = await setup()
    await act(() => result.current.show(yesterday.date))
    await act(() => result.current.show(yesterday.nextDate))
    expect(getDayView).toHaveBeenLastCalledWith(today.date)
    await act(() => result.current.reload())
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('follows again after asking for today', async () => {
    const result = await setup()
    await act(() => result.current.show(yesterday.date))
    await act(() => result.current.show())
    await act(() => result.current.reload())
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('shows today and follows it after adding an entry on another day', async () => {
    const result = await setup()
    await act(() => result.current.show(yesterday.date))
    await act(() => result.current.add('Mail'))
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(result.current.view).toEqual(added)
    await act(() => result.current.reload())
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('reloads the day just asked for even before it has arrived', async () => {
    const result = await setup()
    vi.mocked(getDayView).mockReturnValueOnce(deferred<DayView>().promise)
    act(() => void result.current.show(yesterday.date))
    await act(() => result.current.reload())
    expect(getDayView).toHaveBeenLastCalledWith(yesterday.date)
    expect(result.current.view).toEqual(yesterday)
  })

  it('does not let an older response overwrite a newer one', async () => {
    const result = await setup()
    const slow = deferred<DayView>()
    vi.mocked(getDayView).mockReturnValueOnce(slow.promise)
    act(() => void result.current.show(yesterday.date))
    await act(() => result.current.show())
    await act(async () => slow.resolve(yesterday))
    expect(result.current.view).toEqual(today)
    // Nor does it change which day is followed.
    await act(() => result.current.reload())
    expect(getDayView).toHaveBeenLastCalledWith(undefined)
  })

  it('ignores the failure of an older request', async () => {
    const result = await setup()
    const slow = deferred<DayView>()
    vi.mocked(getDayView).mockReturnValueOnce(slow.promise)
    act(() => void result.current.show(yesterday.date))
    await act(() => result.current.show())
    await act(async () => slow.reject({ kind: 'io', message: 'too late' }))
    expect(result.current.error).toBeNull()
  })

  it('does not let a reload from before an entry overwrite the entry', async () => {
    const result = await setup()
    const slow = deferred<DayView>()
    vi.mocked(getDayView).mockReturnValueOnce(slow.promise)
    // The reload starts while the entry is being added and answers last.
    const adding = deferred<AddEntryResult>()
    vi.mocked(addEntry).mockReturnValue(adding.promise)
    let add!: Promise<void>
    act(() => {
      add = result.current.add('Mail')
      void result.current.reload()
    })
    await act(async () => {
      adding.resolve({ view: added, problem: null })
      await add
    })
    await act(async () => slow.resolve(today))
    expect(result.current.view).toEqual(added)
  })

  it('stays on a day chosen while an entry was being added, and reads it again', async () => {
    const result = await setup()
    const adding = deferred<AddEntryResult>()
    vi.mocked(addEntry).mockReturnValue(adding.promise)
    let add!: Promise<void>
    act(() => void (add = result.current.add('Mail')))
    await act(() => result.current.show(yesterday.date))
    await act(async () => {
      adding.resolve({ view: added, problem: null })
      await add
    })
    expect(result.current.view).toEqual(yesterday)
    // Once for the start, once for the choice, once after the entry.
    expect(getDayView).toHaveBeenCalledTimes(3)
    expect(getDayView).toHaveBeenLastCalledWith(yesterday.date)
  })

  it('passes the failure to add an entry on and keeps the view', async () => {
    const result = await setup()
    const failure = { kind: 'io', message: 'disk full' }
    vi.mocked(addEntry).mockRejectedValue(failure)
    await act(() => expect(result.current.add('Mail')).rejects.toBe(failure))
    expect(result.current.view).toEqual(today)
    expect(result.current.error).toBeNull()
  })

  it('clears_and_reports_when_the_entry_was_added_but_not_read_again', async () => {
    const result = await setup()
    const problem = 'The entry was added, but /logs/timelog.txt could not be read again: denied'
    vi.mocked(addEntry).mockResolvedValue({ view: null, problem })
    // Resolves: the entry is in the file, so it must not be entered again.
    await act(() => result.current.add('Mail'))
    expect(result.current.addProblem).toBe(problem)
    expect(result.current.error).toBeNull()
    expect(result.current.view).toEqual(today)
    // Reading the day again, which the entry itself causes, does not remove it.
    await act(() => result.current.reload())
    expect(result.current.addProblem).toBe(problem)
  })

  it('shows_the_new_view_along_with_a_problem_that_came_with_it', async () => {
    const result = await setup()
    const problem = 'The entry was added to /logs/timelog.txt, but the system could not confirm it'
    vi.mocked(addEntry).mockResolvedValue({ view: added, problem })
    await act(() => result.current.add('Mail'))
    expect(result.current.view).toEqual(added)
    expect(result.current.addProblem).toBe(problem)
    expect(result.current.error).toBeNull()
    // Neither a successful read nor another day removes it.
    await act(() => result.current.reload())
    await act(() => result.current.show(yesterday.date))
    expect(result.current.addProblem).toBe(problem)
  })

  it('removes_the_problem_with_the_next_add_whether_it_succeeds_or_fails', async () => {
    const result = await setup()
    const problem = 'The entry was added to /logs/timelog.txt, but the system could not confirm it'
    vi.mocked(addEntry).mockResolvedValueOnce({ view: added, problem })
    await act(() => result.current.add('Mail'))
    expect(result.current.addProblem).toBe(problem)

    vi.mocked(addEntry).mockResolvedValueOnce({ view: added, problem: null })
    await act(() => result.current.add('Next'))
    expect(result.current.addProblem).toBeNull()

    vi.mocked(addEntry).mockResolvedValueOnce({ view: added, problem })
    await act(() => result.current.add('Again'))
    expect(result.current.addProblem).toBe(problem)
    const failure = { kind: 'io', message: 'disk full' }
    vi.mocked(addEntry).mockRejectedValueOnce(failure)
    await act(() => expect(result.current.add('Last')).rejects.toBe(failure))
    expect(result.current.addProblem).toBeNull()
  })

  it('reports_a_problem_also_when_the_user_has_moved_on_while_adding', async () => {
    const result = await setup()
    const adding = deferred<AddEntryResult>()
    vi.mocked(addEntry).mockReturnValue(adding.promise)
    let add!: Promise<void>
    act(() => void (add = result.current.add('Mail')))
    await act(() => result.current.show(yesterday.date))
    const problem = 'The entry was added, but /logs/timelog.txt could not be read again: denied'
    await act(async () => {
      adding.resolve({ view: null, problem })
      await add
    })
    expect(result.current.view).toEqual(yesterday)
    expect(result.current.addProblem).toBe(problem)
  })

  it('keeps the view and tells why a reload failed until one succeeds', async () => {
    const result = await setup()
    vi.mocked(getDayView).mockRejectedValueOnce({ kind: 'io', message: 'unreadable' })
    await act(() => result.current.reload())
    expect(result.current.error).toBe('unreadable')
    expect(result.current.view).toEqual(today)
    await act(() => result.current.reload())
    expect(result.current.error).toBeNull()
  })
})
