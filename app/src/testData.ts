/** Views as the Rust side sends them, for tests. */

import type { DayView } from './bindings/DayView'
import type { FirstStartInfo } from './bindings/FirstStartInfo'

/** The view of a day without entries, which is today, changed by `changes`. */
export function dayView(changes: Partial<DayView> = {}): DayView {
  return {
    date: '2026-11-26',
    prevDate: '2026-11-25',
    nextDate: '2026-11-27',
    isToday: true,
    logPath: '/logs/timelog.txt',
    logFileStatus: 'exists',
    entries: [],
    totals: { workMinutes: 0, slackMinutes: 0 },
    diagnostics: [],
    settingsError: null,
    addingDisabled: false,
    ...changes,
  }
}

/** A first start without any trace of gtimelog, changed by `changes`. */
export function firstStartInfo(changes: Partial<FirstStartInfo> = {}): FirstStartInfo {
  return {
    candidates: [],
    defaultNewPath: '/home/u/.local/share/gtimelog/timelog.txt',
    importSource: 'defaults',
    importPath: null,
    importedKeys: [],
    hours: 8,
    officeHours: 9,
    virtualMidnight: '02:00',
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
