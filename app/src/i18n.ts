import { createContext, useContext, useLayoutEffect } from 'react'
import { errorMessage } from './format'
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

/** Both ordinary Tauri errors and preference failures have a structured message. */
export function localizedError(error: unknown, language: LanguageView): string {
  const failure =
    typeof error === 'object' && error !== null && 'failure' in error ? error.failure : error
  if (
    typeof failure === 'object' &&
    failure !== null &&
    'localized' in failure &&
    failure.localized
  ) {
    return localizeMessage(failure.localized as MessageView, language)
  }
  return errorMessage(failure)
}
