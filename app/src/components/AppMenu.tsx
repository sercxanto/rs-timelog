import {
  Fragment,
  type KeyboardEvent,
  type RefObject,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react'
import { Icon } from './icons'

export type AppMenuAction =
  'reload' | 'editor' | 'reports' | 'archive' | 'settings' | 'shortcuts' | 'about' | 'quit'

export type AppMenuItem = {
  action: AppMenuAction
  label: string
  disabled?: boolean
  shortcut?: string
  separatorBefore?: boolean
}

/** A menu button that opens a menu below it. Choosing an item hands focus back to the button. */
export function AppMenu({
  label,
  items,
  onChoose,
  buttonRef,
}: {
  label: string
  items: AppMenuItem[]
  onChoose: (action: AppMenuAction) => void
  buttonRef: RefObject<HTMLButtonElement | null>
}) {
  const [open, setOpen] = useState(false)
  const menuId = useId()
  const root = useRef<HTMLDivElement>(null)
  const menu = useRef<HTMLDivElement>(null)

  const enabledItems = useCallback(
    () =>
      Array.from(
        menu.current?.querySelectorAll<HTMLElement>(
          '[role="menuitem"]:not([aria-disabled="true"])',
        ) ?? [],
      ),
    [],
  )

  // The menu starts at its first item, whichever way it was opened.
  useEffect(() => {
    if (open) enabledItems()[0]?.focus()
  }, [open, enabledItems])

  // A press anywhere else closes the menu and leaves the focus where the press puts it.
  useEffect(() => {
    if (!open) return
    function onPointerDown(event: PointerEvent) {
      if (event.target instanceof Node && !root.current?.contains(event.target)) setOpen(false)
    }
    document.addEventListener('pointerdown', onPointerDown)
    return () => document.removeEventListener('pointerdown', onPointerDown)
  }, [open])

  function close() {
    setOpen(false)
    buttonRef.current?.focus()
  }

  function choose(item: AppMenuItem) {
    if (item.disabled) return
    close()
    onChoose(item.action)
  }

  function onButtonKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    // Enter and Space already open it through the click they cause.
    if (event.key !== 'ArrowDown' || event.altKey || event.nativeEvent.isComposing) return
    event.preventDefault()
    setOpen(true)
  }

  function onMenuKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.nativeEvent.isComposing) return
    const stops = enabledItems()
    const current = stops.indexOf(document.activeElement as HTMLElement)
    let target: HTMLElement | undefined
    switch (event.key) {
      case 'ArrowDown':
        target = stops[(current + 1) % stops.length]
        break
      case 'ArrowUp':
        target = stops[(current <= 0 ? stops.length : current) - 1]
        break
      case 'Home':
        target = stops[0]
        break
      case 'End':
        target = stops.at(-1)
        break
      case 'Escape':
        event.preventDefault()
        close()
        return
      case 'Tab':
        // Moves on from the button, so that the menu does not swallow the key.
        close()
        return
      default:
        return
    }
    event.preventDefault()
    target?.focus()
  }

  return (
    <div className="menu-button" ref={root}>
      <button
        type="button"
        className="icon-button"
        ref={buttonRef}
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={menuId}
        onClick={() => setOpen(!open)}
        onKeyDown={onButtonKeyDown}
      >
        <Icon name="menu" />
      </button>
      {open && (
        <div
          className="app-menu-popup"
          id={menuId}
          role="menu"
          aria-label={label}
          ref={menu}
          onKeyDown={onMenuKeyDown}
        >
          {items.map((item) => (
            <Fragment key={item.action}>
              {item.separatorBefore && <div role="separator" className="app-menu-separator" />}
              <button
                type="button"
                role="menuitem"
                className="app-menu-item"
                data-menu-action={item.action}
                aria-label={item.label}
                aria-disabled={item.disabled ? 'true' : undefined}
                tabIndex={-1}
                onClick={() => choose(item)}
              >
                <span>{item.label}</span>
                {item.shortcut && <kbd>{item.shortcut}</kbd>}
              </button>
            </Fragment>
          ))}
        </div>
      )}
    </div>
  )
}
