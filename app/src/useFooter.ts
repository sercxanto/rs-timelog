import { useEffect, useState } from 'react'
import { getFooter } from './api'
import type { FooterView } from './bindings/FooterView'

/** How often the footer is asked for again, as time passes without any change. */
const REFRESH_MS = 5000

/**
 * The footer for the day `date`, with `text` being typed in the entry field.
 *
 * It is asked for again when `date` or `text` change, when `version` changes
 * (whatever tells that the log file may have changed) and every 5 seconds, as
 * the clock runs in Rust. It is `null` until there is an answer and when it
 * cannot be had: the view of the day reports why the log file cannot be read.
 */
export function useFooter(date: string | undefined, text: string, version: unknown) {
  const [footer, setFooter] = useState<FooterView | null>(null)

  useEffect(() => {
    if (date === undefined) return
    const day = date
    // Only the latest request may be shown. A request that is still under way
    // when the next one starts, or when this effect ends, is outdated.
    let latest = 0
    let ended = false
    function ask() {
      const request = ++latest
      getFooter(day, text).then(
        (next) => {
          if (!ended && request === latest) setFooter(next)
        },
        () => {
          if (!ended && request === latest) setFooter(null)
        },
      )
    }
    ask()
    const timer = setInterval(ask, REFRESH_MS)
    return () => {
      ended = true
      clearInterval(timer)
    }
  }, [date, text, version])

  return footer
}
