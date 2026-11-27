import { useEffect, useRef } from 'react'
import type { DayEntryView } from '../bindings/DayEntryView'
import { formatMinutes } from '../format'

/** The entries of a day, one per row. */
export function EntryList({ entries }: { entries: DayEntryView[] }) {
  const list = useRef<HTMLDivElement>(null)

  // Like gtimelog, show the latest entries of a long day.
  useEffect(() => {
    if (list.current) list.current.scrollTop = list.current.scrollHeight
  }, [entries])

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
