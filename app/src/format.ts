/** Formats a number of minutes, which must not be negative, as `H:MM`. */
export function formatMinutes(min: number): string {
  const minutes = String(min % 60).padStart(2, '0')
  return `${Math.floor(min / 60)}:${minutes}`
}

/** The text to show for whatever a command or request was rejected with. */
export function errorMessage(error: unknown): string {
  // Commands reject with a `CommandError`.
  if (typeof error === 'object' && error !== null && 'message' in error) {
    return String(error.message)
  }
  return String(error)
}
