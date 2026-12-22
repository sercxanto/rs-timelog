import { createRef, useState } from 'react'
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { AppMenu, type AppMenuAction, type AppMenuItem } from './AppMenu'

const items: AppMenuItem[] = [
  { action: 'reload', label: 'Reload log' },
  { action: 'reports', label: 'Reports…', disabled: true },
  { action: 'about', label: 'About rs-timelog', separatorBefore: true },
  { action: 'quit', label: 'Quit rs-timelog', shortcut: 'Ctrl+Q', separatorBefore: true },
]

/** Renders the menu next to a control outside of it. */
function setup() {
  const user = userEvent.setup()
  const onChoose = vi.fn<(action: AppMenuAction) => void>()
  const buttonRef = createRef<HTMLButtonElement>()
  function Menu() {
    const [open, setOpen] = useState(false)
    return (
      <AppMenu
        label="Menu"
        items={items}
        onChoose={onChoose}
        buttonRef={buttonRef}
        open={open}
        onOpenChange={setOpen}
      />
    )
  }
  render(
    <>
      <Menu />
      <p>Elsewhere</p>
      <button type="button">Next control</button>
    </>,
  )
  const button = screen.getByRole('button', { name: 'Menu' })
  const item = (name: string) => screen.getByRole('menuitem', { name })
  return { user, onChoose, button, buttonRef, item }
}

describe('AppMenu', () => {
  it('parent can close the menu', () => {
    const props = {
      label: 'Menu',
      items,
      onChoose: vi.fn(),
      buttonRef: createRef<HTMLButtonElement>(),
      onOpenChange: vi.fn(),
    }
    const { rerender } = render(<AppMenu {...props} open />)
    const button = screen.getByRole('button', { name: 'Menu' })
    expect(screen.getByRole('menu')).toBeTruthy()
    rerender(<AppMenu {...props} open={false} />)
    expect(screen.queryByRole('menu')).toBeNull()
    expect(button.getAttribute('aria-expanded')).toBe('false')
  })

  it('is_a_closed_icon_button_at_first', () => {
    const { button, buttonRef } = setup()
    expect(button).toBe(buttonRef.current)
    expect(button.getAttribute('type')).toBe('button')
    expect(button.classList.contains('icon-button')).toBe(true)
    expect(button.getAttribute('title')).toBe('Menu')
    expect(button.getAttribute('aria-haspopup')).toBe('menu')
    expect(button.getAttribute('aria-expanded')).toBe('false')
    expect(button.querySelector('svg[aria-hidden="true"]')).not.toBeNull()
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it.each(['{Enter}', ' ', '{ArrowDown}'])(
    'opens_with_%s_and_focuses_the_first_item',
    async (key) => {
      const { user, button, item } = setup()
      button.focus()
      await user.keyboard(key)
      const menu = screen.getByRole('menu', { name: 'Menu' })
      expect(button.getAttribute('aria-expanded')).toBe('true')
      expect(button.getAttribute('aria-controls')).toBe(menu.id)
      expect(document.activeElement).toBe(item('Reload log'))
    },
  )

  it('opens_with_a_click', async () => {
    const { user, button, item } = setup()
    await user.click(button)
    expect(screen.getByRole('menu', { name: 'Menu' })).toBeTruthy()
    expect(document.activeElement).toBe(item('Reload log'))
  })

  it('moves_with_arrows_skipping_disabled_items', async () => {
    const { user, button, item } = setup()
    button.focus()
    await user.keyboard('{Enter}')
    expect(document.activeElement).toBe(item('Reload log'))
    await user.keyboard('{ArrowDown}')
    expect(document.activeElement).toBe(item('About rs-timelog'))
    await user.keyboard('{ArrowDown}')
    expect(document.activeElement).toBe(item('Quit rs-timelog'))
    await user.keyboard('{ArrowDown}')
    expect(document.activeElement).toBe(item('Reload log'))
    await user.keyboard('{ArrowUp}')
    expect(document.activeElement).toBe(item('Quit rs-timelog'))
    await user.keyboard('{Home}')
    expect(document.activeElement).toBe(item('Reload log'))
    await user.keyboard('{End}')
    expect(document.activeElement).toBe(item('Quit rs-timelog'))
    await user.keyboard('{ArrowUp}')
    expect(document.activeElement).toBe(item('About rs-timelog'))
  })

  it('escape_closes_and_returns_focus', async () => {
    const { user, button } = setup()
    await user.click(button)
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('menu')).toBeNull()
    expect(document.activeElement).toBe(button)
    expect(button.getAttribute('aria-expanded')).toBe('false')
  })

  it('tab_closes_without_taking_over_the_focus', async () => {
    const { user, onChoose, button } = setup()
    await user.click(button)
    await user.keyboard('{Tab}')
    expect(screen.queryByRole('menu')).toBeNull()
    expect(onChoose).not.toHaveBeenCalled()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Next control' }))
  })

  it('click_outside_closes', async () => {
    const { user, onChoose, button } = setup()
    await user.click(button)
    await user.click(screen.getByText('Elsewhere'))
    expect(screen.queryByRole('menu')).toBeNull()
    expect(onChoose).not.toHaveBeenCalled()
    expect(document.activeElement).not.toBe(button)
  })

  it('closes_with_a_click_on_the_button', async () => {
    const { user, button } = setup()
    await user.click(button)
    await user.click(button)
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it('choosing_closes_focuses_the_button_and_reports_the_action', async () => {
    const { user, onChoose, button, item } = setup()
    await user.click(button)
    let focusWhenCalled: Element | null = null
    onChoose.mockImplementation(() => {
      focusWhenCalled = document.activeElement
    })
    await user.click(item('Quit rs-timelog'))
    expect(onChoose).toHaveBeenCalledOnce()
    expect(onChoose).toHaveBeenCalledWith('quit')
    expect(screen.queryByRole('menu')).toBeNull()
    expect(document.activeElement).toBe(button)
    expect(focusWhenCalled).toBe(button)
  })

  it('chooses_with_enter', async () => {
    const { user, onChoose, button } = setup()
    button.focus()
    await user.keyboard('{ArrowDown}{ArrowDown}{Enter}')
    expect(onChoose).toHaveBeenCalledExactlyOnceWith('about')
    expect(screen.queryByRole('menu')).toBeNull()
    expect(document.activeElement).toBe(button)
  })

  it('ignores_disabled_items', async () => {
    const { user, onChoose, button, item } = setup()
    await user.click(button)
    expect(item('Reports…').getAttribute('aria-disabled')).toBe('true')
    await user.click(item('Reports…'))
    expect(onChoose).not.toHaveBeenCalled()
    expect(screen.getByRole('menu')).toBeTruthy()
  })

  it('shows_separators_and_shortcuts', async () => {
    const { user, button, item } = setup()
    await user.click(button)
    expect(screen.getAllByRole('separator')).toHaveLength(2)
    expect(within(item('Quit rs-timelog')).getByText('Ctrl+Q').tagName).toBe('KBD')
    expect(item('Reload log').querySelector('kbd')).toBeNull()
    expect(screen.getAllByRole('menuitem').map((entry) => entry.dataset.menuAction)).toEqual([
      'reload',
      'reports',
      'about',
      'quit',
    ])
  })
})
