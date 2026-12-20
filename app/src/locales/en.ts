import type { MessageCode } from '../bindings/MessageCode'
import type { MessageView } from '../bindings/MessageView'
import type { PeriodView } from '../bindings/PeriodView'
import type { YearMonthView } from '../bindings/YearMonthView'

const decimal = new Intl.NumberFormat('en')
const months = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
]

function monthName({ year, month }: YearMonthView) {
  return `${months[month - 1]} ${year}`
}

function monthRange(first: YearMonthView, last: YearMonthView) {
  const one = monthName(first)
  return first.year === last.year && first.month === last.month
    ? one
    : `${one} to ${monthName(last)}`
}

function entryCount(entries: number) {
  return `${decimal.format(entries)} ${entries === 1 ? 'entry' : 'entries'}`
}

export const en = {
  period: 'Period',
  periods: { day: 'Day', week: 'Week', month: 'Month' },
  previous: (period: PeriodView) =>
    ({ day: 'Previous day', week: 'Previous week', month: 'Previous month' })[period],
  next: (period: PeriodView) =>
    ({ day: 'Next day', week: 'Next week', month: 'Next month' })[period],
  today: 'Today',
  reloadLog: 'Reload log',
  openEditor: 'Open in editor',
  reports: 'Reports',
  openReports: 'Reports…',
  settings: 'Settings',
  openSettings: 'Settings…',
  menu: 'Menu',
  archiveOldEntries: 'Archive old entries…',
  archiveDialog: {
    title: 'Archive old entries',
    due: (first: YearMonthView, last: YearMonthView, entries: number) =>
      `${monthRange(first, last)} can be archived (${entryCount(entries)}).`,
    archive: 'Archive…',
    later: 'Later',
    loading: 'Loading…',
    willMove: (first: YearMonthView, last: YearMonthView, entries: number) =>
      `Entries from ${monthRange(first, last)} (${entryCount(entries)}) will be moved out of the log file into the archive folder.`,
    nothingDue: (oldestKept: YearMonthView) =>
      `Nothing is due for archiving. The oldest month that stays in the log file is ${monthName(oldestKept)}.`,
    folder: (path: string) => `Archive folder: ${path}`,
    closeElsewhere:
      'Close timelog.txt in your editor and in gtimelog first, so that they do not overwrite the shortened file.',
    backupStays: 'A backup of the log file stays in the archive folder until you delete it.',
    run: 'Archive',
    cancel: 'Cancel',
    done: (entries: number, folder: string) => `${entryCount(entries)} moved to ${folder}.`,
    interrupted: (path: string) =>
      `Archiving was interrupted. A backup of the log file from before is at ${path}. It stays there until you delete it. Check the log file, then dismiss this notice.`,
    openFolder: 'Open archive folder',
    dismiss: 'Dismiss',
  },
  aboutText: 'Record your working time in a plain-text log.',
  aboutVersion: (version: string) => `Version ${version}`,
  aboutInspired: 'Inspired by and compatible with',
  aboutWebsite: 'Website',
  aboutLicense: 'License: Apache-2.0',
  about: 'About rs-timelog',
  quit: 'Quit rs-timelog',
  quitShortcut: 'Ctrl+Q',
  ctrlKey: 'Ctrl',
  keyboardShortcuts: 'Keyboard shortcuts',
  shortcutGroups: { navigation: 'Navigation', general: 'General' },
  shortcutActions: {
    previous: 'Previous period',
    next: 'Next period',
    today: 'Back to today',
    search: 'Search',
    entry: 'Go to the entry field',
    editor: 'Open in editor',
    reports: 'Reports',
    settings: 'Settings',
    menu: 'Open the menu',
    shortcuts: 'Keyboard shortcuts',
    quit: 'Quit rs-timelog',
  },
  shortcutNavigationNote: 'Navigation keys work while the focus is outside a text field.',
  homeKey: 'Home',
  showWindow: 'Show window',
  view: 'View',
  views: { chronological: 'Chronological', grouped: 'Grouped by title', summary: 'By category' },
  search: 'Search',
  clearSearch: 'Clear search',
  watchFailed: (detail: string) =>
    `Changes of the log file are not noticed by themselves: ${detail}. Use “Reload log” in the menu.`,
  entries: 'Entries',
  newEntry: 'New entry',
  suggestions: 'Suggestions',
  timeSinceLastEntry: 'Time since the last entry',
  add: 'Add',
  severalLines:
    'Nothing was inserted: the text has more than one line, but an entry is a single line.',
  entryNotAdded: (text: string) => `Not added: ${text}`,
  entryMaybeNotAdded: (text: string) => `Maybe not added: ${text}`,
  keyboardHelp:
    'Use the arrow keys to select a suggestion and Page Up or Page Down to browse past entries.',
  recovery: {
    title: 'Settings could not be loaded.',
    open: 'Open settings file',
    retry: 'Retry',
    quit: 'Quit',
  },
  startupFailed: 'rs-timelog could not start.',
  lookingForGtimelogSettings: 'Looking for gtimelog settings …',
  welcome: 'Welcome to rs-timelog',
  logFile: 'Log file',
  chooseLogFile: 'Choose log file',
  chooseArchiveFolder: 'Choose archive folder',
  textFiles: 'Text files',
  allFiles: 'All files',
  useAnyway: 'Use anyway',
  useLogFile: (path: string) => `Use ${path}`,
  createLogFile: (path: string) => `Create new file at ${path}`,
  chooseOtherFile: 'Choose other file…',
  continue: 'Continue',
  importDefaults: 'No gtimelog settings found – using defaults',
  importNone: (source: string) =>
    `No settings to take over from gtimelog (${source}) – using defaults`,
  importKeys: (source: string, keys: string) => `Settings taken from gtimelog (${source}): ${keys}`,
  firstStartSummary: (hours: number, office: number, midnight: string) =>
    `Work per day: ${hours} h · Office hours: ${office} h · A new day starts at ${midnight}`,
  reportCustom: 'Custom range',
  reportStyle: 'Style',
  reportStyles: { plain: 'Plain', categorized: 'Categorized' },
  reportFrom: 'From',
  reportTo: 'To',
  reportPreview: 'Report preview',
  reportLoading: 'Loading report…',
  reportEnterDates: 'Enter both dates.',
  reportCopied: 'Report copied.',
  reportSaved: 'Report saved.',
  copy: 'Copy',
  saveAs: 'Save…',
  close: 'Close',
  closeDialog: 'Close dialog',
  work: (time: string) => `Work: ${time}`,
  slack: (time: string) => `Slacking: ${time}`,
  weekTime: (time: string) => `${time} this week`,
  weekTimePerDay: (week: string, day: string) => `${week} this week, ${day} per day`,
  timePerDay: (time: string, day: string) => `${time} (${day} per day)`,
  dayTime: (time: string, context: string) => `${time} (${context})`,
  workLeft: (time: string, until: string) => `Time left: ${time} (until ${until})`,
  workOvertime: (finishedAt: string, overtime: string) =>
    `Time left: 0 h 0 min (should have finished at ${finishedAt}, ${overtime} overtime)`,
  officeLeft: (present: string, left: string) => `At office: ${present} (${left} left)`,
  officeOvertime: (present: string, overtime: string) =>
    `At office: ${present} (${overtime} overtime)`,
  searchTime: (matching: string, perDay: string, week: string | null) =>
    week === null
      ? `Matching time: ${matching} (${perDay} per day)`
      : `Matching time: ${matching} (${week} this week, ${perDay} per day)`,
  diagnostic: {
    invalidLine: 'not an entry',
    outOfOrder: 'older than a line above',
    invalidUtf8: 'not valid UTF-8',
    byteOrderMark: 'byte order mark',
    nulCharacter: 'NUL character, maybe UTF-16 without a byte order mark',
  },
  diagnosticCount: (lines: number) =>
    lines === 1 ? '1 line needs attention' : `${lines} lines need attention`,
  diagnosticEncoding: 'the file is not entirely UTF-8',
  diagnosticEncodingAdvice:
    'rs-timelog still adds new entries, in UTF-8. Save the file as UTF-8 in your editor, so that it does not mix two encodings.',
  diagnosticFile: (path: string) => `In ${path}:`,
  diagnosticLine: (line: number, description: string) => `Line ${line} (${description}):`,
  settingsInvalid: 'Settings file is invalid – using defaults.',
  settingsBlocked:
    'Adding entries is disabled, because the settings file does not tell which log file to use. Fix it and reload settings.',
  logInUse: (path: string) => `Log file in use: ${path}`,
  folderMissing: (path: string) =>
    `The folder of the log file does not exist: ${path}. Adding entries will fail: rs-timelog does not create the folder.`,
  logMissing: (path: string) => `The log file does not exist: ${path}.`,
  logWillBeCreated: (path: string) =>
    `The log file does not exist yet: ${path}. The first entry will create it.`,
  preferences: {
    loading: 'Loading settings…',
    loadedValues: 'Loaded settings',
    draftValues: 'Unsaved changes',
    reloadDiscards: 'Reload settings to discard this draft and open the current file.',
    unset: 'Empty',
    enabled: 'On',
    disabled: 'Off',
    noGoal: 'Enter 0 to hide the corresponding goal.',
    hours: 'Work per day (hours)',
    officeHours: 'Office hours per day',
    virtualMidnight: 'Virtual midnight',
    detailLevel: 'Default view',
    logOrder: 'Activity order',
    orders: {
      'start-time': 'Start time',
      name: 'Name',
      duration: 'Duration',
      'task-list': 'Task list (by name)',
    },
    reportStyle: 'Report style',
    name: 'Name in reports',
    completion: 'Show suggestions while typing',
    defaultPath: (path: string) => `Use default log file: ${path}`,
    customPath: 'Use a different log file',
    choosePath: 'Choose file…',
    language: 'Language',
    systemLanguage: 'System language',
    unsupportedLanguage: (value: string) =>
      `This settings file uses the unsupported language “${value}”. English is shown until you select a language.`,
    archive: 'Archive old entries',
    archiveFolder: 'Archive folder',
    archiveMonths: 'Months to keep',
    archiveMonthsHint:
      'A whole number from 1 to 99: the complete months before the current one that stay in the log file.',
    defaultArchiveFolder: (path: string) => `Default folder: ${path}`,
    chooseArchiveFolder: 'Choose folder…',
    useDefaultArchiveFolder: 'Use default folder',
    closeToTray: 'Keep running in the system tray when the window closes',
    macClose: 'On macOS, closing the window keeps rs-timelog available in the Dock.',
    autostart: 'Start rs-timelog when I log in',
    autostartStatus: (value: string) => `System login startup: ${value}`,
    autostartStatusForWindowsUser: (value: string) => `Windows account login startup: ${value}`,
    autostartSaved: (value: string) => `Saved preference: ${value}`,
    autostartUnknown: 'Unknown',
    autostartApplySaved: 'Apply the saved preference on Save',
    reload: 'Reload settings',
    file: (path: string) => `Settings file: ${path}`,
    unknownKeys: (keys: string) => `Saving removes these unknown settings: ${keys}`,
    missingLogPath: 'The active log file cannot be determined.',
    saved: 'Settings saved.',
    cancel: 'Cancel',
    save: 'Save',
  },
  messages: {
    appendArchiveInterrupted: ({ path }) =>
      `The entry was not added. Archiving was interrupted and the log file needs attention. A copy of the log file from before is at ${path}.`,
    appendEmptyText: () => 'There is no text to add.',
    appendLineBreak: () => 'An entry must fit on a single line.',
    appendMaybeWritten: ({ path }) =>
      `Could not save the entry to ${path}. Some or all of it may have been written. Check the end of the file before trying again.`,
    appendNotWritten: ({ path }) =>
      `Could not save the entry to ${path}. Nothing was written. You can try again.`,
    appendSettingsConflict: ({ path, value }) =>
      `The entry was not added. The log ${path} and the settings file ${value} refer to the same file.`,
    appendVerifyLogPath: ({ path, value }) =>
      `The entry was not added because rs-timelog could not verify that the log ${path} and the settings file ${value} are different files.`,
    appendUtf16: ({ path }) =>
      `Nothing was added to ${path} because the log file is encoded as UTF-16.`,
    appendWrittenNotSynced: ({ path }) =>
      `The entry was added to ${path}, but the system could not confirm that it is safely on disk.`,
    appendWrittenNotReread: ({ path }) =>
      `The entry was added, but ${path} could not be read again.`,
    archiveChanged: ({ path }) =>
      `${path} changed while archiving, so it was not shortened. Try again.`,
    archiveDisabled: () => 'Archiving is turned off in the settings.',
    archiveFolderInvalid: ({ value }) =>
      `The archive folder “${value}” must be an absolute path or start with ~/, and must not contain control characters.`,
    archiveInterrupted: ({ path }) =>
      `Archiving was interrupted and the log file needs attention. A copy of the log file from before is at ${path}.`,
    archiveIo: ({ path }) => `The archive folder ${path} could not be used.`,
    archiveOverlap: ({ path, value }) => {
      const [latest = '', earliest = ''] = (value ?? '').split(' / ')
      return `Nothing was archived. The archive file ${path} already holds entries that are not earlier than the ones to archive (latest in the file: ${latest}, earliest to archive: ${earliest}).`
    },
    archiveRefusedInvalid: ({ path, value }) =>
      `Nothing was archived. ${path} has lines that are not entries among the entries to archive. Line numbers: ${value}. Correct them in an editor and try again.`,
    archiveRefusedUnsorted: ({ path, value }) =>
      `Nothing was archived. The entries in ${path} are out of order across months. Line numbers: ${value}. Sort them in an editor and try again.`,
    archiveRefusedUtf16: ({ path }) =>
      `Nothing was archived. ${path} is encoded as UTF-16, but archiving only works with UTF-8.`,
    firstStartPending: () => 'Complete setup before using the log.',
    firstStartAlreadyCompleted: () => 'The first start has already been completed.',
    firstStartCreateLog: ({ path }) => `Could not create the log file ${path}.`,
    firstStartNotAbsolute: ({ path }) => `Choose an absolute path. “${path}” is relative.`,
    firstStartNotFile: ({ path }) => `${path} is not a file.`,
    firstStartOpenSettings: ({ path }) => `Could not open the settings file ${path}.`,
    firstStartPathNotUnicode: ({ path }) =>
      `The path ${path} contains invalid Unicode and cannot be saved.`,
    firstStartSaveSettings: ({ path }) => `Could not save the settings to ${path}.`,
    firstStartSettingsAppeared: ({ path }) =>
      `A settings file now exists at ${path}. Restart rs-timelog to use it.`,
    firstStartUseLog: ({ path }) => `Could not use the log file ${path}.`,
    invalidDate: ({ value }) => `“${value}” is not a valid date (YYYY-MM-DD).`,
    logMissing: ({ path }) => `Log file does not exist: ${path}.`,
    logPathControl: ({ value }) => `The log file path “${value}” contains control characters.`,
    logPathNotAbsolute: ({ value }) =>
      `The log file path “${value}” must be absolute or start with ~/ and resolve against the user’s home directory.`,
    logPathNotUnicode: ({ value }) => `The log file path “${value}” contains invalid Unicode.`,
    openSettings: () => 'Could not open the settings file.',
    openLog: ({ path }) => `Could not open ${path} in the editor.`,
    openLogPathNotUnicode: ({ path }) =>
      `Could not open ${path} because the path contains invalid Unicode.`,
    openLink: ({ path }) => `Could not open ${path}.`,
    preferenceConflict: () => 'Settings have changed. Reload settings before saving.',
    preferenceInvalidMidnight: () => 'Enter virtual midnight in HH:MM format.',
    autostartStatusRead: () => 'System login startup could not be checked.',
    autostartChange: () => 'System login startup could not be changed.',
    autostartTemporaryMac: () =>
      'Move rs-timelog to Applications or another permanent location and reopen it before enabling login startup.',
    autostartChangeRollback: () =>
      'Changing system login startup failed and the previous registration could not be restored.',
    autostartRollback: () =>
      'Saving failed and the previous system login startup could not be restored.',
    preferenceIo: () => 'The settings could not be saved.',
    preferenceValidation: () => 'One or more settings are invalid.',
    readLog: ({ path }) => `Could not read ${path}.`,
    reportCopy: () => 'Could not copy the report.',
    reportDialog: () => 'Could not open the save dialog.',
    reportInvalidRange: () => 'The report end date must be on or after its start date.',
    reportMissingFileName: () => 'Choose a file name for the report.',
    reportPathExists: ({ path }) => `${path} already exists. Choose a new file name.`,
    reportPathIsLog: () =>
      'The report cannot be saved as the log file. Choose a different file name.',
    reportSave: ({ path }) => `Could not save ${path}.`,
    reportUseFile: () => 'Could not use the chosen file.',
    settingsInvalidDocument: ({ path }) => `The settings file ${path} is invalid.`,
    settingsInvalidField: ({ path, field, line }) =>
      line
        ? `The setting “${field}” on line ${line} is invalid.`
        : `The setting “${field}” in ${path} is invalid.`,
    settingsLogAlias: ({ path, value }) =>
      `The settings file ${path} and the log ${value} refer to the same file. Choose a separate log file.`,
    settingsLogFileUnclear: ({ path, field }) =>
      field === null
        ? `The log file could not be determined from ${path}. Set it under the top-level key log-file.`
        : `The key “${field}” in ${path} leaves the log file unclear. Correct or remove this setting. Use the top-level key log-file to select the log file.`,
    settingsRead: ({ path }) => `The settings file ${path} could not be read.`,
    unrelatedLogFile: ({ path }) =>
      `${path} contains no time log entries. New entries would be appended to it.`,
  } satisfies Record<MessageCode, (message: MessageView) => string>,
}
