import { useEffect, useState } from 'react'
import { getStartupState } from './api'
import type { StartupState } from './bindings/StartupState'
import { FirstStart } from './components/FirstStart'
import { MainWindow } from './components/MainWindow'
import { localizedError } from './i18n'

/** The dialog of the first start or the main window. */
export function App() {
  const [startup, setStartup] = useState<StartupState | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    getStartupState().then(setStartup, (failure) => setError(localizedError(failure, 'en')))
  }, [])

  // The settings are known only once they are saved.
  function firstStartDone() {
    getStartupState().then(setStartup, (failure) => setError(localizedError(failure, 'en')))
  }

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
    return <FirstStart info={startup.info} onDone={firstStartDone} />
  }
  return <MainWindow settings={startup.settings} />
}
