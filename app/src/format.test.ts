import { describe, expect, it } from 'vitest'
import { formatDuration, formatMinutes } from './format'

describe('formatMinutes', () => {
  it('formats minutes as hours and two digits of minutes', () => {
    expect(formatMinutes(0)).toBe('0:00')
    expect(formatMinutes(90)).toBe('1:30')
    expect(formatMinutes(605)).toBe('10:05')
  })
})

describe('formatDuration', () => {
  it.each([
    [0, '0 h 0 min'],
    [60, '1 h 0 min'],
    [125, '2 h 5 min'],
  ])('formats %i minutes', (minutes, expected) => {
    expect(formatDuration(minutes as number)).toBe(expected)
  })
})
