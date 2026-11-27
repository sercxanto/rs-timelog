import { type SubmitEvent, useEffect, useRef, useState } from 'react'
import { errorMessage } from '../format'

/**
 * The field for new entries. It keeps the text if `onSubmit` rejects, and shows
 * why.
 */
export function EntryInput({ onSubmit }: { onSubmit: (text: string) => Promise<void> }) {
  const [text, setText] = useState('')
  const [error, setError] = useState<string | null>(null)
  const input = useRef<HTMLInputElement>(null)
  // A second submit of the same text would add the entry twice.
  const pending = useRef(false)

  useEffect(() => input.current?.focus(), [])

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    if (pending.current || !text.trim()) return
    pending.current = true
    setError(null)
    try {
      await onSubmit(text)
      // Only what has been entered goes, not what was typed since.
      setText((now) => (now.startsWith(text) ? now.slice(text.length) : now))
    } catch (failure) {
      setError(errorMessage(failure))
    } finally {
      pending.current = false
      input.current?.focus()
    }
  }

  return (
    <form className="entry-input" onSubmit={(event) => void submit(event)}>
      <div className="entry-input-row">
        <input
          ref={input}
          type="text"
          aria-label="New entry"
          autoComplete="off"
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        <button type="submit">Add</button>
      </div>
      {error && (
        <p role="alert" className="banner banner-error">
          {error}
        </p>
      )}
    </form>
  )
}
