import { useEffect, useRef } from 'react'
import type { DayEntryView } from '../bindings/DayEntryView'
import { formatMinutes } from '../format'

/** The entries of the day `date`, one per row. */
export function EntryList(props: { date: string | undefined; entries: DayEntryView[] }) {
  const { date, entries } = props
  const list = useRef<HTMLDivElement>(null)
  const last = entries.at(-1)
  // Tells one latest entry from another. Not by the line, which changes with any
  // line added further up.
  const latest = last && JSON.stringify([last.time, last.durationMinutes, last.text])

  // Like gtimelog, show the latest entries of a long day. Reading the day again
  // must not take the user away from the entries looked at.
  useEffect(() => {
    if (list.current) list.current.scrollTop = list.current.scrollHeight
  }, [date, latest])

  return (
    <div className="entry-list" ref={list}>
      <table aria-label="Entries">
        <tbody>
          {entries.map((entry) => (
            <tr key={entry.line} className={`entry-${entry.kind}`}>
              <td className="entry-time">{entry.time}</td>
              <td className="entry-duration">
                {entry.durationMinutes === null ? '' : formatMinutes(entry.durationMinutes)}
              </td>
              <td className="entry-text">{entry.text}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
