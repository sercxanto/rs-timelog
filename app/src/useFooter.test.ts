import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { getFooter } from './api'
import { commandError, deferred, footerView } from './testData'
import { useFooter } from './useFooter'

vi.mock('./api')

interface Props {
  date: string | undefined
  text: string
  version: unknown
}

const initial: Props = { date: '2026-11-26', text: '', version: 1 }

/** Renders the hook and lets the first request finish. */
async function setup(props: Props = initial) {
  const hook = renderHook((p: Props) => useFooter(p.date, p.text, p.version), {
    initialProps: props,
  })
  await act(async () => {})
  return hook
}

/** Lets `ms` milliseconds pass, and the requests started finish. */
async function wait(ms: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms)
  })
}

describe('useFooter', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.mocked(getFooter).mockResolvedValue(footerView())
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('asks_for_the_footer_of_the_day_and_gives_it', async () => {
    const { result } = await setup()
    expect(getFooter).toHaveBeenCalledExactlyOnceWith('2026-11-26', '')
    expect(result.current).toEqual(footerView())
  })

  it('refetches_when_the_text_changes', async () => {
    const { result, rerender } = await setup()
    vi.mocked(getFooter).mockResolvedValue(footerView({ weekDays: 3 }))
    rerender({ ...initial, text: 'x **' })
    await wait(0)
    expect(getFooter).toHaveBeenCalledTimes(2)
    expect(getFooter).toHaveBeenLastCalledWith('2026-11-26', 'x **')
    expect(result.current?.weekDays).toBe(3)
  })

  it('refetches_when_the_day_or_the_version_changes', async () => {
    const { rerender } = await setup()
    rerender({ ...initial, date: '2026-11-25' })
    await wait(0)
    expect(getFooter).toHaveBeenLastCalledWith('2026-11-25', '')
    rerender({ date: '2026-11-25', text: '', version: 2 })
    await wait(0)
    expect(getFooter).toHaveBeenCalledTimes(3)
  })

  it('refetches_every_five_seconds', async () => {
    await setup()
    await wait(4999)
    expect(getFooter).toHaveBeenCalledTimes(1)
    await wait(1)
    expect(getFooter).toHaveBeenCalledTimes(2)
    await wait(5000)
    expect(getFooter).toHaveBeenCalledTimes(3)
  })

  it('stops_asking_when_it_goes', async () => {
    const { unmount } = await setup()
    unmount()
    await wait(15000)
    expect(getFooter).toHaveBeenCalledTimes(1)
  })

  it('does_not_ask_before_there_is_a_day', async () => {
    const { result, rerender } = await setup({ ...initial, date: undefined })
    await wait(10000)
    expect(getFooter).not.toHaveBeenCalled()
    expect(result.current).toBeNull()
    rerender(initial)
    await wait(0)
    expect(result.current).toEqual(footerView())
  })

  it('ignores_an_older_response', async () => {
    const older = deferred<ReturnType<typeof footerView>>()
    vi.mocked(getFooter).mockReturnValueOnce(older.promise)
    const { result, rerender } = await setup()
    vi.mocked(getFooter).mockResolvedValue(footerView({ weekDays: 3 }))
    rerender({ ...initial, text: 'x' })
    await wait(0)
    expect(result.current?.weekDays).toBe(3)
    await act(async () => older.resolve(footerView({ weekDays: 1 })))
    expect(result.current?.weekDays).toBe(3)
  })

  it('is_null_when_the_footer_cannot_be_had_and_recovers', async () => {
    vi.mocked(getFooter).mockRejectedValueOnce(
      commandError('readLog', { path: '/logs/timelog.txt' }),
    )
    const { result } = await setup()
    expect(result.current).toBeNull()
    await wait(5000)
    expect(result.current).toEqual(footerView())
  })
})
