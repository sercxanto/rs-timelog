import type { DayView } from '../bindings/DayView'

/** Says that the settings file cannot be used, and what follows from that. */
export function SettingsWarning({ view }: { view: DayView }) {
  const { settingsError, addingDisabled, logPath } = view
  if (settingsError === null) return null

  return (
    <div role="alert" className="banner banner-warning">
      <p>Settings file is invalid – using defaults.</p>
      {addingDisabled && (
        <p>
          <strong>
            Adding entries is disabled, because the settings file does not tell which log file to
            use. Fix it and restart rs-timelog.
          </strong>
        </p>
      )}
      <p>Log file in use: {logPath}</p>
      {/* Last, as it can be long. */}
      <p>
        <code>{settingsError}</code>
      </p>
    </div>
  )
}
