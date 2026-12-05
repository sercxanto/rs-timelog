import { useEffect, useRef } from 'react'
import type { LogView } from '../bindings/LogView'
import type { PeriodView } from '../bindings/PeriodView'
import { formatDuration, formatMinutes } from '../format'
import { useTexts } from '../i18n'

export function EntryList({
  view,
  period,
}: {
  view: LogView | null
  period: PeriodView | undefined
}) {
  const text = useTexts()
  const list = useRef<HTMLDivElement>(null)
  const { anchorDate, detail, rows } = view ?? {}
  const finalSection = rows?.kind === 'chronological' ? rows.sections.at(-1) : undefined
  const last = finalSection?.entries.at(-1)
  // Using its content rather than its line keeps the scroll position when a
  // reload only inserts or removes lines earlier in the log.
  const latest =
    last && JSON.stringify([finalSection?.date, last.time, last.durationMinutes, last.text])

  useEffect(() => {
    if (list.current) {
      list.current.scrollTop = detail === 'chronological' ? list.current.scrollHeight : 0
    }
  }, [anchorDate, period, detail, latest])

  return (
    <div className="entry-list" ref={list}>
      <table aria-label={text.entries}>
        {rows?.kind === 'chronological' &&
          rows.sections.map((section) => (
            <tbody key={section.date} className="entry-chronological">
              {period !== 'day' && (
                <tr>
                  <th colSpan={3} scope="rowgroup">
                    {section.label}
                  </th>
                </tr>
              )}
              {section.entries.map((entry) => (
                <tr key={entry.line} className={`entry-${entry.kind}`}>
                  <td className="entry-duration">{formatDuration(entry.durationMinutes ?? 0)}</td>
                  <td className="entry-time">
                    ({entry.startTime}–{entry.time})
                  </td>
                  <td className="entry-text">{entry.text}</td>
                </tr>
              ))}
            </tbody>
          ))}
        {rows?.kind === 'aggregated' && (
          <tbody>
            {rows.groups.map((group, index) => (
              <tr
                key={JSON.stringify([group.kind, group.label, index])}
                className={`entry-${group.kind}`}
              >
                <td className="entry-duration">{formatMinutes(group.durationMinutes)}</td>
                <td className="entry-text">{group.label}</td>
              </tr>
            ))}
          </tbody>
        )}
      </table>
    </div>
  )
}
