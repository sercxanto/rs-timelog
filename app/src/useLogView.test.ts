import { useState } from 'react'
import { act, renderHook } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { addEntry, getLogView } from './api'
import type { AddEntryResult } from './bindings/AddEntryResult'
import type { LogView } from './bindings/LogView'
import type { LogViewRequest } from './bindings/LogViewRequest'
import { commandError, deferred, logView } from './testData'
import { type AppendProblem, useLogView } from './useLogView'

vi.mock('./api')

const today = logView()
const yesterday = logView({
  anchorDate: '2026-11-25',
  previousDate: '2026-11-24',
  nextDate: '2026-11-26',
  followsToday: false,
})
const tomorrow = logView({
  anchorDate: '2026-11-27',
  previousDate: '2026-11-26',
  nextDate: '2026-11-28',
})
/** Today with the entry that has just been added. */
const added = logView({
  entries: [
    {
      line: 1,
      startTime: '09:00',
      time: '09:30',
      durationMinutes: 30,
      text: 'added',
      kind: 'work',
    },
  ],
})
const notReread: AddEntryResult['warnings'][number] = {
  code: 'appendWrittenNotReread',
  path: '/logs/timelog.txt',
  detail: 'denied',
  value: null,
  field: null,
}
const notSynced = { ...notReread, code: 'appendWrittenNotSynced' } as const

/** Answers as the Rust side would on the 26th. */
function onThe26th({ date }: LogViewRequest): Promise<LogView> {
  return Promise.resolve(date === yesterday.anchorDate ? yesterday : today)
}

function useViewWithAppendStatus() {
  const [addProblem, setAddProblem] = useState<AppendProblem | null>(null)
  return { ...useLogView(setAddProblem), addProblem }
}

/** Renders the hook and waits for the first view. */
async function setup() {
  const hook = renderHook(useViewWithAppendStatus)
  await act(() => hook.result.current.reload())
  return hook.result
}

