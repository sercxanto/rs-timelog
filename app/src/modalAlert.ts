import { createContext } from 'react'

/** Alerts from desktop actions that must remain visible while a modal is open. */
export const ModalAlertContext = createContext<string | null>(null)
