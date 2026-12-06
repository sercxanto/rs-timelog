import { open } from '@tauri-apps/plugin-dialog'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { getDesktopPlatform } from './api'
import type { CommandError } from './bindings/CommandError'
import type { PreferenceError } from './bindings/PreferenceError'
import { catalogFor } from './i18n'
import { chooseLogFile, unrelatedLogPath } from './logFileDialog'

vi.mock('./api')
vi.mock('@tauri-apps/plugin-dialog')

const text = catalogFor('en')
const FILTERS = [
  { name: 'Text files', extensions: ['txt'] },
  { name: 'All files', extensions: ['*'] },
]

describe('chooseLogFile', () => {
  beforeEach(() => {
    vi.mocked(open).mockResolvedValue('/logs/timelog.txt')
  })

  it.each(['linux', 'windows'])('prefers_text_files_on_%s', async (platform) => {
    vi.mocked(getDesktopPlatform).mockResolvedValue(platform)
    expect(await chooseLogFile(text)).toBe('/logs/timelog.txt')
    expect(open).toHaveBeenCalledExactlyOnceWith({
      title: 'Choose log file',
      multiple: false,
      directory: false,
      filters: FILTERS,
    })
  })

  it('uses_no_filter_on_macos', async () => {
    vi.mocked(getDesktopPlatform).mockResolvedValue('macos')
    await chooseLogFile(text)
    expect(open).toHaveBeenCalledExactlyOnceWith({
      title: 'Choose log file',
      multiple: false,
      directory: false,
    })
  })
})

describe('unrelatedLogPath', () => {
  const message = (code: 'unrelatedLogFile' | 'readLog') => ({
    code,
    path: '/home/u/shopping.txt',
    value: null,
    detail: null,
    field: null,
  })

  it('finds_the_path_of_a_command_error', () => {
    const error: CommandError = {
      kind: 'io',
      message: 'contains no log entries',
      localized: message('unrelatedLogFile'),
    }
    expect(unrelatedLogPath(error)).toBe('/home/u/shopping.txt')
  })

  it('finds_the_path_of_a_preference_error', () => {
    const error: PreferenceError = {
      kind: 'validation',
      failure: { message: 'contains no log entries', localized: message('unrelatedLogFile') },
    }
    expect(unrelatedLogPath(error)).toBe('/home/u/shopping.txt')
  })

  it('ignores_other_failures', () => {
    const error: CommandError = { kind: 'io', message: 'x', localized: message('readLog') }
    expect(unrelatedLogPath(error)).toBeNull()
    expect(unrelatedLogPath(new Error('x'))).toBeNull()
    expect(unrelatedLogPath(null)).toBeNull()
  })
})
