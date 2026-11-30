import { useEffect, useRef } from 'react'
import type { SuggestionView } from '../bindings/SuggestionView'
import { useTexts } from '../i18n'

/**
 * The earlier entries that fit what is typed, above the entry field. The field
 * keeps the focus and moves the selection; a click picks a suggestion.
 */
export function SuggestionList({
  id,
  suggestions,
  selected,
  onPick,
}: {
  id: string
  suggestions: SuggestionView[]
  selected: number | null
  onPick: (index: number) => void
}) {
  const text = useTexts()
  const list = useRef<HTMLUListElement>(null)

  useEffect(() => {
    if (selected !== null)
      list.current?.children.item(selected)?.scrollIntoView({ block: 'nearest' })
  }, [selected])

  return (
    <ul ref={list} id={id} role="listbox" aria-label={text.suggestions} className="suggestion-list">
      {suggestions.map((suggestion, index) => (
        <li
          key={suggestion.label}
          id={`${id}-${index}`}
          role="option"
          aria-selected={index === selected}
          className={index === selected ? 'suggestion suggestion-selected' : 'suggestion'}
          // Keeps the focus in the field.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => onPick(index)}
        >
          {suggestion.label}
        </li>
      ))}
    </ul>
  )
}
