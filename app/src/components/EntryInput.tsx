import {
  type KeyboardEvent,
  type SyntheticEvent,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'
import { browseHistory, getSuggestions } from '../api'
import type { SuggestionView } from '../bindings/SuggestionView'
import { errorMessage } from '../format'
import { SuggestionList } from './SuggestionList'

const SEVERAL_LINES =
  'Nothing was inserted: the text has more than one line, but an entry is a single line.'

/** Where the cursor goes, or what gets selected, once the text is shown. */
interface Selection {
  start: number
  end: number
}

/**
 * The field for new entries. It keeps the text if `onSubmit` rejects, and shows
 * why. It takes no text of several lines.
 *
 * While typing it suggests earlier entries in a list above it, and Page Up and
 * Page Down page through them. `onTextChange` hears of every new text.
 */
export function EntryInput({
  onSubmit,
  onTextChange,
}: {
  onSubmit: (text: string) => Promise<void>
  onTextChange?: (text: string) => void
}) {
  const [text, setText] = useState('')
  const [error, setError] = useState<string | null>(null)
  // Set while text of several lines has just been kept out.
  const [refused, setRefused] = useState(false)
  const [suggestions, setSuggestions] = useState<SuggestionView[]>([])
  const [open, setOpen] = useState(false)
  const [selected, setSelected] = useState<number | null>(null)
  const [selection, setSelection] = useState<Selection | null>(null)
  const input = useRef<HTMLInputElement>(null)
  // A second submit of the same text would add the entry twice.
  const pending = useRef(false)
  // Number of the latest request for suggestions whose response may be shown.
  const latestSuggestions = useRef(0)
  // Where paging through the history has got to, 0 for the text as typed, and
  // that text.
  const position = useRef(0)
  const undo = useRef('')
  // Changed by the user's every change, which outdates the steps under way.
  const edits = useRef(0)
  // The steps through the history, one after the other.
  const browsing = useRef(Promise.resolve())
  const reported = useRef(text)
  const listId = useId()

  useEffect(() => input.current?.focus(), [])

  useEffect(() => {
    if (text === reported.current) return
    reported.current = text
    onTextChange?.(text)
  }, [text, onTextChange])

  useLayoutEffect(() => {
    if (selection) input.current?.setSelectionRange(selection.start, selection.end)
  }, [selection])

  /** Closes the list until the user changes the text again. */
  function close() {
    latestSuggestions.current += 1
    setOpen(false)
    setSelected(null)
  }

  /** Asks for the suggestions for `typed`, and shows them if they are still wanted. */
  async function suggest(typed: string) {
    const request = ++latestSuggestions.current
    try {
      const found = await getSuggestions(typed)
      if (request !== latestSuggestions.current) return
      setSuggestions(found)
      setSelected(null)
      setOpen(found.length > 0)
    } catch {
      // Typing goes on without suggestions.
      if (request === latestSuggestions.current) setOpen(false)
    }
  }

  /** Starts paging the history from the text as the user has left it. */
  function forgetHistory() {
    position.current = 0
    edits.current += 1
  }

  /** What the user has typed or pasted. */
  function change(next: string) {
    setRefused(false)
    setText(next)
    forgetHistory()
    void suggest(next)
  }

  /** Puts `next` into the field, with `start` to `end` selected. */
  function show(next: string, start = next.length, end = next.length) {
    setText(next)
    setSelection({ start, end })
  }

  function pick(index: number) {
    close()
    forgetHistory()
    show(suggestions[index].text)
  }

  /** Moves `delta` steps through the history, after the steps asked for before. */
  function page(delta: number) {
    close()
    if (position.current === 0) undo.current = text
    const edit = edits.current
    browsing.current = browsing.current.then(async () => {
      if (edit !== edits.current) return
      try {
        const step = await browseHistory(undo.current, position.current, delta)
        if (edit !== edits.current) return
        position.current = step.position
        if (step.text === null) show(undo.current)
        else show(step.text, undo.current.length)
      } catch {
        // The field stays as it is.
      }
    })
  }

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

  async function submit() {
    setRefused(false)
    close()
    if (pending.current || !text.trim()) return
    pending.current = true
    forgetHistory()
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

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    const last = suggestions.length - 1
    switch (event.key) {
      case 'ArrowDown':
        if (!open) return
        setSelected(selected === null ? 0 : Math.min(selected + 1, last))
        break
      case 'ArrowUp':
        if (!open) return
        setSelected(selected === null ? last : selected === 0 ? null : selected - 1)
        break
      case 'Escape':
        if (!open) return
        close()
        break
      case 'Enter':
        if (open && selected !== null) pick(selected)
        else void submit()
        break
      case 'PageUp':
        page(1)
        break
      case 'PageDown':
        page(-1)
        break
      default:
        return
    }
    event.preventDefault()
  }

  return (
    <form
      className="entry-input"
      onSubmit={(event) => {
        event.preventDefault()
        void submit()
      }}
    >
      <div className="entry-input-row">
        <div className="entry-field">
          {open && (
            <SuggestionList
              id={listId}
              suggestions={suggestions}
              selected={selected}
              onPick={pick}
            />
          )}
          <input
            ref={input}
            type="text"
            role="combobox"
            aria-label="New entry"
            aria-autocomplete="list"
            aria-expanded={open}
            aria-controls={listId}
            aria-activedescendant={open && selected !== null ? `${listId}-${selected}` : undefined}
            autoComplete="off"
            value={text}
            onChange={(event) => change(event.target.value)}
            onKeyDown={onKeyDown}
            onBlur={close}
            onPaste={(event) => refuseSeveralLines(event, event.clipboardData)}
            onDrop={(event) => refuseSeveralLines(event, event.dataTransfer)}
          />
        </div>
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
