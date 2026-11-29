import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import {
  completeFirstStart,
  getDayView,
  getFooter,
  getStartupState,
  onLogChanged,
  onWindowFocus,
} from './api'
import { App } from './App'
import { dayView, deferred, firstStartInfo, footerView } from './testData'
import type { StartupState } from './bindings/StartupState'

vi.mock('./api')

const entryField = () => screen.queryByRole('combobox', { name: 'New entry' })

describe('App', () => {
  // What the main window listens to.
  beforeEach(() => {
    vi.mocked(onLogChanged).mockResolvedValue(() => {})
    vi.mocked(onWindowFocus).mockResolvedValue(() => {})
    vi.mocked(getFooter).mockResolvedValue(footerView())
  })

  it('shows_nothing_of_either_window_until_the_state_is_known', () => {
    vi.mocked(getStartupState).mockReturnValue(deferred<StartupState>().promise)
    render(<App />)
    expect(getStartupState).toHaveBeenCalled()
    expect(screen.queryByRole('button')).toBeNull()
    expect(entryField()).toBeNull()
    // Reading the log would use the file chosen before the user has.
    expect(getDayView).not.toHaveBeenCalled()
  })

  it('shows_the_main_window_after_an_earlier_first_start', async () => {
    vi.mocked(getStartupState).mockResolvedValue({ kind: 'ready' })
    vi.mocked(getDayView).mockResolvedValue(dayView())
    render(<App />)
    expect(await screen.findByRole('heading', { name: '2026-11-26' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Continue' })).toBeNull()
  })

  it('goes_from_the_first_start_to_the_main_window', async () => {
    vi.mocked(getStartupState).mockResolvedValue({ kind: 'firstStart', info: firstStartInfo() })
    vi.mocked(completeFirstStart).mockResolvedValue(undefined)
    vi.mocked(getDayView).mockResolvedValue(dayView())
    const user = userEvent.setup()
    render(<App />)
    const button = await screen.findByRole('button', { name: 'Continue' })
    expect(entryField()).toBeNull()
    expect(getDayView).not.toHaveBeenCalled()

    await user.click(button)

    expect(await screen.findByRole('heading', { name: '2026-11-26' })).toBeTruthy()
    expect(entryField()).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Continue' })).toBeNull()
  })

  it('says_why_it_cannot_start', async () => {
    vi.mocked(getStartupState).mockRejectedValue('command get_startup_state not found')
    render(<App />)
    expect((await screen.findByRole('alert')).textContent).toBe(
      'command get_startup_state not found',
    )
    expect(getDayView).not.toHaveBeenCalled()
  })
})
