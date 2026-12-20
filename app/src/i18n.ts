import { createContext, useContext, useLayoutEffect } from 'react'
import type { LanguageView } from './bindings/LanguageView'
import type { MessageView } from './bindings/MessageView'
import { de } from './locales/de'
import { en } from './locales/en'

export type Catalog = typeof en

const catalogs: Record<LanguageView, Catalog> = { en, de }

export function catalogFor(language: LanguageView): Catalog {
  return catalogs[language]
}

/** The language of the system, for what is shown before the settings are known. */
export function systemLanguage(): LanguageView {
  return navigator.language.toLowerCase().startsWith('de') ? 'de' : 'en'
}

export function localizeMessage(message: MessageView, language: LanguageView): string {
  const text = catalogFor(language).messages[message.code](message)
  return message.detail ? `${text} ${message.detail}` : text
}

export const LanguageContext = createContext<LanguageView>('en')

export function useLanguage(): LanguageView {
  return useContext(LanguageContext)
}

export function useTexts(): Catalog {
  return catalogFor(useLanguage())
}

export function useDocumentLanguage(language: LanguageView) {
  useLayoutEffect(() => {
    document.documentElement.lang = language
  }, [language])
}

export function commandMessage(error: unknown): MessageView | null {
  if (typeof error !== 'object' || error === null) return null
  if ('failure' in error) {
    return (error.failure as { localized?: MessageView } | null)?.localized ?? null
  }
  if (!('message' in error)) return null
  const message = error.message
  return typeof message === 'object' && message !== null && 'code' in message
    ? (message as MessageView)
    : null
}

export function localizedError(error: unknown, language: LanguageView): string {
  const message = commandMessage(error)
  if (message) return localizeMessage(message, language)
  return error instanceof Error ? error.message : String(error)
}
