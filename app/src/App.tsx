import { useCallback, useEffect, useState } from 'react'
import { getStartupState } from './api'
import type { LanguageView } from './bindings/LanguageView'
import type { StartupState } from './bindings/StartupState'
import { FirstStart } from './components/FirstStart'
import { MainWindow } from './components/MainWindow'
import { SettingsRecovery } from './components/SettingsRecovery'
import { catalogFor, localizedError, systemLanguage } from './i18n'

/** How long the first start may take before the window says what it waits for. */
export const STARTUP_HINT_DELAY_MS = 500

/** The dialog of the first start or the main window. */
export function App() {
  const [startup, setStartup] = useState<StartupState | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [slow, setSlow] = useState(false)

  const refreshStartup = useCallback((language: LanguageView) => {
    void getStartupState().then(setStartup, (failure) =>
      setError(`${catalogFor(language).startupFailed} ${localizedError(failure, language)}`),
    )
  }, [])

  useEffect(() => {
    refreshStartup('en')
  }, [refreshStartup])

  // Only the first load is waited for; later ones keep the state they replace.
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
  return <MainWindow settings={startup.settings} />
}
