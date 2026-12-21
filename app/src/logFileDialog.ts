/** Choosing a log file or an archive folder in a file dialog, and the refusal of an unrelated log file. */

import { open } from '@tauri-apps/plugin-dialog'
import { getDesktopPlatform } from './api'
import { commandMessage, type Catalog } from './i18n'

/**
 * Lets the user pick an existing file as the log file; null if they cancel.
 *
 * Text files come first, all files can be shown. On macOS the dialog joins all
 * filters into one list of allowed types, which could hide logs with another
 * name, so it gets none there.
 */
export async function chooseLogFile(text: Catalog): Promise<string | null> {
  const platform = await getDesktopPlatform()
  const filters =
    platform === 'macos'
      ? undefined
      : [
          { name: text.textFiles, extensions: ['txt'] },
          { name: text.allFiles, extensions: ['*'] },
        ]
  return open({
    title: text.chooseLogFile,
    multiple: false,
    directory: false,
    ...(filters && { filters }),
  })
}

/** Lets the user pick the archive folder; null if they cancel. */
export async function chooseArchiveFolder(text: Catalog): Promise<string | null> {
  return open({ title: text.chooseArchiveFolder, multiple: false, directory: true })
}

/**
 * The path of the file when `error` refuses it as unrelated to a time log, so
 * that the user can confirm it; null for any other failure.
 */
export function unrelatedLogPath(error: unknown): string | null {
  const message = commandMessage(error)
  return message?.code === 'unrelatedLogFile' && typeof message.path === 'string'
    ? message.path
    : null
}
