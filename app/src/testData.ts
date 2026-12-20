/** Views as the Rust side sends them, for tests. */

import type { CommandError } from './bindings/CommandError'
import type { MessageView } from './bindings/MessageView'
import type { DayView } from './bindings/DayView'
import type { FirstStartInfo } from './bindings/FirstStartInfo'
import type { FooterView } from './bindings/FooterView'
import type { DayEntryView } from './bindings/DayEntryView'
import type { LogView } from './bindings/LogView'
import type { SettingsStatusView } from './bindings/SettingsStatusView'
import type { Preferences } from './bindings/Preferences'
import type { PreferenceValues } from './bindings/PreferenceValues'

export function commandError(
  code: MessageView['code'],
  changes: Partial<MessageView> = {},
  kind: CommandError['kind'] = 'failed',
): CommandError {
  return { kind, message: { code, path: null, value: null, detail: null, field: null, ...changes } }
}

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
    diagnostics: [],
    ...changes,
  }
}

/** A chronological view of the current day, changed by `changes`. */
export function logView(changes: Partial<LogView> & { entries?: DayEntryView[] } = {}): LogView {
  const { entries = [], anchorDate = '2026-11-26', ...rest } = changes
  return {
    anchorDate,
    previousDate: '2026-11-25',
    nextDate: '2026-11-27',
    followsToday: true,
    periodLabel: anchorDate,
    detail: 'chronological',
    reportStyle: 'plain',
    rows: chronologicalRows(anchorDate, entries),
    totals: { workMinutes: 0, slackMinutes: 0 },
    perDay: null,
    searchTotals: null,
    logPath: '/logs/timelog.txt',
    logFileStatus: 'exists',
    diagnostics: [],
    archiveEnabled: false,
    archiveDue: null,
    archiveInterrupted: null,
    ...rest,
  }
}

export function chronologicalRows(date: string, entries: DayEntryView[]): LogView['rows'] {
  return { kind: 'chronological', sections: entries.length ? [{ date, label: date, entries }] : [] }
}

/** Settings that are fine, changed by `changes`. */
export function settingsStatus(changes: Partial<SettingsStatusView> = {}): SettingsStatusView {
  return {
    language: 'en',
    logPath: '/logs/timelog.txt',
    ...changes,
  }
}

/** The footer of today in the middle of a working day, changed by `changes`. */
export function footerView(changes: Partial<FooterView> = {}): FooterView {
  return {
    date: '2026-11-26',
    isToday: true,
    day: { workMinutes: 120, slackMinutes: 20 },
    week: { workMinutes: 630, slackMinutes: 20 },
    weekDays: 2,
    perDay: { workMinutes: 315, slackMinutes: 10 },
    sinceLastMinutes: 25,
    timeLeft: { kind: 'left', minutes: 335, until: '17:00' },
    atOffice: { kind: 'left', presentMinutes: 165, minutes: 375 },
    ...changes,
  }
}

/** A first start without any trace of gtimelog, changed by `changes`. */
export function firstStartInfo(changes: Partial<FirstStartInfo> = {}): FirstStartInfo {
  return {
    language: 'en',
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

export function preferences(changes: Partial<PreferenceValues> = {}): Preferences {
  return {
    unsupportedLanguage: null,
    revision: 1,
    values: {
      hours: 8,
      officeHours: 9,
      virtualMidnight: '02:00',
      detailLevel: 'chronological',
      logOrder: 'start-time',
      reportStyle: 'plain',
      name: '',
      completion: true,
      logFile: null,
      language: null,
      closeToTray: false,
      archive: false,
      archiveFolder: null,
      archiveMonths: 2,
      ...changes,
    },
    settingsPath: '/config/settings.toml',
    defaultLogPath: '/default/timelog.txt',
    defaultArchiveFolder: '/logs/archive',
    status: settingsStatus(),
    unknownKeys: [],
  }
}
