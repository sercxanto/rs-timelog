import {
  type ComponentProps,
  type MouseEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react'
import type { DetailLevelView } from '../bindings/DetailLevelView'
import type { PeriodView } from '../bindings/PeriodView'
import type { SettingsStatusView } from '../bindings/SettingsStatusView'
import { onLogChanged, onWindowFocus, openInEditor } from '../api'
import { errorMessage, formatMinutes } from '../format'
import { useEntryDraft, type EntryDraft } from '../useEntryDraft'
import { useLogView } from '../useLogView'
import { useFooter } from '../useFooter'
import { DiagnosticsBanner } from './DiagnosticsBanner'
import { EntryInput, type EntryInputHandle } from './EntryInput'
import { EntryList } from './EntryList'
import { Footer, PeriodFooter, SearchTime } from './Footer'
import { LogFileNotice } from './LogFileNotice'
import { ReportDialog } from './ReportDialog'
import { SettingsWarning } from './SettingsWarning'

/**
 * Keeps a click on a button from moving the focus away from the entry field.
 * The buttons can still be reached by the keyboard.
 */
function keepFocus(event: MouseEvent) {
  event.preventDefault()
}

/**
 * The selected period of the log, with the field for new entries.
 * `settings` is what the app found out about its settings at the start.
 */
export function MainWindow({ settings }: { settings: SettingsStatusView }) {
  const [applied, setApplied] = useState({ settings, generation: 0 })
  const draft = useEntryDraft()
  const [addProblem, setAddProblem] = useState<string | null>(null)
  useEffect(() => {
    function apply(event: Event) {
      const status = (event as CustomEvent<SettingsStatusView>).detail
      setApplied((previous) => ({ settings: status, generation: previous.generation + 1 }))
    }
    window.addEventListener('preferences-applied', apply)
    return () => window.removeEventListener('preferences-applied', apply)
  }, [])
  return (
    <LogWindow
      key={applied.generation}
      settings={applied.settings}
      draft={draft}
      addProblem={addProblem}
      setAddProblem={setAddProblem}
    />
  )
}

function LogWindow({
  settings,
  draft,
  addProblem,
  setAddProblem,
}: {
  settings: SettingsStatusView
  draft: EntryDraft
  addProblem: string | null
  setAddProblem: (problem: string | null) => void
}) {
  const { view, displayedPeriod, selection, error, select, reload, add } = useLogView(setAddProblem)
  const { period, detail, query } = selection
  const [report, setReport] = useState<Omit<ComponentProps<typeof ReportDialog>, 'onClose'> | null>(
    null,
  )
  // Of its own, as reading the day again on a change or the focus must not make
  // it go away.
  const [editorError, setEditorError] = useState<string | null>(null)
  // Why the log file and the focus of the window are not listened to, if the
  // listening could not be started.
  const [listenError, setListenError] = useState<string | null>(null)
  const input = useRef<EntryInputHandle>(null)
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
        event.defaultPrevented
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

  // Other programs change the log file too. The focus is there for the cases in
  // which the file cannot be watched. Coming back to the window also means that
  // the user wants to type.
  useEffect(() => {
    let ended = false
    const listening = [
      onLogChanged(reload),
      onWindowFocus(() => {
        void reload()
        if (!document.querySelector('dialog[open]')) input.current?.focus()
      }),
    ]
    void Promise.allSettled(listening).then((results) => {
      if (ended) return
      const reasons = results.flatMap((result) =>
        result.status === 'rejected' ? [errorMessage(result.reason)] : [],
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
  }, [reload])

  /** Reads the log again at the request of the user. */
  function reloadAfresh() {
    setEditorError(null)
    void reload()
  }

  async function editLog() {
    setEditorError(null)
    try {
      await openInEditor()
    } catch (failure) {
      setEditorError(errorMessage(failure))
    }
  }

  return (
    <div className="main-window">
      <header className="log-navigation">
        <button
          type="button"
          onMouseDown={keepFocus}
          aria-label={`Previous ${period}`}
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
          aria-label={`Next ${period}`}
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
          Today
        </button>
        <button type="button" onMouseDown={keepFocus} onClick={reloadAfresh}>
          Reload
        </button>
        <button type="button" onMouseDown={keepFocus} onClick={() => void editLog()}>
          Open in editor
        </button>
        <button
          type="button"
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
          Reports…
        </button>
      </header>
      <div className="log-controls">
        <label>
          Period
          <select
            value={period}
            onChange={(event) => void select({ period: event.target.value as PeriodView })}
          >
            <option value="day">Day</option>
            <option value="week">Week</option>
            <option value="month">Month</option>
          </select>
        </label>
        <label>
          View
          <select
            value={detail ?? view?.detail ?? 'chronological'}
            onChange={(event) => void select({ detail: event.target.value as DetailLevelView })}
          >
            <option value="chronological">Chronological</option>
            <option value="grouped">Grouped by title</option>
            <option value="summary">By category</option>
          </select>
        </label>
        <label className="log-search">
          Search
          <input
            type="search"
            value={query}
            onChange={(event) => void select({ query: event.target.value })}
          />
        </label>
        <button type="button" disabled={!query} onClick={() => void select({ query: '' })}>
          Clear search
        </button>
      </div>
      {error && (
        <p role="alert" className="banner banner-error">
          {error}
        </p>
      )}
      {addProblem && (
        <p role="alert" className="banner banner-error">
          {addProblem}
        </p>
      )}
      {listenError && (
        <p role="alert" className="banner banner-error">
          Changes of the log file are not noticed by themselves: {listenError}. Use Reload.
        </p>
      )}
      {editorError && (
        <p role="alert" className="banner banner-error">
          {editorError}
        </p>
      )}
      <SettingsWarning status={settings} />
      {view && <LogFileNotice view={view} addingDisabled={settings.addingDisabled} />}
      {view && <DiagnosticsBanner diagnostics={view.diagnostics} logPath={view.logPath} />}
      <EntryList view={view} period={displayedPeriod} />
      <div className="entry-line">
        <EntryInput ref={input} onSubmit={add} draft={draft} />
        {dayFooter?.sinceLastMinutes != null && (
          <span className="since-last" role="timer" aria-label="Time since the last entry">
            {formatMinutes(dayFooter.sinceLastMinutes)}
          </span>
        )}
      </div>
      {dayFooter ? (
        <Footer footer={dayFooter}>
          {view?.searchTotals && <SearchTime totals={view.searchTotals} />}
        </Footer>
      ) : (
        view && (!isDay || view.searchTotals) && <PeriodFooter view={view} />
      )}
      {report && <ReportDialog {...report} onClose={() => setReport(null)} />}
    </div>
  )
}
