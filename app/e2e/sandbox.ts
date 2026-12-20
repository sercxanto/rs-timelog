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
export const ALTERNATE_LOG_VARIABLE = 'RS_TIMELOG_E2E_ALTERNATE_LOG'
export const SETTINGS_FILE_VARIABLE = 'RS_TIMELOG_E2E_SETTINGS'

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
 * log file with entries for today and the previous week, and a settings file
 * naming it. Sets the environment of this process, which `tauri-driver` and the
 * app inherit, so call it before
 * starting `tauri-driver`. The path of the log file goes to `RS_TIMELOG_E2E_LOG`.
 */
export function createSandbox(): void {
  assertSupportedPlatform()
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'rs-timelog-e2e-'))
  sandboxFolder = folder
  process.once('exit', restoreSettings)
  const logFile = path.join(folder, 'timelog.txt')
  const alternateFolder = path.join(folder, 'alternate')
  const alternateLog = path.join(alternateFolder, 'timelog.txt')
  fs.mkdirSync(alternateFolder)
  process.env.GTIMELOG_HOME = alternateFolder
  // A TOML literal string takes the path as it is, backslashes included, but
  // cannot hold these.
  if (/['\r\n]/.test(logFile)) throw new Error(`The path ${logFile} does not fit into TOML.`)

  const now = Date.now()
  const lastWeek = new Date(now)
  lastWeek.setDate(lastWeek.getDate() - 7)
  const minutesAgo = (minutes: number) => timestamp(new Date(now - minutes * 60_000))
  const lastWeekMinutesAgo = (minutes: number) =>
    timestamp(new Date(lastWeek.getTime() - minutes * 60_000))
  fs.writeFileSync(
    logFile,
    [
      `${lastWeekMinutesAgo(90)}: arrived`,
      `${lastWeekMinutesAgo(60)}: Mail`,
      `${lastWeekMinutesAgo(15)}: Projekt Alpha: Workshop`,
      '',
      `${minutesAgo(60)}: arrived`,
      `${minutesAgo(30)}: Projekt Alpha: Review`,
      '',
    ].join('\n'),
  )

  fs.writeFileSync(
    alternateLog,
    [
      `${minutesAgo(90)}: arrived`,
      `${minutesAgo(60)}: Project: Review -- team`,
      `${minutesAgo(45)}: Coffee **`,
      '',
    ].join('\n'),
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
    configFolder = path.join(folder, IDENTIFIER)
  }
  // Twelve hours away from now, so that the day does not end during the tests.
  const midnight = String((new Date(now).getHours() + 12) % 24).padStart(2, '0')
  writeSettings(
    configFolder,
    `log-file = '${logFile}'\nvirtual-midnight = "${midnight}:00"\nlanguage = "en"\n`,
  )
  process.env[LOG_FILE_VARIABLE] = logFile
  process.env[ALTERNATE_LOG_VARIABLE] = alternateLog
}

/**
 * What `restoreSettings` has to undo: the settings file written, where the one it
 * replaced was moved to, and the folder made for it.
 */
let sandboxFolder: string | undefined
let written: { file: string; backup: string | null; folder: string | null } | null = null

/**
 * Writes `content` to the settings file in `folder`. A settings file already there,
 * on Windows the user's own, is moved aside first and comes back with
 * `restoreSettings`, which also runs when the process exits.
 */
function writeSettings(folder: string, content: string): void {
  const file = path.join(folder, 'settings.toml')
  const backup = `${file}.e2e-backup`
  // Left behind by a run that could not restore it, it holds the user's settings.
  if (fs.lstatSync(backup, { throwIfNoEntry: false })) {
    throw new Error(`${backup} exists: move it back to ${file}, or remove it, first.`)
  }
  const madeFolder = fs.mkdirSync(folder, { recursive: true }) ?? null
  const existing = fs.lstatSync(file, { throwIfNoEntry: false }) !== undefined
  if (existing) fs.renameSync(file, backup)
  written = { file, backup: existing ? backup : null, folder: madeFolder }
  fs.writeFileSync(file, content, { flag: 'wx' })
  process.env[SETTINGS_FILE_VARIABLE] = file
}

/**
 * Undoes what `createSandbox` did to the settings: puts back the settings file it
 * moved aside, or else removes the one it wrote and the folder it made, if that is
 * empty. Does nothing a second time.
 */
export function restoreSettings(): void {
  if (written) {
    const { file, backup, folder } = written
    written = null
    if (backup) {
      fs.renameSync(backup, file)
    } else {
      fs.rmSync(file, { force: true })
      if (folder) {
        try {
          fs.rmdirSync(folder)
        } catch {
          // Not empty: the app has put files of its own there.
        }
      }
    }
  }
  if (sandboxFolder) {
    fs.rmSync(sandboxFolder, { recursive: true, force: true })
    sandboxFolder = undefined
  }
}
