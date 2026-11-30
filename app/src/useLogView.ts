import { useCallback, useEffect, useRef, useState } from 'react'
import { addEntry, getLogView } from './api'
import type { LogView } from './bindings/LogView'
import type { LogViewRequest } from './bindings/LogViewRequest'
import type { PeriodView } from './bindings/PeriodView'
import type { LanguageView } from './bindings/LanguageView'
import type { MessageView } from './bindings/MessageView'
import { localizedError } from './i18n'

type Selection = Omit<LogViewRequest, 'refresh'>
export type AppendProblem = string | MessageView[]
const initialSelection: Selection = { date: null, period: 'day', detail: null, query: '' }

/** The requested log view and the last successful response. */
export function useLogView(
  setAddProblem: (problem: AppendProblem | null) => void,
  initialQuery = '',
  language: LanguageView = 'en',
) {
  const [displayed, setDisplayed] = useState<{ view: LogView; period: PeriodView } | null>(null)
  const [selection, setSelection] = useState({ ...initialSelection, query: initialQuery })
  const [error, setError] = useState<string | null>(null)
  const wanted = useRef(selection)
  const latest = useRef(0)
  const refreshing = useRef<Promise<LogView> | null>(null)
  const choices = useRef(0)

  const choose = useCallback((changes: Partial<Selection>) => {
    wanted.current = { ...wanted.current, ...changes }
    setSelection(wanted.current)
  }, [])

  const load = useCallback(
    async (refresh: boolean) => {
      const request = ++latest.current
      const selection = wanted.current
      let reading: Promise<LogView> | null = null
      let refreshError: string | null = null
      try {
        // A cached selection must see an external change already being read.
        // Only the latest waiting selection needs to project the updated cache.
        if (!refresh && refreshing.current) {
          try {
            await refreshing.current
          } catch (failure) {
            refreshError = localizedError(failure, language)
          }
          if (request !== latest.current) return
        }
        reading = getLogView({ ...selection, refresh })
        if (refresh) refreshing.current = reading
        const view = await reading
        if (request !== latest.current) return
        if (view.followsToday && selection.date !== null) choose({ date: null })
        setDisplayed({ view, period: selection.period })
        setError(refreshError)
      } catch (failure) {
        if (request === latest.current) setError(localizedError(failure, language))
      } finally {
        if (refreshing.current === reading) refreshing.current = null
      }
    },
    [choose, language],
  )

  /** Reads the selected period afresh. The last successful view stays on error. */
  const reload = useCallback(() => load(true), [load])

  /** Changes the selection using the cached log. */
  const select = useCallback(
    (changes: Partial<Selection>) => {
      choices.current += 1
      choose(changes)
      return load(false)
    },
    [choose, load],
  )

  /**
   * Rejects when the write failed or may have failed. Once the entry is in the
   * file, any remaining write or read problem goes into the banner.
   */
  const add = useCallback(
    async (text: string) => {
      const choicesBefore = choices.current
      setAddProblem(null)
      const { view: today, problem, warnings } = await addEntry(text)
      setAddProblem(warnings.length > 0 ? warnings : problem)
      if (choices.current !== choicesBefore) {
        // The selection changed after the write started. Project it again from
        // the updated cache, or retry the read if the append did not update it.
        void load(!today)
      } else if (today) {
        // A successful read after the append populated the cache for this view.
        choose({ date: null })
        void load(false)
      }
    },
    [choose, load, setAddProblem],
  )

  useEffect(() => {
    void reload()
  }, [reload])

  return {
    view: displayed?.view ?? null,
    displayedPeriod: displayed?.period,
    selection,
    error,
    select,
    reload,
    add,
  }
}
