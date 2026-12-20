import { useState } from 'react'
import { openSettingsFile, quitApp, retrySettings } from '../api'
import type { StartupState } from '../bindings/StartupState'
import { catalogFor, localizedError, localizeMessage, useDocumentLanguage } from '../i18n'

type Props = {
  recovery: Extract<StartupState, { kind: 'recovery' }>
  onRetry: (startup: StartupState) => void
}

export function SettingsRecovery({ recovery: { path, error, language }, onRetry }: Props) {
  useDocumentLanguage(language)
  const texts = catalogFor(language).recovery
  const [busy, setBusy] = useState(false)
  const [actionError, setActionError] = useState<string | null>(null)

  async function run(action: () => Promise<void>) {
    setBusy(true)
    setActionError(null)
    try {
      await action()
    } catch (failure) {
      setActionError(localizedError(failure, language))
    } finally {
      setBusy(false)
    }
  }

  return (
    <main className="first-start">
      <h1>{texts.title}</h1>
      <p role="alert">{localizeMessage(error, language)}</p>
      <p>{path}</p>
      {actionError && <p role="alert">{actionError}</p>}
      <div className="settings-actions">
        <button type="button" disabled={busy} onClick={() => void run(openSettingsFile)}>
          {texts.open}
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => void run(async () => onRetry(await retrySettings()))}
        >
          {texts.retry}
        </button>
        <button type="button" disabled={busy} onClick={() => void run(quitApp)}>
          {texts.quit}
        </button>
      </div>
    </main>
  )
}
