import type { AtOfficeView } from '../bindings/AtOfficeView'
import type { FooterView } from '../bindings/FooterView'
import type { TimeLeftView } from '../bindings/TimeLeftView'
import type { TotalsView } from '../bindings/TotalsView'
import { formatMinutes } from '../format'

/** The details of a sum: the week, and the average over the days worked. */
function details(week: number, perDay: number | undefined): string {
  const thisWeek = `${formatMinutes(week)} this week`
  return perDay === undefined ? thisWeek : `${thisWeek}, ${formatMinutes(perDay)} per day`
}

function timeLeftText(timeLeft: TimeLeftView): string {
  if (timeLeft.kind === 'left') {
    return `Time left: ${formatMinutes(timeLeft.minutes)} (until ${timeLeft.until})`
  }
  return (
    `Time left: ${formatMinutes(0)} (should have finished at ${timeLeft.finishedAt}, ` +
    `${formatMinutes(timeLeft.minutes)} overtime)`
  )
}

function atOfficeText(atOffice: AtOfficeView): string {
  const present = formatMinutes(atOffice.presentMinutes)
  const rest = formatMinutes(atOffice.minutes)
  return atOffice.kind === 'left'
    ? `At office: ${present} (${rest} left)`
    : `At office: ${present} (${rest} overtime)`
}

/**
 * The sums of the day and of its week, and for today what is left of the working
 * time and how long the user has been at the office.
 */
export function Footer({ footer }: { footer: FooterView }) {
  const { day, week, perDay } = footer
  const field = (key: keyof TotalsView) => details(week[key], perDay?.[key])
  return (
    <footer className="footer">
      <p>{`Work: ${formatMinutes(day.workMinutes)} (${field('workMinutes')})`}</p>
      <p>{`Slacking: ${formatMinutes(day.slackMinutes)} (${field('slackMinutes')})`}</p>
      {footer.timeLeft && <p>{timeLeftText(footer.timeLeft)}</p>}
      {footer.atOffice && <p>{atOfficeText(footer.atOffice)}</p>}
    </footer>
  )
}
