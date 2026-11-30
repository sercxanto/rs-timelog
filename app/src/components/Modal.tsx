import { type KeyboardEvent, type ReactNode, useContext, useLayoutEffect, useRef } from 'react'
import { ModalAlertContext } from '../modalAlert'

/** Opens a modal and keeps keyboard navigation inside it, including at the edges. */
export function Modal({
  className,
  labelledBy,
  onDismiss,
  children,
}: {
  className: string
  labelledBy: string
  onDismiss: () => void
  children: ReactNode
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const alert = useContext(ModalAlertContext)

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
      aria-labelledby={labelledBy}
      aria-modal="true"
      onKeyDown={onKeyDown}
      onCancel={(event) => {
        event.preventDefault()
        onDismiss()
      }}
    >
      {alert && (
        <p role="alert" className="banner banner-error modal-alert">
          {alert}
        </p>
      )}
      {children}
    </dialog>
  )
}
