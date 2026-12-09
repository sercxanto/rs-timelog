import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { refuseForeignDrops } from './dropGuard'

/** A drag event of `type` on `target` carrying data of `types`. */
function drag(target: EventTarget, type: 'dragover' | 'drop', types: string[]) {
  // jsdom has no DragEvent, so a plain event gets the data transfer.
  const event = new Event(type, { bubbles: true, cancelable: true })
  const dataTransfer = { types, dropEffect: 'copy' }
  Object.defineProperty(event, 'dataTransfer', { value: dataTransfer })
  target.dispatchEvent(event)
  return { prevented: event.defaultPrevented, dropEffect: dataTransfer.dropEffect }
}

describe('refuseForeignDrops', () => {
  let stop: () => void
  let field: HTMLInputElement
  let text: HTMLParagraphElement

  beforeEach(() => {
    stop = refuseForeignDrops(window)
    field = document.createElement('input')
    text = document.createElement('p')
    document.body.append(field, text)
  })

  afterEach(() => {
    stop()
    document.body.replaceChildren()
  })

  it.each(['dragover', 'drop'] as const)('leaves_text_%s_on_a_field_alone', (type) => {
    expect(drag(field, type, ['text/plain'])).toEqual({ prevented: false, dropEffect: 'copy' })
  })

  it.each(['dragover', 'drop'] as const)('refuses_a_file_%s_on_a_field', (type) => {
    expect(drag(field, type, ['Files'])).toEqual({ prevented: true, dropEffect: 'none' })
  })

  it.each(['dragover', 'drop'] as const)('refuses_a_file_%s_outside_fields', (type) => {
    expect(drag(text, type, ['Files'])).toEqual({ prevented: true, dropEffect: 'none' })
  })

  it.each(['dragover', 'drop'] as const)('refuses_a_text_%s_outside_fields', (type) => {
    expect(drag(text, type, ['text/plain'])).toEqual({ prevented: true, dropEffect: 'none' })
  })

  it('stops_refusing_when_stopped', () => {
    stop()
    expect(drag(text, 'drop', ['Files']).prevented).toBe(false)
  })
})
