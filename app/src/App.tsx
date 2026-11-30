import { useCallback, useEffect, useState } from 'react'
import { getStartupState } from './api'
import type { LanguageView } from './bindings/LanguageView'
import type { StartupState } from './bindings/StartupState'
import { FirstStart } from './components/FirstStart'
import { MainWindow } from './components/MainWindow'
import { catalogFor, localizedError } from './i18n'

/** The dialog of the first start or the main window. */
export function App() {
  const [startup, setStartup] = useState<StartupState | null>(null)
  const [error, setError] = useState<string | null>(null)

  const refreshStartup = useCallback((language: LanguageView) => {
    void getStartupState().then(setStartup, (failure) =>
      setError(`${catalogFor(language).startupFailed} ${localizedError(failure, language)}`),
    )
  }, [])

  useEffect(() => {
    refreshStartup('en')
  }, [refreshStartup])

  if (error) {
    return (
      <p role="alert" className="banner banner-error">
        {error}
      </p>
    )
  }
  // The main window reads the log file, which the user may still have to choose.
  if (!startup) return null
  if (startup.kind === 'firstStart') {
    const { info } = startup
    // Ask again once the settings are saved, using the known language for errors.
    return <FirstStart info={info} onDone={() => refreshStartup(info.language)} />
  }
  return <MainWindow settings={startup.settings} />
}
