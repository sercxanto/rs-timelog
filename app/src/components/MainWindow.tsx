import { formatMinutes } from '../format'
import { useDayView } from '../useDayView'
import { DiagnosticsBanner } from './DiagnosticsBanner'
import { EntryInput } from './EntryInput'
import { EntryList } from './EntryList'

/** One day of the log: its entries, the field for new ones and the totals. */
export function MainWindow() {
  const { view, error, show, add } = useDayView()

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
      </header>
      {error && (
        <p role="alert" className="banner banner-error">
          {error}
        </p>
      )}
      {view?.settingsError && (
        <p role="alert" className="banner banner-warning">
          Settings file is invalid – using defaults: <code>{view.settingsError}</code>
        </p>
      )}
      {view && <DiagnosticsBanner diagnostics={view.diagnostics} logPath={view.logPath} />}
      <EntryList entries={view?.entries ?? []} />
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
