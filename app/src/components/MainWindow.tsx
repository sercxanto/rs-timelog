import {
  type ComponentProps,
  type RefObject,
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
  onMenuAction,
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
import type { EntryDraft } from '../useEntryDraft'
import { useLogListeners } from '../useLogListeners'
import { useLogView } from '../useLogView'
import { useFooter } from '../useFooter'
import { type Navigation, type ShortcutAction, shortcutFor, shortcutLabel } from '../shortcuts'
import { AboutDialog } from './AboutDialog'
import { ArchiveBar } from './ArchiveBar'
import { ArchiveDialog } from './ArchiveDialog'
import type { AppMenuAction, AppMenuItem } from './AppMenu'
import { DiagnosticsBanner } from './DiagnosticsBanner'
import { EntryInput, type EntryInputHandle } from './EntryInput'
import { EntryList } from './EntryList'
import { Footer, PeriodFooter, SearchTime } from './Footer'
import { LogHeader } from './LogHeader'
import { LogFileNotice } from './LogFileNotice'
import { ReportDialog } from './ReportDialog'
import { SettingsDialog } from './SettingsDialog'
import { ShortcutsDialog } from './ShortcutsDialog'

type ReportStart = Pick<
  ComponentProps<typeof ReportDialog>,
  'period' | 'anchorDate' | 'reportStyle'
>
type Surface =
  | null
  | { kind: 'menu' | 'about' | 'shortcuts' | 'archive' }
  | { kind: 'reports'; start: ReportStart }
  | { kind: 'settings'; query: string; opener: string }

type ActionError = { message: string; fromTray: boolean }

/** What the status line below the entries reports about the last dialog. */
type Notice = { kind: 'saved' } | { kind: 'archived'; entries: number; folder: string }

/**
 * The selected period of the log, with the field for new entries.
 * `settings` is what the app found out about its settings at the start.
 */
export function MainWindow({
  settings,
  draft,
  onUnavailable,
}: {
  settings: SettingsStatusView
  draft: EntryDraft
  onUnavailable: () => void
}) {
  const [applied, setApplied] = useState({ settings, generation: 0, initialQuery: '' })
  // Refreshing or focusing the log must leave an action error visible.
  const [actionError, setActionError] = useState<ActionError | null>(null)
  const [surface, setSurface] = useState<Surface>(null)
  const editing = surface?.kind === 'settings' ? surface : null
  const [platform, setPlatform] = useState<string | null>(null)
  const [notice, setNotice] = useState<Notice | null>(null)
  // The due notice stays away once the user chose "Later", until the app is started again.
  const [archiveLater, setArchiveLater] = useState(false)
  const menuButton = useRef<HTMLButtonElement>(null)
  const returningFocus = useRef<string | null>(null)
  const input = useRef<EntryInputHandle>(null)
  const language = applied.settings.language
  useDocumentLanguage(language)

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

  useLayoutEffect(() => {
    const opener = returningFocus.current
    if (editing || opener === null) return
    returningFocus.current = null
    // Modal restores the original element unless applying settings replaced it.
    if (document.activeElement !== document.body) return
    const target = opener === 'menu' ? menuButton.current : document.getElementById(opener)
    if (target) target.focus()
    else input.current?.focus()
  }, [editing])

  function finishEditing() {
    returningFocus.current = editing?.opener ?? null
    setSurface(null)
  }

  return (
    <LanguageContext value={language}>
      <ModalAlertContext value={actionError?.fromTray ? actionError.message : null}>
        <LogWindow
          key={applied.generation}
          settings={applied.settings}
          draft={draft}
          actionError={actionError}
          setActionError={setActionError}
          initialQuery={applied.initialQuery}
          focusEntryOnMount={applied.generation === 0}
          input={input}
          menuButton={menuButton}
          surface={surface}
          setSurface={setSurface}
          platform={platform}
          notice={notice}
          setNotice={setNotice}
          archiveLater={archiveLater}
          onArchiveLater={() => setArchiveLater(true)}
        />
        {editing && (
          <SettingsDialog
            onClose={finishEditing}
            onUnavailable={onUnavailable}
            onApplied={({ status }, source) => {
              setActionError(null)
              setApplied({
                settings: status,
                generation: applied.generation + 1,
                initialQuery: editing.query,
              })
              if (source === 'save') {
                setNotice({ kind: 'saved' })
                finishEditing()
              }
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
  actionError,
  setActionError,
  initialQuery,
  focusEntryOnMount,
  input,
  menuButton,
  surface,
  setSurface,
  platform,
  notice,
  setNotice,
  archiveLater,
  onArchiveLater,
}: {
  settings: SettingsStatusView
  draft: EntryDraft
  actionError: ActionError | null
  setActionError: (error: ActionError | null) => void
  initialQuery: string
  focusEntryOnMount: boolean
  input: RefObject<EntryInputHandle | null>
  menuButton: RefObject<HTMLButtonElement | null>
  surface: Surface
  setSurface: (surface: Surface) => void
  platform: string | null
  notice: Notice | null
  setNotice: (notice: Notice | null) => void
  archiveLater: boolean
  onArchiveLater: () => void
}) {
  const { language } = settings
  const text = catalogFor(language)
  const { addProblem, setAddProblem } = draft
  const { view, displayedPeriod, selection, error, select, loadView, reload, add } = useLogView(
    setAddProblem,
    initialQuery,
    language,
  )
  const { period, detail, query } = selection
  const searchField = useRef<HTMLInputElement>(null)
  const menuOpen = surface?.kind === 'menu'
  const modalOpen = surface !== null && !menuOpen
  const mac = platform === 'macos'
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
  function navigate(target: Navigation) {
    const date = target === 'previous' ? previous : target === 'next' ? next : null
    if (date || target === 'today') void select({ date: date ?? null })
  }

  function focusEntry() {
    if (modalOpen) return
    if (menuOpen) setSurface(null)
    input.current?.focus()
  }
  const listenError = useLogListeners(language, loadView, reload, focusEntry)

  async function runMenuAction(action: () => Promise<void>, fromTray = false) {
    setActionError(null)
    try {
      await action()
    } catch (failure) {
      setActionError({ message: localizedError(failure, language), fromTray })
    }
  }

  /** Reads the log again at the request of the user. */
  function reloadAfresh() {
    setActionError(null)
    void reload()
  }

  function openArchiveDialog() {
    setNotice(null)
    setSurface({ kind: 'archive' })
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

  function dispatchAction(
    action: ShortcutAction | AppMenuAction,
    source: 'keyboard' | 'menu' | 'native',
  ): void {
    if (modalOpen) return
    if (action === 'menu') {
      menuButton.current?.focus()
      setSurface(menuOpen ? null : { kind: 'menu' })
      return
    }
    if (menuOpen) {
      menuButton.current?.focus()
      setSurface(null)
    }
    if (source === 'native') menuButton.current?.focus()
    switch (action) {
      case 'previous':
      case 'next':
      case 'today':
        navigate(action)
        break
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
        focusEntry()
        break
      case 'reload':
        reloadAfresh()
        focusEntry()
        break
      case 'editor':
        void runMenuAction(openInEditor)
        focusEntry()
        break
      case 'reports':
        if (view && displayedPeriod)
          setSurface({
            kind: 'reports',
            start: {
              period: displayedPeriod,
              anchorDate: view.anchorDate,
              reportStyle: view.reportStyle,
            },
          })
        break
      case 'archive':
        openArchiveDialog()
        break
      case 'settings': {
        const opener =
          document.activeElement === menuButton.current
            ? 'menu'
            : document.activeElement?.id || 'entry'
        setNotice(null)
        setSurface({ kind: 'settings', query, opener })
        break
      }
      case 'shortcuts':
      case 'about':
        setSurface({ kind: action })
        break
      case 'quit':
        void runMenuAction(quitApp)
        break
    }
  }

  const onNativeAction = useEffectEvent((action: MenuAction) => {
    if (action === 'show') {
      void reload()
      focusEntry()
    } else if (action === 'tray-editor') void runMenuAction(openInEditor, true)
    else dispatchAction(action, 'native')
  })
  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (platform === null || modalOpen || event.defaultPrevented || event.keyCode === 229) return
    const target = event.target
    const editable =
      target instanceof HTMLElement &&
      (target.isContentEditable || !!target.closest('input, textarea, select'))
    const action = shortcutFor(event, mac, editable)
    if (!action) return
    event.preventDefault()
    dispatchAction(action, 'keyboard')
  })
  useEffect(() => {
    let ended = false
    const stop = onMenuAction((action) => {
      if (!ended) onNativeAction(action)
    })
    window.addEventListener('keydown', onKeyDown)
    return () => {
      ended = true
      window.removeEventListener('keydown', onKeyDown)
      void stop.then(
        (unlisten) => unlisten(),
        () => {},
      )
    }
  }, [])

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
      shortcut: mac ? undefined : keys('quit'),
      separatorBefore: true,
    },
  ]

  function search(next: string) {
    void select({ query: next })
  }

  return (
    <div className="main-window">
      <LogHeader
        period={period}
        heading={view?.periodLabel}
        canPrevious={!!previous}
        canNext={!!next}
        navigate={navigate}
        menu={{
          label: text.menu,
          items: menuItems,
          buttonRef: menuButton,
          open: menuOpen,
          onOpenChange: (open) => setSurface(open ? { kind: 'menu' } : null),
          onChoose: (action) => dispatchAction(action, 'menu'),
        }}
      />
      <div className="log-controls">
        <label>
          {text.period}
          <select
            id="log-period"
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
            id="log-detail"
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
            id="log-search"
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
          {addProblem.map((warning) => localizeMessage(warning, language)).join('\n')}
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
      {view && <LogFileNotice view={view} />}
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
        <EntryInput
          modalOpen={modalOpen}
          ref={input}
          onSubmit={add}
          draft={draft}
          focusOnMount={focusEntryOnMount}
        />
      </div>
      {surface?.kind === 'reports' && (
        <ReportDialog {...surface.start} onClose={() => setSurface(null)} />
      )}
      {surface?.kind === 'about' && <AboutDialog onClose={() => setSurface(null)} />}
      {surface?.kind === 'shortcuts' && (
        <ShortcutsDialog mac={mac} onClose={() => setSurface(null)} />
      )}
      {surface?.kind === 'archive' && (
        <ArchiveDialog
          onClose={() => setSurface(null)}
          onArchived={({ entries, folder }) => {
            setNotice({ kind: 'archived', entries, folder })
            setSurface(null)
            setActionError(null)
            void loadView()
          }}
          onFailed={() => void loadView()}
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
