import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { getAppVersion, openAboutLink } from '../api'
import type { CommandError } from '../bindings/CommandError'
import { LanguageContext } from '../i18n'
import { AboutDialog } from './AboutDialog'

vi.mock('../api')

beforeEach(() => {
  vi.mocked(getAppVersion).mockResolvedValue('0.1.0-rc.1')
  vi.mocked(openAboutLink).mockResolvedValue(undefined)
})

function setup(language: 'en' | 'de' = 'en') {
  const onClose = vi.fn()
  const user = userEvent.setup()
  render(
    <LanguageContext.Provider value={language}>
      <AboutDialog onClose={onClose} />
    </LanguageContext.Provider>,
  )
  return { user, onClose }
}

describe('AboutDialog', () => {
  it('shows_version_description_and_licence', async () => {
    setup()
    const dialog = within(screen.getByRole('dialog', { name: 'About rs-timelog' }))
    expect(await dialog.findByText('Version 0.1.0-rc.1')).toBeTruthy()
    expect(dialog.getByText('Record your working time in a plain-text log.')).toBeTruthy()
    expect(dialog.getByText('License: Apache-2.0')).toBeTruthy()
    expect(dialog.getByText(/Inspired by and compatible with/)).toBeTruthy()
    expect(dialog.getByRole('link', { name: 'gtimelog' }).getAttribute('href')).toBe(
      'https://github.com/gtimelog/gtimelog',
    )
    const website = dialog.getByRole('link', { name: 'https://github.com/sercxanto/rs-timelog' })
    expect(website.getAttribute('href')).toBe('https://github.com/sercxanto/rs-timelog')
    expect(dialog.getByText(/Website:/)).toBeTruthy()
  })

  it('opens_links_through_the_app', async () => {
    const { user } = setup()
    await user.click(screen.getByRole('link', { name: 'gtimelog' }))
    expect(openAboutLink).toHaveBeenLastCalledWith('gtimelog')
    await user.click(screen.getByRole('link', { name: 'https://github.com/sercxanto/rs-timelog' }))
    expect(openAboutLink).toHaveBeenLastCalledWith('project')
    expect(openAboutLink).toHaveBeenCalledTimes(2)
    // The click was cancelled, so the webview stays where it is.
    const link = screen.getByRole('link', { name: 'gtimelog' })
    const event = new MouseEvent('click', { bubbles: true, cancelable: true })
    link.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
  })

  it('shows_a_failure_to_open_a_link', async () => {
    const error: CommandError = {
      kind: 'io',
      message: 'Could not open',
      localized: {
        code: 'openLink',
        path: 'https://github.com/gtimelog/gtimelog',
        value: null,
        detail: null,
        field: null,
      },
    }
    vi.mocked(openAboutLink).mockRejectedValue(error)
    const { user } = setup()
    await user.click(screen.getByRole('link', { name: 'gtimelog' }))
    const alert = await within(screen.getByRole('dialog')).findByRole('alert')
    expect(alert.textContent).toBe('Could not open https://github.com/gtimelog/gtimelog.')
  })

  it('is_german_in_german', async () => {
    setup('de')
    const dialog = within(screen.getByRole('dialog', { name: 'Über rs-timelog' }))
    expect(dialog.getByText('Lizenz: Apache-2.0')).toBeTruthy()
    expect(dialog.getByText(/Inspiriert von und kompatibel mit/)).toBeTruthy()
    expect(await dialog.findByText('Version 0.1.0-rc.1')).toBeTruthy()
  })

  it('closes_with_the_button_and_with_escape', async () => {
    const { user, onClose } = setup()
    await waitFor(() => expect(getAppVersion).toHaveBeenCalled())
    const close = screen.getByRole('button', { name: 'Close' })
    expect(document.activeElement).toBe(close)
    await user.click(close)
    expect(onClose).toHaveBeenCalledTimes(1)
    await user.keyboard('{Escape}')
    expect(onClose).toHaveBeenCalledTimes(2)
  })
})
