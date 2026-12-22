import { useEffect, useEffectEvent, useState } from 'react'
import { onLogChanged, onWindowFocus } from './api'
import type { LanguageView } from './bindings/LanguageView'
import { localizedError } from './i18n'

export function useLogListeners(
  language: LanguageView,
  loadView: () => Promise<void>,
  reload: () => Promise<void>,
  focusEntry: () => void,
): string | null {
  const [listenError, setListenError] = useState<string | null>(null)
  const focus = useEffectEvent(focusEntry)
  // Other programs change the log file too. The focus is there for the cases in
  // which the file cannot be watched. Coming back to the window also means that
  // the user wants to type.
  useEffect(() => {
    let ended = false
    let ready = false
    const listening = [
      onLogChanged(() => {
        if (ready && !ended) void loadView()
      }),
      onWindowFocus(() => {
        if (ready && !ended) {
          void reload()
          focus()
        }
      }),
    ]
    void Promise.allSettled(listening).then((results) => {
      if (ended) return
      const reasons = results.flatMap((result) =>
        result.status === 'rejected' ? [localizedError(result.reason, language)] : [],
      )
      setListenError(reasons.length > 0 ? [...new Set(reasons)].join('; ') : null)
      // The first refresh includes changes that arrived during registration.
      ready = true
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
  }, [language, loadView, reload])

  return listenError
}
