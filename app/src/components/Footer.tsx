import type { ReactNode } from 'react'
import type { LogView } from '../bindings/LogView'
import type { SearchTotalsView } from '../bindings/SearchTotalsView'
import type { FooterView } from '../bindings/FooterView'
import type { TotalsView } from '../bindings/TotalsView'
import { formatDuration, formatMinutes } from '../format'
import { useTexts } from '../i18n'

/**
 * The sums of the day and of its week, and for today what is left of the working
 * time and how long the user has been at the office.
 */
export function Footer({ footer, children }: { footer: FooterView; children?: ReactNode }) {
  const text = useTexts()
  const { day, week, perDay, timeLeft, atOffice } = footer
  const times = (key: keyof TotalsView) => {
    const total = formatDuration(week[key])
    const details =
      perDay === null
        ? text.weekTime(total)
        : text.weekTimePerDay(total, formatDuration(perDay[key]))
    return text.dayTime(formatDuration(day[key]), details)
  }
  return (
    <footer className="footer">
      <p>{text.work(times('workMinutes'))}</p>
      <p>{text.slack(times('slackMinutes'))}</p>
      {timeLeft && (
        <p>
          {timeLeft.kind === 'left'
            ? text.workLeft(formatDuration(timeLeft.minutes), timeLeft.until)
            : text.workOvertime(timeLeft.finishedAt, formatDuration(timeLeft.minutes))}
        </p>
      )}
      {atOffice && (
        <p>
          {(atOffice.kind === 'left' ? text.officeLeft : text.officeOvertime)(
            formatDuration(atOffice.presentMinutes),
            formatDuration(atOffice.minutes),
          )}
        </p>
      )}
      {children}
    </footer>
  )
}

export function PeriodFooter({ view, isDay = false }: { view: LogView; isDay?: boolean }) {
  const text = useTexts()
  const { totals, perDay, searchTotals } = view
  const format = isDay ? formatDuration : formatMinutes
  const amount = (key: keyof TotalsView) => {
    const total = format(totals[key])
    return perDay ? text.timePerDay(total, format(perDay[key])) : total
  }
  return (
    <footer className="footer">
      <p>{text.work(amount('workMinutes'))}</p>
      <p>{text.slack(amount('slackMinutes'))}</p>
      {searchTotals && <SearchTime totals={searchTotals} isDay={isDay} />}
    </footer>
  )
}

export function SearchTime({
  totals,
  isDay = true,
}: {
  totals: SearchTotalsView
  isDay?: boolean
}) {
  const format = isDay ? formatDuration : formatMinutes
  const text = useTexts()
  return (
    <p>
      {text.searchTime(
        format(totals.matchingMinutes),
        format(totals.perDayMinutes),
        totals.weekMinutes === null ? null : format(totals.weekMinutes),
      )}
    </p>
  )
}
