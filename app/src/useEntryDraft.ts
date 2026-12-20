import { useState, useRef } from 'react'
import type { AppendProblem } from './useLogView'

/** The user's draft and append outcome survive log switches and settings recovery. */
export function useEntryDraft() {
  const [text, setText] = useState('')
  const [addProblem, setAddProblem] = useState<AppendProblem | null>(null)
  // Why the last submit failed, and the text it did not add if the field holds
  // other text by now. `maybeWritten` says that it may be in the file after all.
  const [failure, setFailure] = useState<{
    rejection: unknown
    notAdded: string | null
    maybeWritten: boolean
  } | null>(null)
  // The text in the field, which is ahead of `text` until React has rendered.
  const current = useRef('')
  // A second submit while one is under way could add an entry twice over.
  const pending = useRef(false)
  /** Puts `next` into the field. */
  function put(next: string) {
    current.current = next
    setText(next)
  }

  async function submit(onSubmit: (entry: string) => Promise<void>) {
    const entry = current.current
    if (pending.current || !entry.trim()) return
    pending.current = true
    setFailure(null)
    // The field is free at once, and the text comes back if it is not added.
    put('')
    try {
      await onSubmit(entry)
    } catch (rejection) {
      const maybeWritten =
        typeof rejection === 'object' &&
        rejection !== null &&
        'kind' in rejection &&
        rejection.kind === 'maybeWritten'
      if (current.current === '') {
        put(entry)
        setFailure({ rejection, notAdded: null, maybeWritten })
      } else {
        setFailure({ rejection, notAdded: entry, maybeWritten })
      }
    } finally {
      pending.current = false
    }
  }
  return { text, failure, addProblem, setAddProblem, current, put, submit }
}

export type EntryDraft = ReturnType<typeof useEntryDraft>
