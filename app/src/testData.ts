/** Views as the Rust side sends them, for tests. */

import type { DayView } from './bindings/DayView'

/** The view of a day without entries, which is today, changed by `changes`. */
export function dayView(changes: Partial<DayView> = {}): DayView {
  return {
    date: '2026-11-26',
    prevDate: '2026-11-25',
    nextDate: '2026-11-27',
    isToday: true,
    logPath: '/logs/timelog.txt',
    entries: [],
    totals: { workMinutes: 0, slackMinutes: 0 },
    diagnostics: [],
    settingsError: null,
    ...changes,
  }
}

/** A promise settled from outside, for requests that are still under way. */
export function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (reason: unknown) => void
  const promise = new Promise<T>((onValue, onError) => {
    resolve = onValue
    reject = onError
  })
  return { promise, resolve, reject }
}
