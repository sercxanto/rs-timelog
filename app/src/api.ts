/** Everything the user interface asks of the Rust side. */

import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { DayView } from './bindings/DayView'

/** The view of the day `date` (`YYYY-MM-DD`), without one that of today. */
export function getDayView(date?: string): Promise<DayView> {
  return invoke('get_day_view', { date })
}

/** Appends an entry ending now to the log file and returns the view of today. */
export function addEntry(text: string): Promise<DayView> {
  return invoke('add_entry', { text })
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
