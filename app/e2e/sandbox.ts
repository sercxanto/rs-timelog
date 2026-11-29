import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/** The app's identifier in tauri.conf.json, which names its configuration folder. */
const IDENTIFIER = 'io.github.sercxanto.rs-timelog'

/** The debug build of `npm run tauri build -- --debug --no-bundle`. */
export const application = path.resolve(
  import.meta.dirname,
  '..',
  process.env.CARGO_TARGET_DIR ?? '../target',
  'debug',
  process.platform === 'win32' ? 'rs-timelog.exe' : 'rs-timelog',
)

/** The environment variable telling the specs where the log file is. */
export const LOG_FILE_VARIABLE = 'RS_TIMELOG_E2E_LOG'

/**
 * Throws unless the end-to-end tests can run here. There is no WebDriver for
 * WKWebView on macOS. On Windows the tests write to the real configuration folder,
 * as the known folders cannot be redirected, so they only run where `CI=true`.
 */
export function assertSupportedPlatform(): void {
  if (process.platform === 'darwin') {
    throw new Error(
      'The end-to-end tests cannot run on macOS: there is no WebDriver for WKWebView.',
    )
  }
  if (process.platform === 'win32' && process.env.CI !== 'true') {
    throw new Error(
      'On Windows the end-to-end tests write to the real settings in %APPDATA%, so they only run with CI=true.',
    )
  }
}

/** `date` in local time as the log file writes it, `YYYY-MM-DD HH:MM`. */
export function timestamp(date: Date): string {
  const two = (value: number) => String(value).padStart(2, '0')
  return (
    `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())} ` +
    `${two(date.getHours())}:${two(date.getMinutes())}`
  )
}

/**
 * Gives the app a log file and settings of its own: a new temporary folder with a
 * log file of two entries, and a settings file naming it. Sets the environment of
 * this process, which `tauri-driver` and the app inherit, so call it before
 * starting `tauri-driver`. The path of the log file goes to `RS_TIMELOG_E2E_LOG`.
 */
export function createSandbox(): void {
  assertSupportedPlatform()
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'rs-timelog-e2e-'))
  const logFile = path.join(folder, 'timelog.txt')
  // A TOML literal string takes the path as it is, backslashes included, but
  // cannot hold these.
  if (/['\r\n]/.test(logFile)) throw new Error(`The path ${logFile} does not fit into TOML.`)

  const now = Date.now()
  const minutesAgo = (minutes: number) => timestamp(new Date(now - minutes * 60_000))
  fs.writeFileSync(
    logFile,
    `${minutesAgo(60)}: arrived\n${minutesAgo(30)}: Projekt Alpha: Review\n`,
  )

  let configFolder: string
  if (process.platform === 'win32') {
    const appData = process.env.APPDATA
    if (!appData) throw new Error('APPDATA is not set.')
    configFolder = path.join(appData, IDENTIFIER)
  } else {
    process.env.XDG_CONFIG_HOME = folder
    process.env.XDG_DATA_HOME = folder
    process.env.HOME = folder
    delete process.env.GTIMELOG_HOME
    configFolder = path.join(folder, IDENTIFIER)
  }
  // Twelve hours away from now, so that the day does not end during the tests.
  const midnight = String((new Date(now).getHours() + 12) % 24).padStart(2, '0')
  fs.mkdirSync(configFolder, { recursive: true })
  fs.writeFileSync(
    path.join(configFolder, 'settings.toml'),
    `log-file = '${logFile}'\nvirtual-midnight = "${midnight}:00"\n`,
  )
  process.env[LOG_FILE_VARIABLE] = logFile
}
