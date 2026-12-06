import { type SubmitEvent, useRef, useState } from 'react'
import { completeFirstStart } from '../api'
import type { FirstStartChoice } from '../bindings/FirstStartChoice'
import type { FirstStartInfo } from '../bindings/FirstStartInfo'
import { catalogFor, localizedError, useDocumentLanguage, type Catalog } from '../i18n'
import { chooseLogFile, unrelatedLogPath } from '../logFileDialog'

/** Says which settings come from gtimelog, and from where. */
function importMessage(
  { importSource, importPath, importedKeys }: FirstStartInfo,
  text: Catalog,
): string {
  if (importSource === 'defaults') return text.importDefaults
  const source = importSource === 'gsettings' ? 'GSettings' : (importPath ?? 'gtimelog')
  if (importedKeys.length === 0) {
    return text.importNone(source)
  }
  return text.importKeys(source, importedKeys.join(', '))
}

/**
 * The dialog of the first start: the user chooses the log file and sees which
 * settings apply. `onDone` is called once they are saved.
 */
export function FirstStart({ info, onDone }: { info: FirstStartInfo; onDone: () => void }) {
  const { candidates, defaultNewPath, hours, officeHours, virtualMidnight, language } = info
  const text = catalogFor(language)
  useDocumentLanguage(language)
  const [choice, setChosen] = useState<FirstStartChoice>(
    candidates.length > 0
      ? { kind: 'useExisting', path: candidates[0] }
      : { kind: 'createNew', path: defaultNewPath },
  )
  // The file last picked in the file dialog.
  const [picked, setPicked] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  // The chosen file was refused as unrelated; the user may confirm it.
  const [unrelated, setUnrelated] = useState(false)
  const [pending, setPending] = useState(false)
  const operating = useRef(false)
  const picker = useRef<HTMLButtonElement>(null)

  /** Another choice needs its own confirmation. */
  function setChoice(next: FirstStartChoice) {
    setChosen(next)
    setUnrelated(false)
    setError(null)
  }

  const files = picked && !candidates.includes(picked) ? [...candidates, picked] : candidates

  async function chooseFile() {
    if (operating.current) return
    operating.current = true
    setPending(true)
    setError(null)
    setUnrelated(false)
    try {
      const path = await chooseLogFile(text)
      // The dialog was cancelled.
      if (path === null) return
      setPicked(path)
      setChoice({ kind: 'useExisting', path })
    } catch (failure) {
      setError(localizedError(failure, language))
    } finally {
      operating.current = false
      setPending(false)
      requestAnimationFrame(() => picker.current?.focus())
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    await complete(false)
  }

  async function complete(confirmUnrelated: boolean) {
    if (operating.current) return
    operating.current = true
    setPending(true)
    setError(null)
    setUnrelated(false)
    try {
      if (confirmUnrelated) await completeFirstStart(choice, true)
      else await completeFirstStart(choice)
      onDone()
    } catch (failure) {
      setError(localizedError(failure, language))
      setUnrelated(unrelatedLogPath(failure) !== null)
      operating.current = false
      setPending(false)
    }
  }

  function option(label: string, value: FirstStartChoice) {
    return (
      <label key={`${value.kind} ${value.path}`}>
        <input
          type="radio"
          name="log-file"
          checked={choice.kind === value.kind && choice.path === value.path}
          onChange={() => setChoice(value)}
        />
        <span>{label}</span>
      </label>
    )
  }

  return (
    <main className="first-start">
      <h1>{text.welcome}</h1>
      <form onSubmit={(event) => void submit(event)}>
        <fieldset disabled={pending}>
          <h2>{text.logFile}</h2>
          {files.map((path) => option(text.useLogFile(path), { kind: 'useExisting', path }))}
          {/* A file that is there is not offered for creation. */}
          {!candidates.includes(defaultNewPath) &&
            option(text.createLogFile(defaultNewPath), {
              kind: 'createNew',
              path: defaultNewPath,
            })}
          <button type="button" ref={picker} onClick={() => void chooseFile()}>
            {text.chooseOtherFile}
          </button>
          <h2>{text.settings}</h2>
          <p>{importMessage(info, text)}</p>
          <p>{text.firstStartSummary(hours, officeHours, virtualMidnight)}</p>
          {error && (
            <div role="alert" className="banner banner-error">
              <p>{error}</p>
              {unrelated && (
                <button type="button" onClick={() => void complete(true)}>
                  {text.useAnyway}
                </button>
              )}
            </div>
          )}
          <div className="first-start-continue">
            <button type="submit">{text.continue}</button>
          </div>
        </fieldset>
      </form>
    </main>
  )
}
