import type { ReactNode } from 'react'
import type { LogView } from '../bindings/LogView'
import type { SearchTotalsView } from '../bindings/SearchTotalsView'
import type { FooterView } from '../bindings/FooterView'
import type { TotalsView } from '../bindings/TotalsView'
import { formatMinutes } from '../format'
import { useTexts } from '../i18n'

/**
 * The sums of the day and of its week, and for today what is left of the working
 * time and how long the user has been at the office.
 */
export function Footer({ footer, children }: { footer: FooterView; children?: ReactNode }) {
  const text = useTexts()
  const { day, week, perDay, timeLeft, atOffice } = footer
  const times = (key: keyof TotalsView) => {
    const total = formatMinutes(week[key])
    const details =
      perDay === null
        ? text.weekTime(total)
        : text.weekTimePerDay(total, formatMinutes(perDay[key]))
    return text.dayTime(formatMinutes(day[key]), details)
  }
  return (
    <footer className="footer">
      <p>{text.work(times('workMinutes'))}</p>
      <p>{text.slack(times('slackMinutes'))}</p>
      {timeLeft && (
        <p>
          {timeLeft.kind === 'left'
            ? text.workLeft(formatMinutes(timeLeft.minutes), timeLeft.until)
            : text.workOvertime(timeLeft.finishedAt, formatMinutes(timeLeft.minutes))}
        </p>
      )}
      {atOffice && (
        <p>
          {(atOffice.kind === 'left' ? text.officeLeft : text.officeOvertime)(
            formatMinutes(atOffice.presentMinutes),
            formatMinutes(atOffice.minutes),
          )}
        </p>
      )}
      {children}
    </footer>
  )
}

export function PeriodFooter({ view }: { view: LogView }) {
  const text = useTexts()
  const { totals, perDay, searchTotals } = view
  const amount = (key: keyof TotalsView) => {
    const total = formatMinutes(totals[key])
    return perDay ? text.timePerDay(total, formatMinutes(perDay[key])) : total
  }
  return (
    <footer className="footer">
      <p>{text.work(amount('workMinutes'))}</p>
      <p>{text.slack(amount('slackMinutes'))}</p>
      {searchTotals && <SearchTime totals={searchTotals} />}
    </footer>
  )
}

export function SearchTime({ totals }: { totals: SearchTotalsView }) {
  const text = useTexts()
  return (
    <p>
      {text.searchTime(
        formatMinutes(totals.matchingMinutes),
        formatMinutes(totals.perDayMinutes),
        totals.weekMinutes === null ? null : formatMinutes(totals.weekMinutes),
      )}
    </p>
  )
}
