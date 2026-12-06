import {
  type ComponentProps,
  type MouseEvent,
  type RefObject,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'
import type { DetailLevelView } from '../bindings/DetailLevelView'
import type { PeriodView } from '../bindings/PeriodView'
import type { SettingsStatusView } from '../bindings/SettingsStatusView'
import { onLogChanged, onMenuAction, onWindowFocus, openInEditor, quitApp } from '../api'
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
import { DiagnosticsBanner } from './DiagnosticsBanner'
import { EntryInput, type EntryInputHandle } from './EntryInput'
import { EntryList } from './EntryList'
import { Footer, PeriodFooter, SearchTime } from './Footer'
import { LogFileNotice } from './LogFileNotice'
import { ReportDialog } from './ReportDialog'
import { Modal } from './Modal'
import { SettingsDialog } from './SettingsDialog'
import { SettingsWarning } from './SettingsWarning'

/**
 * Keeps a click on a button from moving the focus away from the entry field.
 * The buttons can still be reached by the keyboard.
 */
function keepFocus(event: MouseEvent) {
  event.preventDefault()
}

type ActionError = { message: string; fromTray: boolean }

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
  const [saved, setSaved] = useState(false)
  const settingsButton = useRef<HTMLButtonElement>(null)
  const returningFocus = useRef(false)
  const language = applied.settings.language
  useDocumentLanguage(language)

  useLayoutEffect(() => {
    if (!editing && returningFocus.current) {
      returningFocus.current = false
      settingsButton.current?.focus()
    }
  }, [editing])

  function finishEditing() {
    returningFocus.current = true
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
          settingsButton={settingsButton}
          onSettings={() => {
            setSaved(false)
            setEditing(true)
          }}
          saved={saved}
        />
        {editing && (
          <SettingsDialog
            onClose={finishEditing}
            onSaved={() => {
              setSaved(true)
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
  settingsButton,
  onSettings,
  saved,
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
  settingsButton: RefObject<HTMLButtonElement | null>
  onSettings: () => void
  saved: boolean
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
  const aboutHeading = useId()
  // Why the log file and the focus of the window are not listened to, if the
  // listening could not be started.
  const [listenError, setListenError] = useState<string | null>(null)
  const input = useRef<EntryInputHandle>(null)
  const menu = useRef<HTMLElement>(null)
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

  useEffect(() => {
    const stop = onMenuAction((action) => {
      if (action === 'show') {
        refreshOnReturn()
        return
      }
      if (action === 'tray-editor') {
        void runMenuAction(openInEditor, true)
        return
      }
      if (document.querySelector('dialog[open]')) return
      const buttons = menu.current?.querySelectorAll<HTMLButtonElement>('[data-menu-action]')
      Array.from(buttons ?? [])
        .find((button) => button.dataset.menuAction === action)
        ?.click()
    })
    return () => {
      void stop.then(
        (unlisten) => unlisten(),
        () => {},
      )
    }
  }, [refreshOnReturn, runMenuAction])

  /** Reads the log again at the request of the user. */
  function reloadAfresh() {
    setActionError(null)
    void reload()
  }

  function search(next: string) {
    onQuery(next)
    void select({ query: next })
  }

  return (
    <div className="main-window">
      <header className="log-navigation">
        <button
          type="button"
          onMouseDown={keepFocus}
          aria-label={text.previous(period)}
          aria-keyshortcuts="Alt+ArrowLeft"
          disabled={!previous}
          onClick={() => navigate('previous')}
        >
          ◀
        </button>
        <h1>{view?.periodLabel}</h1>
        <button
          type="button"
          onMouseDown={keepFocus}
          aria-label={text.next(period)}
          aria-keyshortcuts="Alt+ArrowRight"
          disabled={!next}
          onClick={() => navigate('next')}
        >
          ▶
        </button>
        <button
          type="button"
          onMouseDown={keepFocus}
          aria-keyshortcuts="Alt+Home"
          onClick={() => navigate('today')}
        >
          {text.today}
        </button>
        <nav className="app-menu" aria-label={text.menu} ref={menu}>
          <button
            type="button"
            onMouseDown={keepFocus}
            onClick={reloadAfresh}
            data-menu-action="reload"
          >
            {text.reload}
          </button>
          <button
            type="button"
            onMouseDown={keepFocus}
            onClick={() => void runMenuAction(openInEditor)}
            data-menu-action="editor"
          >
            {text.openEditor}
          </button>
          <button
            type="button"
            aria-haspopup="dialog"
            data-menu-action="reports"
            disabled={!view || !displayedPeriod}
            onClick={(event) => {
              if (!view || !displayedPeriod) return
              event.currentTarget.focus()
              setReport({
                period: displayedPeriod,
                anchorDate: view.anchorDate,
                reportStyle: view.reportStyle,
              })
            }}
          >
            {text.openReports}
          </button>
          <button
            type="button"
            aria-haspopup="dialog"
            data-menu-action="settings"
            ref={settingsButton}
            onClick={(event) => {
              event.currentTarget.focus()
              onSettings()
            }}
          >
            {text.settings}
          </button>
          <button
            type="button"
            aria-haspopup="dialog"
            data-menu-action="about"
            onClick={(event) => {
              event.currentTarget.focus()
              setAbout(true)
            }}
          >
            {text.about}
          </button>
          <button type="button" onClick={() => void runMenuAction(quitApp)}>
            {text.quit}
          </button>
        </nav>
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
          <input type="search" value={query} onChange={(event) => search(event.target.value)} />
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
      {about && (
        <Modal
          className="report-dialog"
          labelledBy={aboutHeading}
          onDismiss={() => setAbout(false)}
        >
          <h2 id={aboutHeading}>{text.about}</h2>
          <p>{text.aboutText}</p>
          <div className="report-actions">
            <button type="button" data-initial-focus onClick={() => setAbout(false)}>
              {text.close}
            </button>
          </div>
        </Modal>
      )}
      {saved && (
        <p className="settings-saved" role="status">
          {text.preferences.saved}
        </p>
      )}
    </div>
  )
}
