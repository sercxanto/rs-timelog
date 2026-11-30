import {
  type ClipboardEvent,
  type DragEvent,
  type KeyboardEvent,
  type Ref,
  type SyntheticEvent,
  useEffect,
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'
import { browseHistory, getSuggestions } from '../api'
import type { SuggestionView } from '../bindings/SuggestionView'
import { errorMessage } from '../format'
import { SuggestionList } from './SuggestionList'

const LINE_BREAK = /[\r\n]/

/** How soon after the end of a composition an Enter belongs to it. */
const COMPOSITION_ENTER_MS = 100

const SEVERAL_LINES =
  'Nothing was inserted: the text has more than one line, but an entry is a single line.'

/** Where the cursor goes, or what gets selected, once the text is shown. */
interface Selection {
  start: number
  end: number
}

/** What the parent can do with the field. */
export interface EntryInputHandle {
  /** Puts the cursor into the field. */
  focus(): void
}

/**
 * The field for new entries. It is empty again as soon as the entry is submitted.
 * If `onSubmit` rejects, the text comes back when the field is still empty, and the
 * message says why; otherwise it names the text that was not added, or, if the
 * rejection is of the kind `maybeWritten`, may not have been. It takes no
 * text of several lines.
 *
 * While typing it suggests earlier entries in a list above it, and Page Up and
 * Page Down page through them. `onTextChange` hears of every new text. `ref`
 * gives the parent a way to put the cursor into the field.
 */
export function EntryInput({
  initialText = '',
  onSubmit,
  onTextChange,
  ref,
}: {
  initialText?: string
  onSubmit: (text: string) => Promise<void>
  onTextChange?: (text: string) => void
  ref?: Ref<EntryInputHandle>
}) {
  const [text, setText] = useState(initialText)
  // Why the last submit failed, and the text it did not add if the field holds
  // other text by now. `maybeWritten` says that it may be in the file after all.
  const [failure, setFailure] = useState<{
    message: string
    notAdded: string | null
    maybeWritten: boolean
  } | null>(null)
  // Set while text of several lines has just been kept out.
  const [refused, setRefused] = useState(false)
  const [suggestions, setSuggestions] = useState<SuggestionView[]>([])
  const [open, setOpen] = useState(false)
  const [selected, setSelected] = useState<number | null>(null)
  const [selection, setSelection] = useState<Selection | null>(null)
  const input = useRef<HTMLInputElement>(null)
  // The text in the field, which is ahead of `text` until React has rendered.
  const current = useRef(initialText)
  // A second submit while one is under way could add an entry twice over.
  const pending = useRef(false)
  // Number of the latest request for suggestions whose response may be shown.
  const latestSuggestions = useRef(0)
  // Where paging through the history has got to, 0 for the text as typed, and
  // that text.
  const position = useRef(0)
  const undo = useRef(initialText)
  // Changed by the user's every change, which outdates the steps under way.
  const edits = useRef(0)
  // The steps through the history, one after the other.
  const browsing = useRef(Promise.resolve())
  const reported = useRef(text)
  // When a composition has just ended, as `timeStamp` of its event. Safari on
  // macOS sends the Enter that ends one only afterwards, as an ordinary Enter.
  const compositionEnded = useRef<number | null>(null)
  const listId = useId()

  useEffect(() => input.current?.focus(), [])

  useImperativeHandle(ref, () => ({ focus: () => input.current?.focus() }), [])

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

  /** Puts `next` into the field. */
  function put(next: string) {
    current.current = next
    setText(next)
  }

  /** What the user has typed or pasted. */
  function change(next: string) {
    setRefused(false)
    put(next)
    forgetHistory()
    void suggest(next)
  }

  /** Puts `next` into the field, with `start` to `end` selected. */
  function show(next: string, start = next.length, end = next.length) {
    put(next)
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
    if (position.current === 0) undo.current = current.current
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
   * Keeps pasted or dropped text out if it would leave a line break between parts
   * which are not blank: the field would remove the break and so join them. Breaks
   * at the ends of the whole text do no harm, as an entry is trimmed.
   */
  function refuseSeveralLines(event: SyntheticEvent, joins: boolean) {
    if (!joins) return
    event.preventDefault()
    setRefused(true)
  }

  function onPaste(event: ClipboardEvent<HTMLInputElement>) {
    const field = event.currentTarget
    const before = field.value.slice(0, field.selectionStart ?? field.value.length)
    const after = field.value.slice(field.selectionEnd ?? field.value.length)
    const pasted = event.clipboardData.getData('text/plain')
    refuseSeveralLines(event, LINE_BREAK.test((before + pasted + after).trim()))
  }

  function onDrop(event: DragEvent<HTMLInputElement>) {
    const dropped = event.dataTransfer.getData('text/plain')
    // Where it lands is not known, so any break next to other text may join words.
    const mixes = event.currentTarget.value !== '' && LINE_BREAK.test(dropped)
    refuseSeveralLines(event, mixes || LINE_BREAK.test(dropped.trim()))
  }

  async function submit() {
    setRefused(false)
    close()
    const entry = current.current
    if (pending.current || !entry.trim()) return
    pending.current = true
    forgetHistory()
    setFailure(null)
    // The field is free at once, and the text comes back if it is not added.
    put('')
    try {
      await onSubmit(entry)
    } catch (rejection) {
      const message = errorMessage(rejection)
      const maybeWritten =
        typeof rejection === 'object' &&
        rejection !== null &&
        'kind' in rejection &&
        rejection.kind === 'maybeWritten'
      if (current.current === '') {
        put(entry)
        setFailure({ message, notAdded: null, maybeWritten })
      } else {
        setFailure({ message, notAdded: entry, maybeWritten })
      }
    } finally {
      pending.current = false
      input.current?.focus()
    }
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    // WebKit may report an Enter with the composed text in `key`.
    const enter = event.key === 'Enter' || event.code === 'Enter' || event.keyCode === 13
    const ended = compositionEnded.current
    compositionEnded.current = null
    // While a composition is active, its keys belong to the input method: the
    // field handles none of them. Only the Enter must not reach the form either.
    // The same goes for an Enter that comes right after the end of one.
    if (
      event.nativeEvent.isComposing ||
      event.keyCode === 229 ||
      (enter && ended !== null && event.timeStamp - ended < COMPOSITION_ENTER_MS)
    ) {
      if (enter) event.preventDefault()
      return
    }
    const last = suggestions.length - 1
    switch (enter ? 'Enter' : event.key) {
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
            aria-controls={open ? listId : undefined}
            aria-activedescendant={open && selected !== null ? `${listId}-${selected}` : undefined}
            autoComplete="off"
            value={text}
            onChange={(event) => change(event.target.value)}
            onKeyDown={onKeyDown}
            onKeyUp={() => (compositionEnded.current = null)}
            onCompositionEnd={(event) => (compositionEnded.current = event.timeStamp)}
            onBlur={() => {
              compositionEnded.current = null
              close()
            }}
            onPaste={onPaste}
            onDrop={onDrop}
          />
        </div>
        <button type="submit">Add</button>
      </div>
      {refused && (
        <p role="alert" className="banner banner-error">
          {SEVERAL_LINES}
        </p>
      )}
      {failure && (
        <p role="alert" className="banner banner-error">
          {failure.message}
          {failure.notAdded !== null && (
            <>
              <br />
              {failure.maybeWritten ? 'Maybe not added' : 'Not added'}: {failure.notAdded}
            </>
          )}
        </p>
      )}
    </form>
  )
}
