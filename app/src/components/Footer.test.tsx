import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { FooterView } from '../bindings/FooterView'
import { footerView } from '../testData'
import { Footer } from './Footer'

/** The lines of the footer as text. */
function shown(footer: FooterView) {
  render(<Footer footer={footer} />)
  return [...screen.getByRole('contentinfo').children].map((line) => line.textContent)
}

describe('Footer', () => {
  it('shows_all_four_lines_for_today', () => {
    expect(shown(footerView())).toEqual([
      'Work: 2:00 (10:30 this week, 5:15 per day)',
      'Slacking: 0:20 (0:20 this week, 0:10 per day)',
      'Time left: 5:35 (until 17:00)',
      'At office: 2:45 (6:15 left)',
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
      'Time left: 0:00 (should have finished at 11:00, 0:25 overtime)',
      'At office: 9:30 (0:30 overtime)',
    ])
  })

  it('shows_only_work_and_slacking_for_another_day', () => {
    expect(
      shown(footerView({ isToday: false, sinceLastMinutes: null, timeLeft: null, atOffice: null })),
    ).toEqual([
      'Work: 2:00 (10:30 this week, 5:15 per day)',
      'Slacking: 0:20 (0:20 this week, 0:10 per day)',
    ])
  })

  it('leaves_out_a_line_that_has_no_value', () => {
    expect(shown(footerView({ timeLeft: null, atOffice: null }))).toHaveLength(2)
  })

  it('shows_the_short_form_without_a_per_day_value', () => {
    expect(shown(footerView({ perDay: null })).slice(0, 2)).toEqual([
      'Work: 2:00 (10:30 this week)',
      'Slacking: 0:20 (0:20 this week)',
    ])
  })
})
