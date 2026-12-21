import { describe, expect, it } from 'vitest'
import type { CommandError } from './bindings/CommandError'
import { localizedError } from './i18n'

describe('localizedError', () => {
  it('translates a command error and includes its detail', () => {
    const error: CommandError = {
      kind: 'failed',
      message: { code: 'readLog', path: '/l', value: null, detail: 'denied', field: null },
    }
    expect(localizedError(error, 'en')).toBe('Could not read /l. denied')
    expect(localizedError(error, 'de')).toBe('/l konnte nicht gelesen werden. denied')
  })

  it('shows the message of a plugin error', () => {
    expect(localizedError(new Error('broken'), 'en')).toBe('broken')
  })

  it('shows other rejections as strings', () => {
    expect(localizedError('invalid args', 'en')).toBe('invalid args')
    expect(localizedError(null, 'en')).toBe('null')
  })
})
