import { useCallback, useEffect, useRef, useState } from 'react'
import { addEntry, getDayView } from './api'
import type { DayView } from './bindings/DayView'
import { errorMessage } from './format'

/**
 * The day the main window shows, and the ways to change it.
 *
 * Unless the user has chosen another day, `reload` follows the current one, so a
 * new day shows up after midnight.
 */
export function useDayView() {
  const [view, setView] = useState<DayView | null>(null)
  const [error, setError] = useState<string | null>(null)
  // What is wrong with the last entry although it was added. Of its own, as
  // reading the day again, which the entry itself causes, must not make it go
  // away. The next entry does.
  const [addProblem, setAddProblem] = useState<string | null>(null)
  // The day to reload, undefined for the current one.
  const wanted = useRef<string>(undefined)
  // Number of the latest request whose response may still be shown.
  const latest = useRef(0)
  // How often the user has chosen a day.
  const choices = useRef(0)

  const apply = useCallback((next: DayView) => {
    wanted.current = next.isToday ? undefined : next.date
    setView(next)
    setError(null)
  }, [])

  /** Reads the wanted day again. Never rejects, failures end up in `error`. */
  const reload = useCallback(async () => {
    const request = ++latest.current
    try {
      const next = await getDayView(wanted.current)
      if (request === latest.current) apply(next)
    } catch (failure) {
      if (request === latest.current) setError(errorMessage(failure))
    }
  }, [apply])

  /** Goes to the day `date`, without one to the current day. */
  const show = useCallback(
    (date?: string) => {
      choices.current += 1
      wanted.current = date
      return reload()
    },
    [reload],
  )

  /**
   * Adds an entry and shows today with it. Rejects if it was not added, or may
   * not have been. Resolves once it is in the file: a problem that remains, say
   * that today could not be read again, ends up in `addProblem`.
   */
  const add = useCallback(
    async (text: string) => {
      const choicesBefore = choices.current
      setAddProblem(null)
      const { view: today, problem } = await addEntry(text)
      setAddProblem(problem)
      if (choices.current !== choicesBefore) {
        // The user has moved on meanwhile. Stay there, but read that day again,
        // as it may have been read before the entry was written.
        void reload()
        return
      }
      if (today) {
        // So may the responses still under way: they are outdated now.
        latest.current += 1
        apply(today)
      }
      // Without a view, the one shown stays.
    },
    [apply, reload],
  )

  useEffect(() => {
    void reload()
  }, [reload])

  return { view, error, addProblem, show, reload, add }
}
