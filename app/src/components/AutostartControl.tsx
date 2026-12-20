import { useEffect, useId, useState } from 'react'
import { getAutostartStatus, setAutostart } from '../api'
import type { AutostartChange } from '../bindings/AutostartChange'
import { localizeMessage, useLanguage, useTexts } from '../i18n'

const unavailable: AutostartChange = {
  status: {
    kind: 'unavailable',
    message: { code: 'autostartStatusRead', path: null, value: null, detail: null, field: null },
  },
  error: null,
}

export function AutostartControl() {
  const labels = useTexts().preferences
  const language = useLanguage()
  const hint = useId()
  const [result, setResult] = useState<AutostartChange | null>(null)
  const [changing, setChanging] = useState(false)

  useEffect(() => {
    let closed = false
    getAutostartStatus().then(
      (status) => {
        if (!closed) setResult({ status, error: null })
      },
      () => {
        if (!closed) setResult(unavailable)
      },
    )
    return () => {
      closed = true
    }
  }, [])

  async function change(enabled: boolean) {
    setChanging(true)
    try {
      setResult(await setAutostart(enabled))
    } catch {
      setResult(unavailable)
    } finally {
      setChanging(false)
    }
  }

  const status = result?.status
  return (
    <>
      <label className="settings-choice">
        <input
          type="checkbox"
          aria-describedby={hint}
          checked={status?.kind === 'enabled'}
          disabled={!status || status.kind === 'unavailable' || changing}
          onChange={(event) => void change(event.target.checked)}
        />
        {labels.autostart}
      </label>
      <div id={hint} aria-live="polite">
        <p className="settings-hint">{labels.autostartHint}</p>
        {status?.kind === 'unavailable' && (
          <p>
            {labels.autostartUnknown} — {localizeMessage(status.message, language)}
          </p>
        )}
        {result?.error && <p role="alert">{localizeMessage(result.error, language)}</p>}
      </div>
    </>
  )
}
