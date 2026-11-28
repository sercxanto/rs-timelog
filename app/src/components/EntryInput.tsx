import { type SubmitEvent, type SyntheticEvent, useEffect, useRef, useState } from 'react'
import { errorMessage } from '../format'

const SEVERAL_LINES =
  'Nothing was inserted: the text has more than one line, but an entry is a single line.'

/**
 * The field for new entries. It keeps the text if `onSubmit` rejects, and shows
 * why. It takes no text of several lines.
 */
export function EntryInput({ onSubmit }: { onSubmit: (text: string) => Promise<void> }) {
  const [text, setText] = useState('')
  const [error, setError] = useState<string | null>(null)
  // Set while text of several lines has just been kept out.
  const [refused, setRefused] = useState(false)
  const input = useRef<HTMLInputElement>(null)
  // A second submit of the same text would add the entry twice.
  const pending = useRef(false)

  useEffect(() => input.current?.focus(), [])

  /**
   * Keeps pasted or dropped `data` out if it has a line break between parts which
   * are not blank: the field would remove the break and so join them. Breaks at
   * the ends do no harm, as an entry is trimmed.
   */
  function refuseSeveralLines(event: SyntheticEvent, data: DataTransfer) {
    if (!/[\r\n]/.test(data.getData('text/plain').trim())) return
    event.preventDefault()
    setRefused(true)
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    setRefused(false)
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
          onChange={(event) => {
            setRefused(false)
            setText(event.target.value)
          }}
          onPaste={(event) => refuseSeveralLines(event, event.clipboardData)}
          onDrop={(event) => refuseSeveralLines(event, event.dataTransfer)}
        />
        <button type="submit">Add</button>
      </div>
      {refused && (
        <p role="alert" className="banner banner-error">
          {SEVERAL_LINES}
        </p>
      )}
      {error && (
        <p role="alert" className="banner banner-error">
          {error}
        </p>
      )}
    </form>
  )
}
