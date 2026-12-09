import {
  type ComponentProps,
  type MouseEvent,
  type RefObject,
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'
import type { DetailLevelView } from '../bindings/DetailLevelView'
import type { PeriodView } from '../bindings/PeriodView'
import type { SettingsStatusView } from '../bindings/SettingsStatusView'
import {
  dismissArchiveInterruption,
  getDesktopPlatform,
  type MenuAction,
  onLogChanged,
  onMenuAction,
  onWindowFocus,
  openArchiveFolder,
  openInEditor,
  quitApp,
} from '../api'
import { formatDuration } from '../format'
import { ModalAlertContext } from '../modalAlert'
import {
  LanguageContext,
  catalogFor,
  localizedError,
  localizeMessage,
  useDocumentLanguage,
} from '../i18n'
import { useEntryDraft, type EntryDraft } from '../useEntryDraft'
import { type AppendProblem, useLogView } from '../useLogView'
import { useFooter } from '../useFooter'
import { type ShortcutAction, shortcutFor, shortcutLabel } from '../shortcuts'
import { AboutDialog } from './AboutDialog'
import { ArchiveBar } from './ArchiveBar'
import { ArchiveDialog } from './ArchiveDialog'
import { AppMenu, type AppMenuAction, type AppMenuItem } from './AppMenu'
import { DiagnosticsBanner } from './DiagnosticsBanner'
import { EntryInput, type EntryInputHandle } from './EntryInput'
import { EntryList } from './EntryList'
import { Footer, PeriodFooter, SearchTime } from './Footer'
import { Icon } from './icons'
import { LogFileNotice } from './LogFileNotice'
import { ReportDialog } from './ReportDialog'
import { SettingsDialog } from './SettingsDialog'
import { SettingsWarning } from './SettingsWarning'
import { ShortcutsDialog } from './ShortcutsDialog'

/**
 * Keeps a click on a button from moving the focus away from the entry field.
 * The buttons can still be reached by the keyboard.
 */
function keepFocus(event: MouseEvent) {
  event.preventDefault()
}

type ActionError = { message: string; fromTray: boolean }

/** What the status line below the entries reports about the last dialog. */
type Notice = { kind: 'saved' } | { kind: 'archived'; entries: number; folder: string }

/**
 * The selected period of the log, with the field for new entries.
 * `settings` is what the app found out about its settings at the start.
 */
export function MainWindow({ settings }: { settings: SettingsStatusView }) {
  const [applied, setApplied] = useState({ settings, generation: 0 })
  const draft = useEntryDraft()
  const [addProblem, setAddProblem] = useState<AppendProblem | null>(null)
  // Refreshing or focusing the log must leave an action error visible.
  const [actionError, setActionError] = useState<ActionError | null>(null)
  const [query, setQuery] = useState('')
  const [editing, setEditing] = useState(false)
  const [notice, setNotice] = useState<Notice | null>(null)
  // The due notice stays away once the user chose "Later", until the app is started again.
  const [archiveLater, setArchiveLater] = useState(false)
  const menuButton = useRef<HTMLButtonElement>(null)
  const returningFocus = useRef(false)
  // Settings opened from the menu hand the focus back to the menu button, those
  // opened by a shortcut to where it was.
  const settingsFromMenu = useRef(true)
  const language = applied.settings.language
  useDocumentLanguage(language)

  useLayoutEffect(() => {
    if (!editing && returningFocus.current) {
      returningFocus.current = false
      menuButton.current?.focus()
    }
  }, [editing])

  function finishEditing() {
    returningFocus.current = settingsFromMenu.current
    setEditing(false)
  }
  useEffect(() => {
    function apply(event: Event) {
      const status = (event as CustomEvent<SettingsStatusView>).detail
      setActionError(null)
      setApplied((previous) => ({ settings: status, generation: previous.generation + 1 }))
    }
    window.addEventListener('preferences-applied', apply)
    return () => window.removeEventListener('preferences-applied', apply)
  }, [])
  return (
    <LanguageContext value={language}>
      <ModalAlertContext value={actionError?.fromTray ? actionError.message : null}>
        <LogWindow
          key={applied.generation}
          settings={applied.settings}
          draft={draft}
          addProblem={addProblem}
          setAddProblem={setAddProblem}
          actionError={actionError}
          setActionError={setActionError}
          initialQuery={query}
          focusEntryOnMount={applied.generation === 0}
          onQuery={setQuery}
          menuButton={menuButton}
          onSettings={(fromMenu) => {
            settingsFromMenu.current = fromMenu
            setNotice(null)
            setEditing(true)
          }}
          notice={notice}
          setNotice={setNotice}
          archiveLater={archiveLater}
          onArchiveLater={() => setArchiveLater(true)}
        />
        {editing && (
          <SettingsDialog
            onClose={finishEditing}
            onSaved={() => {
              setNotice({ kind: 'saved' })
              finishEditing()
            }}
          />
        )}
      </ModalAlertContext>
    </LanguageContext>
  )
}

function LogWindow({
  settings,
  draft,
  addProblem,
  setAddProblem,
  actionError,
  setActionError,
  initialQuery,
  focusEntryOnMount,
  onQuery,
  menuButton,
  onSettings,
  notice,
  setNotice,
  archiveLater,
  onArchiveLater,
}: {
  settings: SettingsStatusView
  draft: EntryDraft
  addProblem: AppendProblem | null
  setAddProblem: (problem: AppendProblem | null) => void
  actionError: ActionError | null
  setActionError: (error: ActionError | null) => void
  initialQuery: string
  focusEntryOnMount: boolean
  onQuery: (query: string) => void
  menuButton: RefObject<HTMLButtonElement | null>
  onSettings: (fromMenu: boolean) => void
  notice: Notice | null
  setNotice: (notice: Notice | null) => void
  archiveLater: boolean
  onArchiveLater: () => void
}) {
  const { language } = settings
  const text = catalogFor(language)
  const { view, displayedPeriod, selection, error, select, reload, add } = useLogView(
    setAddProblem,
    initialQuery,
    language,
  )
  const { period, detail, query } = selection
  const [report, setReport] = useState<Omit<ComponentProps<typeof ReportDialog>, 'onClose'> | null>(
    null,
  )
  const [about, setAbout] = useState(false)
  const [shortcuts, setShortcuts] = useState(false)
  const searchField = useRef<HTMLInputElement>(null)
  const [archiving, setArchiving] = useState(false)
  // Why the log file and the focus of the window are not listened to, if the
  // listening could not be started.
  const [listenError, setListenError] = useState<string | null>(null)
  const input = useRef<EntryInputHandle>(null)
  // Where Ctrl+Q is ours to handle: unknown until the platform has answered.
  const [platform, setPlatform] = useState<string | null>(null)
  // Asked for again whenever the view is a new one, as the log may have changed.
  const isDay = displayedPeriod === 'day'
  const footer = useFooter(
    isDay || view?.followsToday ? view?.anchorDate : undefined,
    isDay ? draft.text : '',
    view,
  )
  const dayFooter = isDay && footer?.date === view?.anchorDate ? footer : null

  // The footer knows the clock: when it says that the day shown as today is over,
  // go to the new day. It is not the first answer which counts but every new
  // one, so a day that cannot be left does not make the window reload for ever.
  const dayIsOver = !!view?.followsToday && footer?.date === view.anchorDate && !footer.isToday
  useEffect(() => {
    if (dayIsOver) void reload()
  }, [footer, dayIsOver, reload])

  const previous = displayedPeriod === period ? view?.previousDate : null
  const next = displayedPeriod === period ? view?.nextDate : null
  const navigate = useCallback(
    (target: 'previous' | 'next' | 'today') => {
      const date = target === 'previous' ? previous : target === 'next' ? next : null
      if (date || target === 'today') void select({ date: date ?? null })
    },
    [previous, next, select],
  )

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (
        !event.altKey ||
        event.ctrlKey ||
        event.metaKey ||
        event.shiftKey ||
        event.defaultPrevented ||
        document.querySelector('dialog[open]')
      )
        return
      const target = event.target
      if (
        target instanceof HTMLElement &&
        (target.isContentEditable || target.closest('input, textarea, select, dialog[open]'))
      )
        return

      switch (event.key) {
        case 'ArrowLeft':
          navigate('previous')
          break
        case 'ArrowRight':
          navigate('next')
          break
        case 'Home':
          navigate('today')
          break
        default:
          return
      }
      event.preventDefault()
    }

    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [navigate])

  const refreshOnReturn = useCallback(() => {
    void reload()
    if (!document.querySelector('dialog[open]')) input.current?.focus()
  }, [reload])

  // Other programs change the log file too. The focus is there for the cases in
  // which the file cannot be watched. Coming back to the window also means that
  // the user wants to type.
  useEffect(() => {
    let ended = false
    const listening = [onLogChanged(reload), onWindowFocus(refreshOnReturn)]
    void Promise.allSettled(listening).then((results) => {
      if (ended) return
      const reasons = results.flatMap((result) =>
        result.status === 'rejected' ? [localizedError(result.reason, language)] : [],
      )
      setListenError(reasons.length > 0 ? [...new Set(reasons)].join('; ') : null)
      // What changed between the first reading and the start of the listening
      // would be missed otherwise.
      void reload()
    })
    return () => {
      ended = true
      // Also ends a listening which is still about to start.
      for (const started of listening)
        void started.then(
          (stop) => stop(),
          () => {},
        )
    }
  }, [language, refreshOnReturn, reload])

  const runMenuAction = useCallback(
    async (action: () => Promise<void>, fromTray = false) => {
      setActionError(null)
      try {
        await action()
      } catch (failure) {
        setActionError({ message: localizedError(failure, language), fromTray })
      }
    },
    [language, setActionError],
  )

  /** Reads the log again at the request of the user. */
  function reloadAfresh() {
    setActionError(null)
    void reload()
  }

  function openArchiveDialog() {
    setNotice(null)
    setArchiving(true)
  }

  /** The bar has no menu button to hand the focus back to: the entry field gets it. */
  function archiveFromBar() {
    input.current?.focus()
    openArchiveDialog()
  }

  function archiveLaterFromBar() {
    onArchiveLater()
    input.current?.focus()
  }

  function dismissInterruption() {
    void runMenuAction(async () => {
      await dismissArchiveInterruption()
      input.current?.focus()
      await reload()
    })
  }

  /**
   * What choosing an entry of the menu does, whether in the menu button or in the
   * native menu bar of macOS. The dialogs hand the focus back to the menu button,
   * or with `fromMenu` false, as for a shortcut, to where it was.
   */
  function chooseAction(action: AppMenuAction, fromMenu = true) {
    const toMenu = () => {
      if (fromMenu) menuButton.current?.focus()
    }
    switch (action) {
      case 'reload':
        reloadAfresh()
        input.current?.focus()
        break
      case 'editor':
        void runMenuAction(openInEditor)
        input.current?.focus()
        break
      case 'reports':
        if (!view || !displayedPeriod) break
        toMenu()
        setReport({
          period: displayedPeriod,
          anchorDate: view.anchorDate,
          reportStyle: view.reportStyle,
        })
        break
      case 'archive':
        toMenu()
        openArchiveDialog()
        break
      case 'settings':
        toMenu()
        onSettings(fromMenu)
        break
      case 'shortcuts':
        toMenu()
        setShortcuts(true)
        break
      case 'about':
        toMenu()
        setAbout(true)
        break
      case 'quit':
        void runMenuAction(quitApp)
        break
    }
  }
  // Listening stays the same while the view, which the actions use, changes.
  const onNativeAction = useEffectEvent((action: Exclude<MenuAction, 'show' | 'tray-editor'>) => {
    if (document.querySelector('dialog[open]')) return
    // The native menu can be used while the menu of the menu button is open.
    const button = menuButton.current
    if (button?.getAttribute('aria-expanded') === 'true') button.click()
    chooseAction(action)
  })

  useEffect(() => {
    const stop = onMenuAction((action) => {
      if (action === 'show') refreshOnReturn()
      else if (action === 'tray-editor') void runMenuAction(openInEditor, true)
      else onNativeAction(action)
    })
    return () => {
      void stop.then(
        (unlisten) => unlisten(),
        () => {},
      )
    }
  }, [refreshOnReturn, runMenuAction])

  useEffect(() => {
    let ended = false
    getDesktopPlatform().then(
      (name) => {
        if (!ended) setPlatform(name)
      },
      () => {
        // Unknown, so not macOS, where the native menu bar keeps its own Quit.
        if (!ended) setPlatform('unknown')
      },
    )
    return () => {
      ended = true
    }
  }, [])

  // The native menu bar, which had the accelerator, is only left on macOS.
  const quitsWithCtrlQ = platform !== null && platform !== 'macos'
  useEffect(() => {
    if (!quitsWithCtrlQ) return
    function onKeyDown(event: KeyboardEvent) {
      if (
        !event.ctrlKey ||
        event.altKey ||
        event.metaKey ||
        event.shiftKey ||
        event.isComposing ||
        event.key.toLowerCase() !== 'q'
      )
        return
      event.preventDefault()
      void runMenuAction(quitApp)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [quitsWithCtrlQ, runMenuAction])

  const mac = platform === 'macos'
  // Uses the view and the state of the menu as they are at the press.
  const runShortcut = useEffectEvent((action: ShortcutAction) => {
    const button = menuButton.current
    if (action === 'menu') {
      // Opens the menu, or closes it again, as F10 does in gtimelog.
      button?.focus()
      button?.click()
      return
    }
    if (button?.getAttribute('aria-expanded') === 'true') button.click()
    switch (action) {
      case 'chronological':
      case 'grouped':
      case 'summary':
        void select({ detail: action })
        break
      case 'day':
      case 'week':
      case 'month':
        void select({ period: action })
        break
      case 'search':
        searchField.current?.focus()
        searchField.current?.select()
        break
      case 'entry':
        input.current?.focus()
        break
      default:
        chooseAction(action, false)
    }
  })

  // Shortcuts work in the entry field too, where the focus nearly always is.
  // Which keys they are depends on the platform, so they wait for it.
  useEffect(() => {
    if (platform === null) return
    function onKeyDown(event: KeyboardEvent) {
      if (event.defaultPrevented || document.querySelector('dialog[open]')) return
      const action = shortcutFor(event, platform === 'macos')
      if (!action) return
      event.preventDefault()
      runShortcut(action)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [platform])
  const keys = (action: ShortcutAction) => shortcutLabel(action, mac, text.ctrlKey) ?? undefined

  const menuItems: AppMenuItem[] = [
    { action: 'reload', label: text.reloadLog },
    { action: 'editor', label: text.openEditor, shortcut: keys('editor') },
    {
      action: 'reports',
      label: text.openReports,
      disabled: !view || !displayedPeriod,
      shortcut: keys('reports'),
    },
    ...(view?.archiveEnabled
      ? [{ action: 'archive' as const, label: text.archiveOldEntries }]
      : []),
    { action: 'settings', label: text.openSettings, shortcut: keys('settings') },
    {
      action: 'shortcuts',
      label: text.keyboardShortcuts,
      shortcut: keys('shortcuts'),
      separatorBefore: true,
    },
    { action: 'about', label: text.about },
    {
      action: 'quit',
      label: text.quit,
      // On macOS, the native menu bar has its own Quit with Cmd+Q.
      shortcut: platform === 'macos' ? undefined : text.quitShortcut,
      separatorBefore: true,
    },
  ]

  function search(next: string) {
    onQuery(next)
    void select({ query: next })
  }

  return (
    <div className="main-window">
      <header className="log-navigation">
        <div className="nav-group">
          <button
            type="button"
            className="icon-button"
            onMouseDown={keepFocus}
            aria-label={text.previous(period)}
            title={text.previous(period)}
            aria-keyshortcuts="Alt+ArrowLeft"
            disabled={!previous}
            onClick={() => navigate('previous')}
          >
            <Icon name="previous" />
          </button>
          <button
            type="button"
            className="icon-button"
            onMouseDown={keepFocus}
            aria-label={text.today}
            title={text.today}
            aria-keyshortcuts="Alt+Home"
            onClick={() => navigate('today')}
          >
            <Icon name="today" />
          </button>
          <button
            type="button"
            className="icon-button"
            onMouseDown={keepFocus}
            aria-label={text.next(period)}
            title={text.next(period)}
            aria-keyshortcuts="Alt+ArrowRight"
            disabled={!next}
            onClick={() => navigate('next')}
          >
            <Icon name="next" />
          </button>
        </div>
        <h1>{view?.periodLabel}</h1>
        <AppMenu
          label={text.menu}
          items={menuItems}
          onChoose={chooseAction}
          buttonRef={menuButton}
        />
      </header>
      <div className="log-controls">
        <label>
          {text.period}
          <select
            value={period}
            onChange={(event) => void select({ period: event.target.value as PeriodView })}
          >
            <option value="day">{text.periods.day}</option>
            <option value="week">{text.periods.week}</option>
            <option value="month">{text.periods.month}</option>
          </select>
        </label>
        <label>
          {text.view}
          <select
            value={detail ?? view?.detail ?? 'chronological'}
            onChange={(event) => void select({ detail: event.target.value as DetailLevelView })}
          >
            <option value="chronological">{text.views.chronological}</option>
            <option value="grouped">{text.views.grouped}</option>
            <option value="summary">{text.views.summary}</option>
          </select>
        </label>
        <label className="log-search">
          {text.search}
          <input
            type="search"
            ref={searchField}
            value={query}
            onChange={(event) => search(event.target.value)}
          />
        </label>
        <button type="button" disabled={!query} onClick={() => search('')}>
          {text.clearSearch}
        </button>
      </div>
      {error && (
        <p role="alert" className="banner banner-error">
          {error}
        </p>
      )}
      {addProblem && (
        <p role="alert" className="banner banner-error">
          {typeof addProblem === 'string'
            ? addProblem
            : addProblem.map((warning) => localizeMessage(warning, language)).join('\n')}
        </p>
      )}
      {listenError && (
        <p role="alert" className="banner banner-error">
          {text.watchFailed(listenError)}
        </p>
      )}
      {actionError && (
        <p role="alert" className="banner banner-error">
          {actionError.message}
        </p>
      )}
      <SettingsWarning status={settings} />
      {view && <LogFileNotice view={view} addingDisabled={settings.addingDisabled} />}
      {view?.archiveInterrupted != null && (
        <div role="alert" className="banner banner-error archive-interrupted">
          <p>{text.archiveDialog.interrupted(view.archiveInterrupted)}</p>
          <div className="archive-bar-actions">
            <button type="button" onClick={() => void runMenuAction(openArchiveFolder)}>
              {text.archiveDialog.openFolder}
            </button>
            <button type="button" onClick={dismissInterruption}>
              {text.archiveDialog.dismiss}
            </button>
          </div>
        </div>
      )}
      {view?.archiveDue && !archiveLater && (
        <ArchiveBar
          due={view.archiveDue}
          onArchive={archiveFromBar}
          onLater={archiveLaterFromBar}
        />
      )}
      {view && <DiagnosticsBanner diagnostics={view.diagnostics} logPath={view.logPath} />}
      <EntryList view={view} period={displayedPeriod} />
      {dayFooter ? (
        <Footer footer={dayFooter}>
          {view?.searchTotals && <SearchTime totals={view.searchTotals} />}
        </Footer>
      ) : (
        view && (!isDay || view.searchTotals) && <PeriodFooter view={view} isDay={isDay} />
      )}
      <div className="entry-line">
        {dayFooter?.sinceLastMinutes != null && (
          <span className="since-last" role="timer" aria-label={text.timeSinceLastEntry}>
            {formatDuration(dayFooter.sinceLastMinutes)}
          </span>
        )}
        <EntryInput ref={input} onSubmit={add} draft={draft} focusOnMount={focusEntryOnMount} />
      </div>
      {report && <ReportDialog {...report} onClose={() => setReport(null)} />}
      {about && <AboutDialog onClose={() => setAbout(false)} />}
      {shortcuts && <ShortcutsDialog mac={mac} onClose={() => setShortcuts(false)} />}
      {archiving && (
        <ArchiveDialog
          onClose={() => setArchiving(false)}
          onArchived={({ entries, folder }) => {
            setNotice({ kind: 'archived', entries, folder })
            setArchiving(false)
            reloadAfresh()
          }}
          onFailed={() => void reload()}
        />
      )}
      {notice && (
        <p className="settings-saved" role="status">
          {notice.kind === 'saved'
            ? text.preferences.saved
            : text.archiveDialog.done(notice.entries, notice.folder)}
        </p>
      )}
    </div>
  )
}