describe('useLogView', () => {
  beforeEach(() => {
    vi.mocked(getLogView).mockImplementation(onThe26th)
    vi.mocked(addEntry).mockResolvedValue({ warnings: [] })
  })

  it('mount_does_not_read', () => {
    renderHook(useViewWithAppendStatus)
    expect(getLogView).not.toHaveBeenCalled()
  })

  it.each([
    ['successful_search_after_failed_refresh_clears_the_error', true],
    ['failed_search_after_failed_refresh_keeps_the_view', false],
  ] as const)('%s', async (_name, succeeds) => {
    const result = await setup()
    const refresh = deferred<LogView>()
    const failure = commandError('readLog', { path: '/l' })
    vi.mocked(getLogView).mockReturnValueOnce(refresh.promise)
    if (succeeds) vi.mocked(getLogView).mockResolvedValueOnce(added)
    else vi.mocked(getLogView).mockRejectedValueOnce(failure)

    await act(async () => {
      const reload = result.current.reload()
      const search = result.current.select({ query: 'Mail' })
      expect(getLogView).toHaveBeenCalledTimes(2)
      refresh.reject(failure)
      await Promise.all([reload, search])
    })
    expect(getLogView).toHaveBeenLastCalledWith(
      expect.objectContaining({ query: 'Mail', refresh: false }),
    )
    expect(result.current.view).toEqual(succeeds ? added : today)
    expect(result.current.error).toBe(succeeds ? null : 'Could not read /l.')
  })

  it('starts with today', async () => {
    const result = await setup()
    expect(getLogView).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ date: null }))
    expect(result.current.view).toEqual(today)
  })

  it('follows today when reloading, also over midnight', async () => {
    const result = await setup()
    vi.mocked(getLogView).mockResolvedValue(tomorrow)
    await act(() => result.current.reload())
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
    expect(result.current.view).toEqual(tomorrow)
  })

  it('stays on another day when reloading', async () => {
    const result = await setup()
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    await act(() => result.current.reload())
    expect(getLogView).toHaveBeenCalledTimes(3)
    expect(getLogView).toHaveBeenLastCalledWith(
      expect.objectContaining({ date: yesterday.anchorDate }),
    )
    expect(result.current.view).toEqual(yesterday)
  })

  it('follows again after going back onto today', async () => {
    const result = await setup()
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    await act(() => result.current.select({ date: yesterday.nextDate }))
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: today.anchorDate }))
    await act(() => result.current.reload())
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
  })

  it('follows again after asking for today', async () => {
    const result = await setup()
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    await act(() => result.current.select({ date: null }))
    await act(() => result.current.reload())
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
  })

  it('shows today and follows it after adding an entry on another day', async () => {
    const result = await setup()
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    vi.mocked(getLogView).mockResolvedValue(added)
    await act(() => result.current.add('Mail'))
    expect(addEntry).toHaveBeenCalledExactlyOnceWith('Mail')
    expect(result.current.view).toEqual(added)
    await act(() => result.current.reload())
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
  })

  it('reloads the day just asked for even before it has arrived', async () => {
    const result = await setup()
    vi.mocked(getLogView).mockReturnValueOnce(deferred<LogView>().promise)
    act(() => void result.current.select({ date: yesterday.anchorDate }))
    await act(() => result.current.reload())
    expect(getLogView).toHaveBeenLastCalledWith(
      expect.objectContaining({ date: yesterday.anchorDate }),
    )
    expect(result.current.view).toEqual(yesterday)
  })

  it('does not let an older response overwrite a newer one', async () => {
    const result = await setup()
    const slow = deferred<LogView>()
    vi.mocked(getLogView).mockReturnValueOnce(slow.promise)
    act(() => void result.current.select({ date: yesterday.anchorDate }))
    await act(() => result.current.select({ date: null }))
    await act(async () => slow.resolve(yesterday))
    expect(result.current.view).toEqual(today)
    // Nor does it change which day is followed.
    await act(() => result.current.reload())
    expect(getLogView).toHaveBeenLastCalledWith(expect.objectContaining({ date: null }))
  })

  it('ignores the failure of an older request', async () => {
    const result = await setup()
    const slow = deferred<LogView>()
    vi.mocked(getLogView).mockReturnValueOnce(slow.promise)
    act(() => void result.current.select({ date: yesterday.anchorDate }))
    await act(() => result.current.select({ date: null }))
    await act(async () => slow.reject(commandError('readLog', { path: '/l', detail: 'too late' })))
    expect(result.current.error).toBeNull()
  })

  it('does not let a reload from before an entry overwrite the entry', async () => {
    const result = await setup()
    const slow = deferred<LogView>()
    vi.mocked(getLogView).mockReturnValueOnce(slow.promise)
    // The reload starts while the entry is being added and answers last.
    const adding = deferred<AddEntryResult>()
    vi.mocked(addEntry).mockReturnValue(adding.promise)
    let add!: Promise<void>
    act(() => {
      add = result.current.add('Mail')
      void result.current.reload()
    })
    await act(async () => {
      vi.mocked(getLogView).mockResolvedValue(added)
      adding.resolve({ warnings: [] })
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
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    await act(async () => {
      adding.resolve({ warnings: [] })
      await add
    })
    expect(result.current.view).toEqual(yesterday)
    // Once for the start, once for the choice, once after the entry.
    expect(getLogView).toHaveBeenCalledTimes(3)
    expect(getLogView).toHaveBeenLastCalledWith(
      expect.objectContaining({ date: yesterday.anchorDate }),
    )
  })

  it('passes the failure to add an entry on and keeps the view', async () => {
    const result = await setup()
    const failure = commandError('appendNotWritten', {
      path: '/logs/timelog.txt',
      detail: 'disk full',
    })
    vi.mocked(addEntry).mockRejectedValue(failure)
    await act(() => expect(result.current.add('Mail')).rejects.toBe(failure))
    expect(result.current.view).toEqual(today)
    expect(result.current.error).toBeNull()
  })

  it('loads today immediately after a failed read-back and keeps the warning', async () => {
    const result = await setup()
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    vi.mocked(addEntry).mockResolvedValueOnce({ warnings: [notReread] })
    vi.mocked(getLogView).mockResolvedValueOnce(added)
    await act(() => result.current.add('Mail'))
    expect(result.current.addProblem).toEqual([notReread])
    expect(result.current.selection.date).toBeNull()
    expect(getLogView).toHaveBeenLastCalledWith(
      expect.objectContaining({ date: null, refresh: false }),
    )
    expect(result.current.view).toEqual(added)
    expect(result.current.error).toBeNull()
  })

  it('keeps the warning beside a second read failure until the next add', async () => {
    const result = await setup()
    vi.mocked(addEntry).mockResolvedValueOnce({ warnings: [notReread] })
    vi.mocked(getLogView).mockRejectedValueOnce(
      commandError('readLog', { path: '/logs/timelog.txt' }),
    )
    await act(() => result.current.add('Mail'))
    expect(result.current.error).toBe('Could not read /logs/timelog.txt.')
    expect(result.current.addProblem).toEqual([notReread])
    expect(result.current.view).toEqual(today)

    await act(() => result.current.add('Next'))
    expect(result.current.addProblem).toBeNull()
    expect(result.current.error).toBeNull()
  })

  it('keeps warnings across navigation but clears them even if the next add fails', async () => {
    const result = await setup()
    const warnings = [notReread, notSynced]
    vi.mocked(addEntry).mockResolvedValueOnce({ warnings })
    await act(() => result.current.add('Mail'))
    await act(() => result.current.reload())
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    expect(result.current.addProblem).toEqual(warnings)
    const failure = commandError('appendNotWritten', {
      path: '/logs/timelog.txt',
      detail: 'disk full',
    })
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
    await act(() => result.current.select({ date: yesterday.anchorDate }))
    await act(async () => {
      adding.resolve({ warnings: [notReread] })
      await add
    })
    expect(result.current.view).toEqual(yesterday)
    expect(result.current.addProblem).toEqual([notReread])
    expect(getLogView).toHaveBeenLastCalledWith(
      expect.objectContaining({ date: yesterday.anchorDate, refresh: false }),
    )
  })

  it('keeps the view and tells why a reload failed until one succeeds', async () => {
    const result = await setup()
    vi.mocked(getLogView).mockRejectedValueOnce(commandError('readLog', { path: '/l' }))
    await act(() => result.current.reload())
    expect(result.current.error).toBe('Could not read /l.')
    expect(result.current.view).toEqual(today)
    await act(() => result.current.reload())
    expect(result.current.error).toBeNull()
  })
})

