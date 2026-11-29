import { type MouseEvent, useEffect, useRef, useState } from 'react'
import type { SettingsStatusView } from '../bindings/SettingsStatusView'
import { onLogChanged, onWindowFocus, openInEditor } from '../api'
import { errorMessage, formatMinutes } from '../format'
import { useDayView } from '../useDayView'
import { useFooter } from '../useFooter'
import { DiagnosticsBanner } from './DiagnosticsBanner'
import { EntryInput, type EntryInputHandle } from './EntryInput'
import { EntryList } from './EntryList'
import { Footer } from './Footer'
import { LogFileNotice } from './LogFileNotice'
import { SettingsWarning } from './SettingsWarning'

/**
 * Keeps a click on a button from moving the focus away from the entry field.
 * The buttons can still be reached by the keyboard.
 */
function keepFocus(event: MouseEvent) {
  event.preventDefault()
}

/**
 * One day of the log: its entries, the field for new ones and the footer.
 * `settings` is what the app found out about its settings at the start.
 */
export function MainWindow({ settings }: { settings: SettingsStatusView }) {
  const { view, error, addProblem, show, reload, add } = useDayView()
  // Of its own, as reading the day again on a change or the focus must not make
  // it go away.
  const [editorError, setEditorError] = useState<string | null>(null)
  // Why the log file and the focus of the window are not listened to, if the
  // listening could not be started.
  const [listenError, setListenError] = useState<string | null>(null)
  const input = useRef<EntryInputHandle>(null)
  // What is typed in the entry field, which the running time in the footer
  // depends on.
  const [text, setText] = useState('')
  // Asked for again whenever the view is a new one, as the log may have changed.
  const footer = useFooter(view?.date, text, view)

  // The footer knows the clock: when it says that the day shown as today is over,
  // go to the new day. It is not the first answer which counts but every new
  // one, so a day that cannot be left does not make the window reload for ever.
  const dayIsOver = !!view?.isToday && footer?.date === view.date && !footer.isToday
  useEffect(() => {
    if (dayIsOver) void reload()
  }, [footer, dayIsOver, reload])

  // Other programs change the log file too. The focus is there for the cases in
  // which the file cannot be watched. Coming back to the window also means that
  // the user wants to type.
  useEffect(() => {
    let ended = false
    const listening = [
      onLogChanged(reload),
      onWindowFocus(() => {
        void reload()
        input.current?.focus()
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
          onMouseDown={keepFocus}
          aria-label="Previous day"
          disabled={!view}
          onClick={() => void show(view?.prevDate)}
        >
          ◀
        </button>
        <h1>{view?.date}</h1>
        <button
          type="button"
          onMouseDown={keepFocus}
          aria-label="Next day"
          disabled={!view}
          onClick={() => void show(view?.nextDate)}
        >
          ▶
        </button>
        <button type="button" onMouseDown={keepFocus} onClick={() => void show()}>
          Today
        </button>
        <button type="button" onMouseDown={keepFocus} onClick={reloadAfresh}>
          Reload
        </button>
        <button type="button" onMouseDown={keepFocus} onClick={() => void editLog()}>
          Open in editor
        </button>
      </header>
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
      <EntryList date={view?.date} entries={view?.entries ?? []} />
      <div className="entry-line">
        <EntryInput ref={input} onSubmit={add} onTextChange={setText} />
        {footer?.date === view?.date && footer?.sinceLastMinutes != null && (
          <span className="since-last" role="timer" aria-label="Time since the last entry">
            {formatMinutes(footer.sinceLastMinutes)}
          </span>
        )}
      </div>
      {footer && footer.date === view?.date && <Footer footer={footer} />}
    </div>
  )
}
