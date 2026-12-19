import {
  type KeyboardEvent,
  type ReactNode,
  useContext,
  useId,
  useLayoutEffect,
  useRef,
} from 'react'
import { useTexts } from '../i18n'
import { ModalAlertContext } from '../modalAlert'

/**
 * Opens a modal with a header (title and close button) and keeps keyboard navigation inside it,
 * including at the edges. The close button dismisses exactly like Escape.
 */
export function Modal({
  className,
  title,
  onDismiss,
  children,
}: {
  className: string
  title: ReactNode
  onDismiss: () => void
  children: ReactNode
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const alert = useContext(ModalAlertContext)
  const text = useTexts()
  const heading = useId()

  useLayoutEffect(() => {
    const element = dialog.current
    if (!element) return
    const opener = document.activeElement
    if (typeof element.showModal === 'function') element.showModal()
    else element.open = true
    const active = element.querySelector<HTMLElement>('[data-initial-focus]') ?? element
    active.focus()
    return () => {
      if (typeof element.close === 'function') element.close()
      else element.open = false
      if (opener instanceof HTMLElement) opener.focus()
    }
  }, [])

  function onKeyDown(event: KeyboardEvent<HTMLDialogElement>) {
    if (event.defaultPrevented || event.nativeEvent.isComposing) return
    if (event.key === 'Escape') {
      event.preventDefault()
      onDismiss()
      return
    }
    if (event.key !== 'Tab') return
    const element = event.currentTarget
    const stops = Array.from(
      element.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href], [tabindex]'),
    ).filter((control) => {
      if (control.tabIndex < 0 || control.matches(':disabled') || control.closest('[hidden]'))
        return false
      if (!(control instanceof HTMLInputElement) || control.type !== 'radio' || control.checked)
        return true
      return !Array.from(
        element.querySelectorAll<HTMLInputElement>('input[type=radio]:checked'),
      ).some((checked) => checked.name === control.name)
    })
    const active = document.activeElement
    if (
      stops.includes(active as HTMLElement) &&
      active !== (event.shiftKey ? stops[0] : stops.at(-1))
    )
      return
    event.preventDefault()
    const next = event.shiftKey ? stops.at(-1) : stops[0]
    ;(next ?? element).focus()
  }

  return (
    <dialog
      className={className}
      ref={dialog}
      aria-labelledby={heading}
      aria-modal="true"
      onKeyDown={onKeyDown}
      onCancel={(event) => {
        event.preventDefault()
        onDismiss()
      }}
    >
      <header className="dialog-header">
        <h2 id={heading}>{title}</h2>
        <button
          type="button"
          className="dialog-close"
          aria-label={text.closeDialog}
          onClick={onDismiss}
        >
          <svg
            viewBox="0 0 16 16"
            width="16"
            height="16"
            aria-hidden="true"
            focusable="false"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.75"
            strokeLinecap="round"
          >
            <path d="m4 4 8 8M12 4l-8 8" />
          </svg>
        </button>
      </header>
      {alert && (
        <p role="alert" className="banner banner-error modal-alert">
          {alert}
        </p>
      )}
      {children}
    </dialog>
  )
}
