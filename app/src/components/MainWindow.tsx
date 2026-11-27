import { useEffect, useState } from 'react'
import { onLogChanged, onWindowFocus, openInEditor } from '../api'
import { errorMessage, formatMinutes } from '../format'
import { useDayView } from '../useDayView'
import { DiagnosticsBanner } from './DiagnosticsBanner'
import { EntryInput } from './EntryInput'
import { EntryList } from './EntryList'

/** One day of the log: its entries, the field for new ones and the totals. */
export function MainWindow() {
  const { view, error, show, reload, add } = useDayView()
  // Of its own, as reading the day again on a change or the focus must not make
  // it go away.
  const [editorError, setEditorError] = useState<string | null>(null)

  // Other programs change the log file too. The focus is there for the cases in
  // which the file cannot be watched.
  useEffect(() => {
    const listening = [onLogChanged(reload), onWindowFocus(reload)]
    return () => {
      // Also ends a listening which is still about to start.
      for (const started of listening) void started.then((stop) => stop())
    }
  }, [reload])

  /** Reads the day again, at the request of the user. */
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
      <header className="day-navigation">
        <button
          type="button"
          aria-label="Previous day"
          disabled={!view}
          onClick={() => void show(view?.prevDate)}
        >
          ◀
        </button>
        <h1>{view?.date}</h1>
        <button
          type="button"
          aria-label="Next day"
          disabled={!view}
          onClick={() => void show(view?.nextDate)}
        >
          ▶
        </button>
        <button type="button" onClick={() => void show()}>
          Today
        </button>
        <button type="button" onClick={reloadAfresh}>
          Reload
        </button>
        <button type="button" onClick={() => void editLog()}>
          Open in editor
        </button>
      </header>
      {error && (
        <p role="alert" className="banner banner-error">
          {error}
        </p>
      )}
      {editorError && (
        <p role="alert" className="banner banner-error">
          {editorError}
        </p>
      )}
      {view?.settingsError && (
        <p role="alert" className="banner banner-warning">
          Settings file is invalid – using defaults: <code>{view.settingsError}</code>
        </p>
      )}
      {view && <DiagnosticsBanner diagnostics={view.diagnostics} logPath={view.logPath} />}
      <EntryList date={view?.date} entries={view?.entries ?? []} />
      <EntryInput onSubmit={add} />
      <footer className="totals">
        {view && (
          <>
            <span>Work {formatMinutes(view.totals.workMinutes)}</span>
            <span>Slacking {formatMinutes(view.totals.slackMinutes)}</span>
          </>
        )}
      </footer>
    </div>
  )
}
