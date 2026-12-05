import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { FooterView } from '../bindings/FooterView'
import { footerView } from '../testData'
import { Footer, SearchTime } from './Footer'

/** The lines of the footer as text. */
function shown(footer: FooterView) {
  render(<Footer footer={footer} />)
  return [...screen.getByRole('contentinfo').children].map((line) => line.textContent)
}

describe('Footer', () => {
  it('shows_all_four_lines_for_today', () => {
    expect(shown(footerView())).toEqual([
      'Work: 2 h 0 min (10 h 30 min this week, 5 h 15 min per day)',
      'Slacking: 0 h 20 min (0 h 20 min this week, 0 h 10 min per day)',
      'Time left: 5 h 35 min (until 17:00)',
      'At office: 2 h 45 min (6 h 15 min left)',
    ])
  })

  it('shows_the_overtime_variants', () => {
    expect(
      shown(
        footerView({
          timeLeft: { kind: 'overtime', minutes: 25, finishedAt: '11:00' },
          atOffice: { kind: 'overtime', presentMinutes: 570, minutes: 30 },
        }),
      ).slice(2),
    ).toEqual([
      'Time left: 0 h 0 min (should have finished at 11:00, 0 h 25 min overtime)',
      'At office: 9 h 30 min (0 h 30 min overtime)',
    ])
  })

  it('shows_only_work_and_slacking_for_another_day', () => {
    expect(
      shown(footerView({ isToday: false, sinceLastMinutes: null, timeLeft: null, atOffice: null })),
    ).toEqual([
      'Work: 2 h 0 min (10 h 30 min this week, 5 h 15 min per day)',
      'Slacking: 0 h 20 min (0 h 20 min this week, 0 h 10 min per day)',
    ])
  })

  it('leaves_out_a_line_that_has_no_value', () => {
    expect(shown(footerView({ timeLeft: null, atOffice: null }))).toHaveLength(2)
  })

  it('shows_the_short_form_without_a_per_day_value', () => {
    expect(shown(footerView({ perDay: null })).slice(0, 2)).toEqual([
      'Work: 2 h 0 min (10 h 30 min this week)',
      'Slacking: 0 h 20 min (0 h 20 min this week)',
    ])
  })
})

it('formats daily search totals as durations', () => {
  render(
    <Footer footer={footerView()}>
      <SearchTime totals={{ matchingMinutes: 25, perDayMinutes: 60, weekMinutes: 125 }} />
    </Footer>,
  )
  expect(
    screen.getByText('Matching time: 0 h 25 min (2 h 5 min this week, 1 h 0 min per day)'),
  ).toBeTruthy()
})
