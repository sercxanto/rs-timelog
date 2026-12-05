import type { SettingsStatusView } from '../bindings/SettingsStatusView'
import { localizeMessage, useTexts } from '../i18n'

/** Says that the settings file cannot be used, and what follows from that. */
export function SettingsWarning({ status }: { status: SettingsStatusView }) {
  const text = useTexts()
  const { error, errorMessage, addingDisabled, logPath, language } = status
  if (error === null && errorMessage === null) return null

  return (
    <div role="alert" className="banner banner-warning">
      <p>{text.settingsInvalid}</p>
      {addingDisabled ? (
        <p>
          <strong>{text.settingsBlocked}</strong>
        </p>
      ) : (
        <p>{text.logInUse(logPath)}</p>
      )}
      <p>
        <code>{errorMessage ? localizeMessage(errorMessage, language) : error}</code>
      </p>
    </div>
  )
}
