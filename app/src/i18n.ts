import type { LanguageView } from './bindings/LanguageView'
import type { MessageView } from './bindings/MessageView'
import { de } from './locales/de'
import { en } from './locales/en'

export type Catalog = typeof en

const catalogs: Record<LanguageView, Catalog> = { en, de }

export function catalogFor(language: LanguageView): Catalog {
  return catalogs[language]
}

export function localizeMessage(message: MessageView, language: LanguageView): string {
  const text = catalogFor(language).messages[message.code](message)
  return message.detail ? `${text} ${message.detail}` : text
}
