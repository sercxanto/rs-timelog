import { describe, expect, it } from 'vitest'
import { errorMessage, formatDuration, formatMinutes } from './format'

describe('formatMinutes', () => {
  it('formats minutes as hours and two digits of minutes', () => {
    expect(formatMinutes(0)).toBe('0:00')
    expect(formatMinutes(90)).toBe('1:30')
    expect(formatMinutes(605)).toBe('10:05')
  })
})

describe('errorMessage', () => {
  it('takes the message of a failed command', () => {
    expect(errorMessage({ kind: 'io', message: 'Could not read it' })).toBe('Could not read it')
    expect(errorMessage(new Error('broken'))).toBe('broken')
  })

  it('shows anything else as it is', () => {
    // Tauri rejects with a plain string if a command cannot be called.
    expect(errorMessage('command not found')).toBe('command not found')
    expect(errorMessage(null)).toBe('null')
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
