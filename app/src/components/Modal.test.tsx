import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { LanguageView } from '../bindings/LanguageView'
import { LanguageContext } from '../i18n'
import { ModalAlertContext } from '../modalAlert'
import { Modal } from './Modal'

function setup({
  language = 'en',
  alert = null,
}: { language?: LanguageView; alert?: string | null } = {}) {
  const onDismiss = vi.fn<() => void>()
  const user = userEvent.setup()
  render(
    <LanguageContext value={language}>
      <ModalAlertContext value={alert}>
        <Modal className="report-dialog" title="Report" onDismiss={onDismiss}>
          <button type="button" data-initial-focus>
            Inside
          </button>
        </Modal>
      </ModalAlertContext>
    </LanguageContext>,
  )
  return { user, onDismiss }
}

describe('Modal', () => {
  it('labels_the_dialog_with_its_title', () => {
    setup()
    const dialog = screen.getByRole('dialog', { name: 'Report' })
    const heading = screen.getByRole('heading', { name: 'Report', level: 2 })
    expect(dialog.contains(heading)).toBe(true)
    expect(heading.parentElement?.matches('div.dialog-header')).toBe(true)
  })

  it('adds_no_landmark_to_the_dialog', () => {
    setup()
    expect(screen.queryByRole('banner')).toBeNull()
  })

  it('close_button_dismisses_like_escape', async () => {
    const { user, onDismiss } = setup()
    await user.click(screen.getByRole('button', { name: 'Close dialog' }))
    expect(onDismiss).toHaveBeenCalledOnce()
  })

  it('close_button_is_german', () => {
    setup({ language: 'de' })
    expect(screen.getByRole('button', { name: 'Dialog schließen' })).toBeTruthy()
  })

  it('alert_follows_the_header', () => {
    setup({ alert: 'Something failed' })
    const header = document.querySelector('div.dialog-header')!
    const alert = screen.getByRole('alert')
    expect(header.compareDocumentPosition(alert) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('initial_focus_is_unchanged', () => {
    setup()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Inside' }))
  })
})
