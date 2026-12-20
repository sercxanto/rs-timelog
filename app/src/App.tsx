import { useCallback, useEffect, useRef, useState } from 'react'
import { getStartupState } from './api'
import type { LanguageView } from './bindings/LanguageView'
import type { StartupState } from './bindings/StartupState'
import { FirstStart } from './components/FirstStart'
import { MainWindow } from './components/MainWindow'
import { SettingsRecovery } from './components/SettingsRecovery'
import { catalogFor, localizedError, systemLanguage } from './i18n'
import { useEntryDraft } from './useEntryDraft'

/** How long the first start may take before the window says what it waits for. */
export const STARTUP_HINT_DELAY_MS = 500

/** The dialog of the first start or the main window. */
export function App() {
  const [startup, setStartup] = useState<StartupState | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [slow, setSlow] = useState(false)
  const latest = useRef(0)
  const draft = useEntryDraft()

  const refreshStartup = useCallback((language: LanguageView) => {
    const request = ++latest.current
    void getStartupState().then(
      (next) => {
        if (latest.current === request) setStartup(next)
      },
      (failure) => {
        if (latest.current === request) {
          setError(`${catalogFor(language).startupFailed} ${localizedError(failure, language)}`)
        }
      },
    )
  }, [])

  const leaveLog = useCallback(() => {
    setStartup(null)
    setSlow(false)
    refreshStartup(systemLanguage())
  }, [refreshStartup])

  useEffect(() => {
    refreshStartup('en')
  }, [refreshStartup])

  // Wait before showing a hint when there is no screen to keep visible.
  const pending = !startup && !error
  useEffect(() => {
    if (!pending) return
    const timer = setTimeout(() => setSlow(true), STARTUP_HINT_DELAY_MS)
    return () => clearTimeout(timer)
  }, [pending])

  if (error) {
    return (
      <p role="alert" className="banner banner-error">
        {error}
      </p>
    )
  }
  // The main window reads the log file, which the user may still have to choose.
  if (!startup) {
    return slow ? (
      <p role="status" className="startup-hint">
        {catalogFor(systemLanguage()).lookingForGtimelogSettings}
      </p>
    ) : null
  }
  if (startup.kind === 'firstStart') {
    const { info } = startup
    // Ask again once the settings are saved, using the known language for errors.
    return <FirstStart info={info} onDone={() => refreshStartup(info.language)} />
  }
  if (startup.kind === 'recovery') {
    return <SettingsRecovery recovery={startup} onRetry={setStartup} />
  }
  return <MainWindow settings={startup.settings} draft={draft} onUnavailable={leaveLog} />
}
