/**
 * Keeps the webview from opening what is dragged onto the window.
 *
 * Tauri's own handling of drops is switched off (`dragDropEnabled`), because on
 * Windows it keeps text from being dropped into the entry field. Without it, the
 * webview would show a dropped file, or a link dropped anywhere, in place of the
 * app. Text dropped into a text field is all that is let through; the field
 * itself decides whether to take it.
 *
 * Returns a function that ends the refusing.
 */
export function refuseForeignDrops(target: Window): () => void {
  const refuse = (event: Event) => {
    const { dataTransfer } = event as DragEvent
    const files = dataTransfer?.types.includes('Files') ?? false
    if (!files && isTextField(event.target)) return
    event.preventDefault()
    if (dataTransfer) dataTransfer.dropEffect = 'none'
  }
  target.addEventListener('dragover', refuse)
  target.addEventListener('drop', refuse)
  return () => {
    target.removeEventListener('dragover', refuse)
    target.removeEventListener('drop', refuse)
  }
}

function isTextField(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.closest('input, textarea') !== null)
  )
}
