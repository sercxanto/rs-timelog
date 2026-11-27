import { open } from '@tauri-apps/plugin-dialog'
import { type SubmitEvent, useState } from 'react'
import { completeFirstStart } from '../api'
import type { FirstStartChoice } from '../bindings/FirstStartChoice'
import type { FirstStartInfo } from '../bindings/FirstStartInfo'
import { errorMessage } from '../format'

/** Says which settings come from gtimelog, and from where. */
function importMessage({ importSource, importPath, importedKeys }: FirstStartInfo): string {
  if (importSource === 'defaults') return 'No gtimelog settings found – using defaults'
  const source = importSource === 'gsettings' ? 'GSettings' : importPath
  if (importedKeys.length === 0) {
    return `No settings to take over from gtimelog (${source}) – using defaults`
  }
  return `Settings taken from gtimelog (${source}): ${importedKeys.join(', ')}`
}

/**
 * The dialog of the first start: the user chooses the log file and sees which
 * settings apply. `onDone` is called once they are saved.
 */
export function FirstStart({ info, onDone }: { info: FirstStartInfo; onDone: () => void }) {
  const { candidates, defaultNewPath, hours, officeHours, virtualMidnight } = info
  const [choice, setChoice] = useState<FirstStartChoice>(
    candidates.length > 0
      ? { kind: 'useExisting', path: candidates[0] }
      : { kind: 'createNew', path: defaultNewPath },
  )
  // The file last picked in the file dialog.
  const [picked, setPicked] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  const files = picked && !candidates.includes(picked) ? [...candidates, picked] : candidates

  async function chooseFile() {
    setError(null)
    try {
      const path = await open({ title: 'Choose log file', multiple: false, directory: false })
      // The dialog was cancelled.
      if (path === null) return
      setPicked(path)
      setChoice({ kind: 'useExisting', path })
    } catch (failure) {
      setError(errorMessage(failure))
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    setPending(true)
    setError(null)
    try {
      await completeFirstStart(choice)
      onDone()
    } catch (failure) {
      setError(errorMessage(failure))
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
      <h1>Welcome to rs-timelog</h1>
      <form onSubmit={(event) => void submit(event)}>
        <fieldset disabled={pending}>
          <h2>Log file</h2>
          {files.map((path) => option(`Use ${path}`, { kind: 'useExisting', path }))}
          {/* A file that is there is not offered for creation. */}
          {!candidates.includes(defaultNewPath) &&
            option(`Create new file at ${defaultNewPath}`, {
              kind: 'createNew',
              path: defaultNewPath,
            })}
          <button type="button" onClick={() => void chooseFile()}>
            Choose other file…
          </button>
          <h2>Settings</h2>
          <p>{importMessage(info)}</p>
          <p>
            {`Work per day: ${hours} h · Office hours: ${officeHours} h · ` +
              `A new day starts at ${virtualMidnight}`}
          </p>
          {error && (
            <p role="alert" className="banner banner-error">
              {error}
            </p>
          )}
          <div className="first-start-continue">
            <button type="submit">Continue</button>
          </div>
        </fieldset>
      </form>
    </main>
  )
}
