import type { MessageCode } from '../bindings/MessageCode'
import type { MessageView } from '../bindings/MessageView'
import type { PeriodView } from '../bindings/PeriodView'
import type { YearMonthView } from '../bindings/YearMonthView'
import type { en } from './en'

const decimal = new Intl.NumberFormat('de')
const months = [
  'Januar',
  'Februar',
  'März',
  'April',
  'Mai',
  'Juni',
  'Juli',
  'August',
  'September',
  'Oktober',
  'November',
  'Dezember',
]

function monthName({ year, month }: YearMonthView) {
  return `${months[month - 1]} ${year}`
}

function isOneMonth(first: YearMonthView, last: YearMonthView) {
  return first.year === last.year && first.month === last.month
}

function monthRange(first: YearMonthView, last: YearMonthView) {
  return isOneMonth(first, last) ? monthName(first) : `${monthName(first)} bis ${monthName(last)}`
}

function entryCount(entries: number) {
  return `${decimal.format(entries)} ${entries === 1 ? 'Eintrag' : 'Einträge'}`
}

export const de = {
  period: 'Zeitraum',
  periods: { day: 'Tag', week: 'Woche', month: 'Monat' },
  previous: (period: PeriodView) =>
    ({ day: 'Vorheriger Tag', week: 'Vorherige Woche', month: 'Vorheriger Monat' })[period],
  next: (period: PeriodView) =>
    ({ day: 'Nächster Tag', week: 'Nächste Woche', month: 'Nächster Monat' })[period],
  today: 'Heute',
  reloadLog: 'Log neu einlesen',
  openEditor: 'Datei im Editor öffnen',
  reports: 'Berichte',
  openReports: 'Berichte…',
  settings: 'Einstellungen',
  openSettings: 'Einstellungen…',
  menu: 'Menü',
  archiveOldEntries: 'Alte Einträge archivieren…',
  archiveDialog: {
    title: 'Alte Einträge archivieren',
    due: (first: YearMonthView, last: YearMonthView, entries: number) =>
      `${monthRange(first, last)} ${isOneMonth(first, last) ? 'kann' : 'können'} archiviert werden (${entryCount(entries)}).`,
    archive: 'Archivieren…',
    later: 'Später',
    loading: 'Wird geladen…',
    willMove: (first: YearMonthView, last: YearMonthView, entries: number) =>
      `Einträge aus ${monthRange(first, last)} (${entryCount(entries)}) werden aus der Logdatei in den Archivordner verschoben.`,
    nothingDue: (oldestKept: YearMonthView) =>
      `Nichts zu archivieren. Der älteste Monat, der in der Logdatei bleibt, ist ${monthName(oldestKept)}.`,
    folder: (path: string) => `Archivordner: ${path}`,
    closeElsewhere:
      'Schließe timelog.txt zuerst im Editor und in gtimelog, damit sie die gekürzte Datei nicht überschreiben.',
    backupStays: 'Eine Sicherungskopie der Logdatei bleibt im Archivordner, bis du sie löschst.',
    run: 'Archivieren',
    cancel: 'Abbrechen',
    done: (entries: number, folder: string) => `${entryCount(entries)} nach ${folder} verschoben.`,
    interrupted: (path: string) =>
      `Das Archivieren wurde unterbrochen. Eine Sicherungskopie der Logdatei von vorher liegt unter ${path}. Sie bleibt dort, bis du sie löschst. Prüfe die Logdatei und blende diesen Hinweis dann aus.`,
    openFolder: 'Archivordner öffnen',
    dismiss: 'Ausblenden',
  },
  aboutText: 'Erfasse deine Arbeitszeit in einer Textdatei.',
  aboutVersion: (version: string) => `Version ${version}`,
  aboutInspired: 'Inspiriert von und kompatibel mit',
  aboutWebsite: 'Website',
  aboutLicense: 'Lizenz: Apache-2.0',
  about: 'Über rs-timelog',
  quit: 'rs-timelog beenden',
  quitShortcut: 'Strg+Q',
  ctrlKey: 'Strg',
  keyboardShortcuts: 'Tastenkürzel',
  shortcutGroups: { navigation: 'Blättern', general: 'Allgemein' },
  shortcutActions: {
    previous: 'Vorheriger Zeitraum',
    next: 'Nächster Zeitraum',
    today: 'Zurück zu heute',
    search: 'Suchen',
    entry: 'Zum Eingabefeld',
    editor: 'Datei im Editor öffnen',
    reports: 'Berichte',
    settings: 'Einstellungen',
    menu: 'Menü öffnen',
    shortcuts: 'Tastenkürzel',
    quit: 'rs-timelog beenden',
  },
  shortcutNavigationNote: 'Die Tasten zum Blättern wirken, solange kein Textfeld den Fokus hat.',
  homeKey: 'Pos1',
  showWindow: 'Fenster zeigen',
  view: 'Ansicht',
  views: {
    chronological: 'Chronologisch',
    grouped: 'Nach Titel gruppiert',
    summary: 'Nach Kategorie',
  },
  search: 'Suchen',
  clearSearch: 'Suche leeren',
  watchFailed: (detail: string) =>
    `Änderungen am Log werden nicht automatisch erkannt. Lies das Log erneut ein. Details: ${detail}`,
  entries: 'Einträge',
  newEntry: 'Neuer Eintrag',
  suggestions: 'Vorschläge',
  timeSinceLastEntry: 'Zeit seit dem letzten Eintrag',
  add: 'Hinzufügen',
  severalLines: 'Der Text wurde nicht eingefügt. Ein Eintrag darf nur eine Zeile enthalten.',
  entryNotAdded: (text: string) => `Nicht hinzugefügt: ${text}`,
  entryMaybeNotAdded: (text: string) => `Möglicherweise nicht hinzugefügt: ${text}`,
  keyboardHelp:
    'Wähle einen Vorschlag mit den Pfeiltasten. Mit Bild auf und Bild ab blätterst du durch frühere Einträge.',
  recovery: {
    title: 'Die Einstellungen konnten nicht geladen werden.',
    open: 'Einstellungsdatei öffnen',
    retry: 'Erneut laden',
    quit: 'Beenden',
  },
  startupFailed: 'rs-timelog konnte nicht gestartet werden.',
  lookingForGtimelogSettings: 'Einstellungen von gtimelog werden gesucht …',
  welcome: 'Willkommen bei rs-timelog',
  logFile: 'Logdatei',
  chooseLogFile: 'Logdatei auswählen',
  chooseArchiveFolder: 'Archivordner auswählen',
  textFiles: 'Textdateien',
  allFiles: 'Alle Dateien',
  useAnyway: 'Trotzdem verwenden',
  useLogFile: (path: string) => `${path} verwenden`,
  createLogFile: (path: string) => `Neue Datei unter ${path} anlegen`,
  chooseOtherFile: 'Andere Datei auswählen…',
  continue: 'Weiter',
  importDefaults: 'Keine Einstellungen von gtimelog gefunden. Die Standardwerte werden verwendet.',
  importNone: (source: string) =>
    `Aus gtimelog (${source}) wurden keine Einstellungen übernommen. Die Standardwerte werden verwendet.`,
  importKeys: (source: string, keys: string) =>
    `Aus gtimelog (${source}) übernommene Einstellungen: ${keys}`,
  firstStartSummary: (hours: number, office: number, midnight: string) =>
    `Arbeit pro Tag: ${decimal.format(hours)} h · Anwesenheit pro Tag: ${decimal.format(office)} h · Ein neuer Tag beginnt um ${midnight}`,
  reportCustom: 'Eigener Zeitraum',
  reportStyle: 'Format',
  reportStyles: { plain: 'Einfach', categorized: 'Nach Kategorie' },
  reportFrom: 'Von',
  reportTo: 'Bis',
  reportPreview: 'Berichtsvorschau',
  reportLoading: 'Bericht wird geladen…',
  reportEnterDates: 'Gib beide Datumsangaben ein.',
  reportCopied: 'Bericht kopiert.',
  reportSaved: 'Bericht gespeichert.',
  copy: 'Kopieren',
  saveAs: 'Speichern…',
  close: 'Schließen',
  closeDialog: 'Dialog schließen',
  work: (time: string) => `Arbeit: ${time}`,
  slack: (time: string) => `Pausen: ${time}`,
  weekTime: (time: string) => `${time} diese Woche`,
  weekTimePerDay: (week: string, day: string) => `${week} diese Woche, ${day} pro Tag`,
  timePerDay: (time: string, day: string) => `${time} (${day} pro Tag)`,
  dayTime: (time: string, context: string) => `${time} (${context})`,
  workLeft: (time: string, until: string) => `Verbleibende Arbeitszeit: ${time} (bis ${until})`,
  workOvertime: (finishedAt: string, overtime: string) =>
    `Arbeitsziel um ${finishedAt} erreicht (${overtime} Mehrarbeit)`,
  officeLeft: (present: string, left: string) => `Anwesenheit: ${present} (noch ${left})`,
  officeOvertime: (present: string, overtime: string) =>
    `Anwesenheit: ${present} (${overtime} über dem Ziel)`,
  searchTime: (matching: string, perDay: string, week: string | null) =>
    week === null
      ? `Zeit für Suchtreffer: ${matching} (${perDay} pro Tag)`
      : `Zeit für Suchtreffer: ${matching} (${week} diese Woche, ${perDay} pro Tag)`,
  diagnostic: {
    invalidLine: 'kein Eintrag',
    outOfOrder: 'älter als ein Eintrag darüber',
    invalidUtf8: 'ungültiges UTF-8',
    byteOrderMark: 'Byte-Reihenfolge-Markierung',
    nulCharacter: 'NUL-Zeichen, vielleicht UTF-16 ohne Byte-Reihenfolge-Markierung',
  },
  diagnosticCount: (lines: number) =>
    lines === 1 ? '1 auffällige Zeile' : `${lines} auffällige Zeilen`,
  diagnosticEncoding: 'die Datei ist nicht durchgehend UTF-8',
  diagnosticEncodingAdvice:
    'rs-timelog fügt neue Einträge trotzdem hinzu, und zwar in UTF-8. Speichere die Datei in deinem Editor als UTF-8, damit sie nicht zwei Kodierungen mischt.',
  diagnosticFile: (path: string) => `In ${path}:`,
  diagnosticLine: (line: number, description: string) => `Zeile ${line} (${description}):`,
  settingsInvalid: 'Die Einstellungsdatei ist ungültig. Die Standardwerte werden verwendet.',
  settingsBlocked:
    'Einträge sind gesperrt, weil die Einstellungsdatei die Logdatei nicht eindeutig angibt. Korrigiere die Datei und lade die Einstellungen neu.',
  logInUse: (path: string) => `Verwendete Logdatei: ${path}`,
  folderMissing: (path: string) =>
    `Der Ordner der Logdatei fehlt: ${path}. Lege den Ordner an, bevor du einen Eintrag hinzufügst.`,
  logMissing: (path: string) => `Die Logdatei fehlt: ${path}.`,
  logWillBeCreated: (path: string) => `Die Logdatei ${path} wird mit dem ersten Eintrag angelegt.`,
  preferences: {
    loading: 'Einstellungen werden geladen…',
    loadedValues: 'Geladene Einstellungen',
    draftValues: 'Ungespeicherte Änderungen',
    reloadDiscards:
      'Lade die Einstellungen neu, um diesen Entwurf zu verwerfen und die aktuelle Datei zu öffnen.',
    unset: 'Leer',
    enabled: 'An',
    disabled: 'Aus',
    noGoal: 'Gib 0 ein, um das jeweilige Ziel auszublenden.',
    hours: 'Arbeitszeit pro Tag (Stunden)',
    officeHours: 'Anwesenheit pro Tag (Stunden)',
    virtualMidnight: 'Virtuelle Mitternacht',
    detailLevel: 'Standardansicht',
    logOrder: 'Reihenfolge der Tätigkeiten',
    orders: {
      'start-time': 'Startzeit',
      name: 'Name',
      duration: 'Dauer',
      'task-list': 'Aufgabenliste (nach Name)',
    },
    reportStyle: 'Berichtsformat',
    name: 'Name in Berichten',
    completion: 'Vorschläge während der Eingabe anzeigen',
    defaultPath: (path: string) => `Standard-Logdatei verwenden: ${path}`,
    customPath: 'Andere Logdatei verwenden',
    choosePath: 'Datei auswählen…',
    language: 'Sprache',
    systemLanguage: 'Systemsprache',
    unsupportedLanguage: (value: string) =>
      `Die Einstellungsdatei enthält die unbekannte Sprachwahl „${value}“. Bis zur Auswahl einer Sprache erscheint die App auf Englisch.`,
    archive: 'Alte Einträge archivieren',
    archiveFolder: 'Archivordner',
    archiveMonths: 'Zu behaltende Monate',
    archiveMonthsHint:
      'Eine ganze Zahl von 1 bis 99: die vollständigen Monate vor dem aktuellen, die in der Logdatei bleiben.',
    defaultArchiveFolder: (path: string) => `Standardordner: ${path}`,
    chooseArchiveFolder: 'Ordner auswählen…',
    useDefaultArchiveFolder: 'Standardordner verwenden',
    closeToTray: 'Beim Schließen des Fensters im Infobereich weiterlaufen',
    macClose: 'Unter macOS bleibt rs-timelog nach dem Schließen des Fensters im Dock verfügbar.',
    autostart: 'rs-timelog bei der Anmeldung starten',
    autostartStatus: (value: string) => `Systemautostart bei Anmeldung: ${value}`,
    autostartStatusForWindowsUser: (value: string) =>
      `Autostart für dieses Windows-Konto: ${value}`,
    autostartSaved: (value: string) => `Gespeicherte Einstellung: ${value}`,
    autostartUnknown: 'Unbekannt',
    autostartApplySaved: 'Gespeicherte Einstellung beim Speichern übernehmen',
    reload: 'Einstellungen neu laden',
    file: (path: string) => `Einstellungsdatei: ${path}`,
    unknownKeys: (keys: string) =>
      `Beim Speichern werden diese unbekannten Einstellungen entfernt: ${keys}`,
    missingLogPath: 'Die aktive Logdatei lässt sich nicht ermitteln.',
    saved: 'Einstellungen gespeichert.',
    cancel: 'Abbrechen',
    save: 'Speichern',
  },
  messages: {
    appendArchiveInterrupted: ({ path }) =>
      `Der Eintrag wurde nicht hinzugefügt. Das Archivieren wurde unterbrochen und die Logdatei braucht Aufmerksamkeit. Eine Kopie der Logdatei von vorher liegt unter ${path}.`,
    appendEmptyText: () => 'Gib einen Text für den Eintrag ein.',
    appendLineBreak: () => 'Ein Eintrag darf nur eine Zeile enthalten.',
    appendMaybeWritten: ({ path }) =>
      `Der Eintrag konnte nicht in ${path} gespeichert werden. Er könnte ganz oder teilweise in der Datei stehen. Prüfe das Dateiende, bevor du es erneut versuchst.`,
    appendNotWritten: ({ path }) =>
      `Der Eintrag konnte nicht in ${path} gespeichert werden. Es wurde nichts geschrieben. Du kannst es erneut versuchen.`,
    appendSettingsConflict: ({ path, value }) =>
      `Der Eintrag wurde nicht gespeichert. Die Logdatei ${path} und die Einstellungsdatei ${value} verweisen auf dieselbe Datei.`,
    appendVerifyLogPath: ({ path, value }) =>
      `Der Eintrag wurde nicht gespeichert, weil rs-timelog nicht prüfen konnte, ob die Logdatei ${path} und die Einstellungsdatei ${value} verschieden sind.`,
    appendUtf16: ({ path }) =>
      `Der Eintrag wurde nicht in ${path} gespeichert, weil die Logdatei UTF-16 verwendet.`,
    appendWrittenNotSynced: ({ path }) =>
      `Der Eintrag wurde in ${path} hinzugefügt. Das System konnte nicht bestätigen, dass er dauerhaft gespeichert ist.`,
    appendWrittenNotReread: ({ path }) =>
      `Der Eintrag wurde hinzugefügt, aber ${path} konnte nicht erneut gelesen werden.`,
    archiveChanged: ({ path }) =>
      `${path} hat sich während des Archivierens geändert und wurde nicht gekürzt. Versuche es erneut.`,
    archiveDisabled: () => 'Das Archivieren ist in den Einstellungen ausgeschaltet.',
    archiveFolderInvalid: ({ value }) =>
      `Der Archivordner „${value}“ muss ein absoluter Pfad sein oder mit ~/ beginnen und darf keine Steuerzeichen enthalten.`,
    archiveInterrupted: ({ path }) =>
      `Das Archivieren wurde unterbrochen und die Logdatei braucht Aufmerksamkeit. Eine Kopie der Logdatei von vorher liegt unter ${path}.`,
    archiveIo: ({ path }) => `Der Archivordner ${path} konnte nicht verwendet werden.`,
    archiveOverlap: ({ path, value }) => {
      const [latest = '', earliest = ''] = (value ?? '').split(' / ')
      return `Es wurde nichts archiviert. Die Archivdatei ${path} enthält bereits Einträge, die nicht früher liegen als die zu archivierenden (spätester in der Datei: ${latest}, frühester zu archivierender: ${earliest}).`
    },
    archiveRefusedInvalid: ({ path, value }) =>
      `Es wurde nichts archiviert. ${path} enthält zwischen den zu archivierenden Einträgen Zeilen, die keine Einträge sind. Zeilennummern: ${value}. Korrigiere sie in einem Editor und versuche es erneut.`,
    archiveRefusedUnsorted: ({ path, value }) =>
      `Es wurde nichts archiviert. Die Einträge in ${path} sind über Monatsgrenzen hinweg nicht sortiert. Zeilennummern: ${value}. Sortiere sie in einem Editor und versuche es erneut.`,
    archiveRefusedUtf16: ({ path }) =>
      `Es wurde nichts archiviert. ${path} ist UTF-16-kodiert, das Archivieren funktioniert aber nur mit UTF-8.`,
    firstStartPending: () => 'Schließe die Einrichtung ab, bevor du das Log verwendest.',
    firstStartAlreadyCompleted: () => 'Die Ersteinrichtung ist bereits abgeschlossen.',
    firstStartCreateLog: ({ path }) => `Die Logdatei ${path} konnte nicht angelegt werden.`,
    firstStartNotAbsolute: ({ path }) => `Wähle einen absoluten Pfad. „${path}“ ist relativ.`,
    firstStartNotFile: ({ path }) => `${path} ist keine Datei.`,
    firstStartOpenSettings: ({ path }) =>
      `Die Einstellungsdatei ${path} konnte nicht geöffnet werden.`,
    firstStartPathNotUnicode: ({ path }) =>
      `Der Pfad ${path} enthält ungültige Unicode-Zeichen und kann nicht gespeichert werden.`,
    firstStartSaveSettings: ({ path }) =>
      `Die Einstellungen konnten nicht in ${path} gespeichert werden.`,
    firstStartSettingsAppeared: ({ path }) =>
      `Unter ${path} ist inzwischen eine Einstellungsdatei vorhanden. Starte rs-timelog neu, um sie zu verwenden.`,
    firstStartUseLog: ({ path }) => `Die Logdatei ${path} konnte nicht verwendet werden.`,
    invalidDate: ({ value }) => `„${value}“ ist kein gültiges Datum (JJJJ-MM-TT).`,
    logMissing: ({ path }) => `Die Logdatei ${path} fehlt.`,
    logPathControl: ({ value }) => `Der Pfad der Logdatei „${value}“ enthält Steuerzeichen.`,
    logPathNotAbsolute: ({ value }) =>
      `Der Pfad der Logdatei „${value}“ muss absolut sein oder mit ~/ beginnen und sich relativ zum Benutzerordner auflösen lassen.`,
    logPathNotUnicode: ({ value }) =>
      `Der Pfad der Logdatei „${value}“ enthält ungültige Unicode-Zeichen.`,
    openSettings: () => 'Die Einstellungsdatei konnte nicht geöffnet werden.',
    openLog: ({ path }) => `${path} konnte nicht im Editor geöffnet werden.`,
    openLogPathNotUnicode: ({ path }) =>
      `${path} konnte nicht geöffnet werden, weil der Pfad ungültige Unicode-Zeichen enthält.`,
    openLink: ({ path }) => `${path} konnte nicht geöffnet werden.`,
    preferenceConflict: () => 'Die Einstellungen wurden geändert. Lade sie vor dem Speichern neu.',
    preferenceInvalidMidnight: () => 'Gib die virtuelle Mitternacht im Format HH:MM ein.',
    autostartStatusRead: () => 'Der Systemautostart konnte nicht geprüft werden.',
    autostartChange: () => 'Der Systemautostart konnte nicht geändert werden.',
    autostartTemporaryMac: () =>
      'Verschieben Sie rs-timelog in den Ordner „Programme“ oder an einen anderen dauerhaften Speicherort und öffnen Sie die App erneut, bevor Sie den Autostart aktivieren.',
    autostartChangeRollback: () =>
      'Der Systemautostart konnte nicht geändert und die vorherige Registrierung nicht wiederhergestellt werden.',
    autostartRollback: () =>
      'Das Speichern ist fehlgeschlagen und der vorherige Systemautostart konnte nicht wiederhergestellt werden.',
    preferenceIo: () => 'Die Einstellungen konnten nicht gespeichert werden.',
    preferenceValidation: () => 'Mindestens eine Einstellung ist ungültig.',
    readLog: ({ path }) => `${path} konnte nicht gelesen werden.`,
    reportCopy: () => 'Der Bericht konnte nicht kopiert werden.',
    reportDialog: () => 'Der Speicherdialog konnte nicht geöffnet werden.',
    reportInvalidRange: () => 'Das Ende des Berichtszeitraums darf nicht vor dem Anfang liegen.',
    reportMissingFileName: () => 'Wähle einen Dateinamen für den Bericht.',
    reportPathExists: ({ path }) => `${path} ist bereits vorhanden. Wähle einen neuen Dateinamen.`,
    reportPathIsLog: () =>
      'Der Bericht kann nicht als Logdatei gespeichert werden. Wähle einen anderen Dateinamen.',
    reportSave: ({ path }) => `${path} konnte nicht gespeichert werden.`,
    reportUseFile: () => 'Die gewählte Datei konnte nicht verwendet werden.',
    settingsInvalidDocument: ({ path }) => `Die Einstellungsdatei ${path} ist ungültig.`,
    settingsInvalidField: ({ path, field, line }) =>
      line
        ? `Ungültiger Wert für „${field}“ in Zeile ${line}.`
        : `Die Einstellung „${field}“ in ${path} ist ungültig.`,
    settingsLogAlias: ({ path, value }) =>
      `Die Einstellungsdatei ${path} und die Logdatei ${value} verweisen auf dieselbe Datei. Wähle eine separate Logdatei.`,
    settingsLogFileUnclear: ({ path, field }) =>
      field === null
        ? `Die Logdatei lässt sich aus ${path} nicht ermitteln. Verwende den Schlüssel log-file auf der obersten Ebene.`
        : `Der Schlüssel „${field}“ in ${path} gibt die Logdatei nicht eindeutig an. Korrigiere oder entferne diese Einstellung. Der Schlüssel log-file auf der obersten Ebene legt die Logdatei fest.`,
    settingsRead: ({ path }) => `Die Einstellungsdatei ${path} konnte nicht gelesen werden.`,
    unrelatedLogFile: ({ path }) =>
      `${path} enthält keine Einträge eines Zeitlogs. Neue Einträge würden an diese Datei angehängt.`,
  } satisfies Record<MessageCode, (message: MessageView) => string>,
} satisfies typeof en
