import { useRef, useState } from 'react'

/** Block repeated actions and dismissal even before disabled controls render. */
export function useDialogAction() {
  const running = useRef(false)
  const [busy, setBusy] = useState(false)

  async function run(action: () => Promise<void>) {
    if (running.current) return
    running.current = true
    setBusy(true)
    try {
      await action()
    } finally {
      running.current = false
      setBusy(false)
    }
  }

  return { busy, isRunning: () => running.current, run }
}