it('a_late_search_cannot_replace_the_newer_view', async () => {
  vi.mocked(getLogView).mockResolvedValue(logView())
  const { result } = renderHook(useViewWithAppendStatus)
  await act(() => result.current.reload())

  const olderSearch = deferred<LogView>()
  vi.mocked(getLogView).mockReturnValueOnce(olderSearch.promise)
  act(() => void result.current.select({ query: 'Mail' }))
  vi.mocked(getLogView).mockResolvedValue(logView({ detail: 'grouped', periodLabel: 'November' }))
  await act(() => result.current.select({ period: 'month', detail: 'grouped', query: 'Review' }))
  await act(async () => olderSearch.resolve(logView({ periodLabel: 'Older result' })))

  expect(result.current.view?.periodLabel).toBe('November')
  await act(() => result.current.reload())
  expect(getLogView).toHaveBeenLastCalledWith({
    date: null,
    period: 'month',
    detail: 'grouped',
    query: 'Review',
    refresh: true,
  })
})

it('an_append_does_not_undo_navigation', async () => {
  const adding = deferred<AddEntryResult>()
  vi.mocked(addEntry).mockReturnValue(adding.promise)
  vi.mocked(getLogView).mockResolvedValue(logView())
  const { result } = renderHook(useViewWithAppendStatus)
  await act(() => result.current.reload())

  let done!: Promise<void>
  act(() => void (done = result.current.add('Mail')))
  vi.mocked(getLogView).mockResolvedValue(
    logView({ anchorDate: '2026-11-18', followsToday: false, periodLabel: '18 November' }),
  )
  await act(() => result.current.select({ date: '2026-11-18', period: 'week' }))
  await act(async () => {
    adding.resolve({ warnings: [] })
    await done
  })

  expect(result.current.view?.periodLabel).toBe('18 November')
  expect(getLogView).toHaveBeenCalledTimes(3)
  expect(getLogView).toHaveBeenLastCalledWith(
    expect.objectContaining({ date: '2026-11-18', period: 'week' }),
  )
})

it('applies a search to the cache after an in-flight refresh', async () => {
  vi.mocked(getLogView).mockImplementation(onThe26th)
  const result = await setup()
  const refresh = deferred<LogView>()
  let cached = today
  vi.mocked(getLogView).mockImplementation(async (request) => {
    if (request.refresh) cached = await refresh.promise
    return request.query === 'Mail' ? cached : today
  })

  let selecting!: Promise<void>
  act(() => {
    void result.current.reload()
    selecting = result.current.select({ query: 'Mail' })
  })
  const fresh = logView({
    searchTotals: { matchingMinutes: 45, weekMinutes: 45, perDayMinutes: 45 },
  })
  await act(async () => {
    refresh.resolve(fresh)
    await selecting
  })
  expect(result.current.view?.searchTotals?.matchingMinutes).toBe(45)
  expect(getLogView).toHaveBeenLastCalledWith(
    expect.objectContaining({ query: 'Mail', refresh: false }),
  )
})
