/** Everything the user interface asks of the Rust side. */

import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { AboutLinkView } from './bindings/AboutLinkView'
import type { AddEntryResult } from './bindings/AddEntryResult'
import type { ArchivePreviewView } from './bindings/ArchivePreviewView'
import type { ArchiveResultView } from './bindings/ArchiveResultView'
import type { AutostartChange } from './bindings/AutostartChange'
import type { AutostartStatus } from './bindings/AutostartStatus'
import type { FirstStartChoice } from './bindings/FirstStartChoice'
import type { FooterView } from './bindings/FooterView'
import type { HistoryStepView } from './bindings/HistoryStepView'
import type { LogView } from './bindings/LogView'
import type { LogViewRequest } from './bindings/LogViewRequest'
import type { Preferences } from './bindings/Preferences'
import type { PreferenceValues } from './bindings/PreferenceValues'
import type { ReportRequest } from './bindings/ReportRequest'
import type { ReportView } from './bindings/ReportView'
import type { StartupState } from './bindings/StartupState'
import type { SuggestionView } from './bindings/SuggestionView'

/** Whether the first start is still to be completed, and what to show then. */
export function getStartupState(): Promise<StartupState> {
  return invoke('get_startup_state')
}

export function retrySettings(): Promise<StartupState> {
  return invoke('retry_settings')
}

export function openSettingsFile(): Promise<void> {
  return invoke('open_settings_file')
}

/** Saves the settings of the first start with the log file chosen. */
export function completeFirstStart(
  choice: FirstStartChoice,
  confirmUnrelated?: boolean,
): Promise<void> {
  return invoke('complete_first_start', { choice, confirmUnrelated })
}

/** Projects the log for the requested period, detail and search. */
export function getLogView(request: LogViewRequest): Promise<LogView> {
  return invoke('get_log_view', { request })
}

/**
 * Appends an entry ending now to the log file and returns the view of today, or
 * what is wrong although the entry was added. Rejects if it was not added, or
 * may not have been (`maybeWritten`).
 */
export function addEntry(text: string): Promise<AddEntryResult> {
  return invoke('add_entry', { text })
}

/** The earlier entries that fit `text`, the most recent first. */
export function getSuggestions(text: string): Promise<SuggestionView[]> {
  return invoke('get_suggestions', { text })
}

/**
 * Moves `delta` steps from `position` through the earlier entries starting with
 * `typed`. Position 0 is `typed` itself.
 */
export function browseHistory(
  typed: string,
  position: number,
  delta: number,
): Promise<HistoryStepView> {
  return invoke('browse_history', { typed, position, delta })
}

/**
 * The footer for the day `date` (`YYYY-MM-DD`) as of now, with `text` being typed
 * in the entry field.
 */
export function getFooter(date: string, text: string): Promise<FooterView> {
  return invoke('get_footer', { date, text })
}

/** Builds a report preview from the current contents of the log file. */
export function getReport(request: ReportRequest): Promise<ReportView> {
  return invoke('get_report', { request })
}

/** Copies the preview to the system clipboard. */
export function copyReport(text: string): Promise<void> {
  return invoke('copy_report', { text })
}

/** Offers to save the preview, returning false when the dialog was cancelled. */
export function saveReport(report: ReportView): Promise<boolean> {
  return invoke('save_report', { report })
}

/** Opens the log file in the program the system uses for it. */
export function openInEditor(): Promise<void> {
  return invoke('open_in_editor')
}

/**
 * What archiving old entries would move, and where to: the months that are due,
 * or else the oldest month that stays. Rejects while archiving is off or the
 * archive folder cannot be used.
 */
export function getArchivePreview(): Promise<ArchivePreviewView> {
  return invoke('get_archive_preview')
}

/**
 * Moves the entries of the months that are due out of the log file into the
 * archive folder. Rejects with the reason if nothing was moved, or if the log
 * file was left in a state that needs attention.
 */
export function archiveOldEntries(): Promise<ArchiveResultView> {
  return invoke('archive_old_entries')
}

/**
 * Removes the note of an interrupted archiving once the log file has been
 * dealt with. The backup of the log file stays.
 */
export function dismissArchiveInterruption(): Promise<void> {
  return invoke('dismiss_archive_interruption')
}

/** Opens the archive folder in the program the system uses for folders. */
export function openArchiveFolder(): Promise<void> {
  return invoke('open_archive_folder')
}

/** The version of the app, as built. */
export function getAppVersion(): Promise<string> {
  return invoke('app_version')
}

/** Opens a link of the About dialog in the default browser. */
export function openAboutLink(link: AboutLinkView): Promise<void> {
  return invoke('open_about_link', { link })
}

/** Calls `cb` when the log file has changed. Resolves to a function to stop. */
export function onLogChanged(cb: () => void): Promise<() => void> {
  return listen('log-changed', () => cb())
}

/** Calls `cb` when the window gets the focus. Resolves to a function to stop. */
export function onWindowFocus(cb: () => void): Promise<() => void> {
  return getCurrentWindow().onFocusChanged(({ payload: focused }) => {
    if (focused) cb()
  })
}

// A newly opened dialog must not race a change from the previous one.
let pendingChange: Promise<AutostartChange> | null = null

export async function getAutostartStatus(): Promise<AutostartStatus> {
  if (pendingChange) await pendingChange.catch(() => {})
  return invoke('get_autostart_status')
}

export async function setAutostart(enabled: boolean): Promise<AutostartChange> {
  const change = invoke<AutostartChange>('set_autostart', { enabled })
  pendingChange = change
  try {
    return await change
  } finally {
    if (pendingChange === change) pendingChange = null
  }
}

export function getPreferences(): Promise<Preferences | null> {
  return invoke('get_preferences')
}

let latestAppliedRevision = -1

function applyPreferences(applied: Preferences) {
  if (applied.revision > latestAppliedRevision) {
    latestAppliedRevision = applied.revision
    window.dispatchEvent(new CustomEvent('preferences-applied', { detail: applied.status }))
  }
  return applied
}

export function savePreferences(
  expectedRevision: number,
  changes: PreferenceValues,
  confirmUnrelated?: boolean,
): Promise<Preferences> {
  return invoke<Preferences>('save_preferences', {
    expectedRevision,
    changes,
    confirmUnrelated,
  }).then(applyPreferences)
}

export function reloadPreferences(): Promise<Preferences | null> {
  return invoke<Preferences | null>('reload_preferences').then(
    (applied) => applied && applyPreferences(applied),
  )
}

export function getDesktopPlatform(): Promise<string> {
  return invoke('desktop_platform')
}

export function quitApp(): Promise<void> {
  return invoke('quit_app')
}

export type MenuAction =
  'show' | 'tray-editor' | 'editor' | 'reload' | 'reports' | 'settings' | 'about'

export function onMenuAction(cb: (action: MenuAction) => void): Promise<() => void> {
  return getCurrentWindow().listen<MenuAction>('application-menu-action', ({ payload }) =>
    cb(payload),
  )
}
