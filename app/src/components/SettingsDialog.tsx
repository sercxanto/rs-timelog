import { type SubmitEvent, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import { getDesktopPlatform, getPreferences, reloadPreferences, savePreferences } from '../api'
import type { PreferenceError } from '../bindings/PreferenceError'
import type { Preferences } from '../bindings/Preferences'
import type { PreferenceValues } from '../bindings/PreferenceValues'
import { type Catalog, localizedError, localizeMessage, useLanguage, useTexts } from '../i18n'
import { chooseArchiveFolder, chooseLogFile, unrelatedLogPath } from '../logFileDialog'
import { Modal } from './Modal'

type Draft = Omit<PreferenceValues, 'hours' | 'officeHours' | 'archiveMonths'> & {
  hours: string
  officeHours: string
  archiveMonths: string
}

function draftFrom(values: PreferenceValues): Draft {
  return {
    ...values,
    hours: String(values.hours),
    officeHours: String(values.officeHours),
    archiveMonths: String(values.archiveMonths),
  }
}

/** Whether the text is a whole number from 1 to 99, as the settings file requires. */
function validMonths(value: string) {
  return /^\d{1,2}$/.test(value) && value !== '0' && !value.startsWith('00')
}

function languageOptions(text: Catalog) {
  return { system: text.preferences.systemLanguage, en: 'English', de: 'Deutsch' }
}

function changesBetween(original: Preferences, draft: Draft, text: Catalog) {
  const { preferences: labels } = text
  const loaded = draftFrom(original.values)
  const fields: Record<keyof Draft, string> = { ...labels, logFile: text.logFile }
  function display(field: keyof Draft, value: Draft[keyof Draft]) {
    if (typeof value === 'boolean') return value ? labels.enabled : labels.disabled
    if (field === 'logFile') return value ?? labels.defaultPath(original.defaultLogPath)
    if (field === 'archiveFolder')
      return value ?? labels.defaultArchiveFolder(original.defaultArchiveFolder)
    if (field === 'language') {
      if (value === 'en' || value === 'de') return languageOptions(text)[value]
      return value === null ? labels.systemLanguage : value || labels.unset
    }
    if (field === 'detailLevel') return text.views[value as PreferenceValues['detailLevel']]
    if (field === 'reportStyle') return text.reportStyles[value as PreferenceValues['reportStyle']]
    if (field === 'logOrder') return labels.orders[value as keyof typeof labels.orders]
    return value || labels.unset
  }
  return (Object.keys(draft) as (keyof Draft)[])
    .filter((field) => loaded[field] !== draft[field])
    .map((field) => ({
      label: fields[field],
      loaded: display(field, loaded[field]),
      draft: display(field, draft[field]),
    }))
}

export function SettingsDialog({
  onClose,
  onSaved = onClose,
}: {
  onClose: () => void
  onSaved?: () => void
}) {
  const language = useLanguage()
  const text = useTexts()
  const labels = text.preferences
  const goalHint = useId()
  const logChoices = useId()
  const monthsHint = useId()
  const [original, setOriginal] = useState<Preferences | null>(null)
  const [draft, setDraft] = useState<Draft | null>(null)
  const [platform, setPlatform] = useState<string | null>(null)
  const [custom, setCustom] = useState(false)
  const [picked, setPicked] = useState<string | null>(null)
  const [applySavedAutostart, setApplySavedAutostart] = useState(false)
  const [operation, setOperation] = useState<'picker' | 'save' | 'reload' | null>(null)
  const [problem, setProblem] = useState<{ failure: unknown; conflict: boolean } | null>(null)
  const running = useRef(false)
  const opening = useRef<Promise<[Preferences, string]> | null>(null)
  const hoursField = useRef<HTMLInputElement>(null)
  const choosePath = useRef<HTMLButtonElement>(null)
  const chooseFolder = useRef<HTMLButtonElement>(null)
  const reloadButton = useRef<HTMLButtonElement>(null)

  function setLoaded(values: Preferences) {
    setOriginal(values)
    setDraft(draftFrom(values.values))
    setCustom(values.values.logFile !== null)
    setPicked(values.values.logFile)
    setApplySavedAutostart(false)
  }

  useEffect(() => {
    let closed = false
    opening.current ??= Promise.all([getPreferences(), getDesktopPlatform()])
    void opening.current.then(
      ([values, os]) => {
        if (closed) return
        setLoaded(values)
        setPlatform(os)
      },
      (failure) => {
        if (!closed) setProblem({ failure, conflict: false })
      },
    )
    return () => {
      closed = true
    }
  }, [])

  useLayoutEffect(() => {
    if (!original) return
    const target =
      original.documentError === null && original.documentErrorMessage === null
        ? hoursField.current
        : reloadButton.current
    target?.focus()
  }, [original])

  function update<K extends keyof Draft>(key: K, value: Draft[K]) {
    setDraft((current) => current && { ...current, [key]: value })
  }

  /** Another log file needs its own confirmation. */
  function updateLogFile(value: Draft['logFile']) {
    update('logFile', value)
    setProblem((current) =>
      current && unrelatedLogPath(current.failure) !== null ? null : current,
    )
  }

  function cancel() {
    if (!running.current) onClose()
  }

  async function run(next: NonNullable<typeof operation>, action: () => Promise<void>) {
    if (running.current) return
    running.current = true
    setOperation(next)
    if (next === 'save') setProblem(null)
    try {
      await action()
    } catch (failure) {
      const conflict =
        typeof failure === 'object' &&
        failure !== null &&
        'kind' in failure &&
        (failure.kind === 'conflict' ||
          (failure.kind === 'autostart' &&
            (failure as Extract<PreferenceError, { kind: 'autostart' }>).failure.reloadRequired))
      setProblem((previous) => ({ failure, conflict: conflict || previous?.conflict === true }))
    } finally {
      running.current = false
      setOperation(null)
    }
  }

  async function pick() {
    await run('picker', async () => {
      const path = await chooseLogFile(text)
      if (path === null) return
      setPicked(path)
      setCustom(true)
      updateLogFile(path)
    })
    requestAnimationFrame(() => choosePath.current?.focus())
  }

  async function pickArchiveFolder() {
    await run('picker', async () => {
      const path = await chooseArchiveFolder(text)
      if (path !== null) update('archiveFolder', path)
    })
    requestAnimationFrame(() => chooseFolder.current?.focus())
  }

  function reload() {
    return run('reload', async () => {
      setLoaded(await reloadPreferences())
      if (platform === null) setPlatform(await getDesktopPlatform())
      setProblem(null)
    })
  }

  const damaged = original && (original.documentErrorMessage || original.documentError !== null)
  const blocked =
    !original ||
    !draft ||
    damaged ||
    problem?.conflict ||
    (custom && !draft.logFile) ||
    (draft.archive && !validMonths(draft.archiveMonths))

  const failure = problem?.failure as PreferenceError | undefined
  const autostartFailure = failure?.kind === 'autostart' ? failure.failure : null
  const registration = autostartFailure?.status ?? original?.autostartStatus
  const savedAutostart = autostartFailure ? autostartFailure.saved : original?.values.autostart
  const mismatch =
    registration &&
    registration.kind !== 'unavailable' &&
    typeof savedAutostart === 'boolean' &&
    (registration.kind === 'enabled') !== savedAutostart
  const reconcile = mismatch && draft?.autostart === savedAutostart

  function submit(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    save(false)
  }

  function save(confirmUnrelated: boolean) {
    if (blocked || !original || !draft) return
    void run('save', async () => {
      const values = {
        ...draft,
        hours: Number(draft.hours),
        officeHours: Number(draft.officeHours),
        // Hidden while archiving is off: an invalid leftover keeps the saved value.
        archiveMonths: validMonths(draft.archiveMonths)
          ? Number(draft.archiveMonths)
          : original.values.archiveMonths,
      }
      const apply = reconcile && applySavedAutostart ? true : undefined
      if (confirmUnrelated) await savePreferences(original.revision, values, apply, true)
      else if (apply) await savePreferences(original.revision, values, true)
      else await savePreferences(original.revision, values)
      onSaved()
    })
  }

  return (
    <Modal className="settings-dialog" title={text.settings} onDismiss={cancel}>
      {!original && !problem && <p role="status">{labels.loading}</p>}
      {original && (
        <>
          <p>{labels.file(original.settingsPath)}</p>
          {damaged && (
            <div className="banner banner-warning" role="alert">
              <p>
                {original.documentErrorMessage
                  ? localizeMessage(original.documentErrorMessage, language)
                  : original.documentError}
              </p>
              <p>
                {original.status.addingDisabled
                  ? labels.missingLogPath
                  : text.logInUse(original.status.logPath)}
              </p>
            </div>
          )}
          {original.unsupportedLanguage !== null && (
            <p className="banner banner-warning" role="status">
              {labels.unsupportedLanguage(original.unsupportedLanguage)}
            </p>
          )}
          {original.unknownKeys.length > 0 && (
            <p>{labels.unknownKeys(original.unknownKeys.join(', '))}</p>
          )}
        </>
      )}
      {problem && (
        <div role="alert" className="banner banner-error">
          <p>{localizedError(problem.failure, language)}</p>
          {unrelatedLogPath(problem.failure) !== null && (
            <button type="button" disabled={operation !== null} onClick={() => save(true)}>
              {text.useAnyway}
            </button>
          )}
        </div>
      )}
      <form onSubmit={submit} aria-busy={operation !== null}>
        {original && draft && (
          <fieldset className="settings-fields" disabled={operation !== null || !!damaged}>
            <div className="settings-grid">
              <label>
                {labels.hours}
                <input
                  ref={hoursField}
                  type="number"
                  min="0"
                  max="24"
                  step="any"
                  required
                  value={draft.hours}
                  aria-describedby={goalHint}
                  onChange={(event) => update('hours', event.target.value)}
                />
              </label>
              <label>
                {labels.officeHours}
                <input
                  type="number"
                  min="0"
                  max="24"
                  step="any"
                  required
                  value={draft.officeHours}
                  aria-describedby={goalHint}
                  onChange={(event) => update('officeHours', event.target.value)}
                />
              </label>
              <p className="settings-hint" id={goalHint}>
                {labels.noGoal}
              </p>
              <label>
                {labels.virtualMidnight}
                <input
                  type="time"
                  required
                  value={draft.virtualMidnight}
                  onChange={(event) => update('virtualMidnight', event.target.value)}
                />
              </label>
              <label>
                {labels.detailLevel}
                <select
                  value={draft.detailLevel}
                  onChange={(event) =>
                    update('detailLevel', event.target.value as Draft['detailLevel'])
                  }
                >
                  {Object.entries(text.views).map(([key, label]) => (
                    <option key={key} value={key}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                {labels.logOrder}
                <select
                  value={draft.logOrder}
                  onChange={(event) => update('logOrder', event.target.value)}
                >
                  {Object.entries(labels.orders).map(([key, label]) => (
                    <option key={key} value={key}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                {labels.reportStyle}
                <select
                  value={draft.reportStyle}
                  onChange={(event) =>
                    update('reportStyle', event.target.value as Draft['reportStyle'])
                  }
                >
                  {Object.entries(text.reportStyles).map(([key, label]) => (
                    <option key={key} value={key}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                {labels.name}
                <input
                  type="text"
                  value={draft.name}
                  onChange={(event) => update('name', event.target.value)}
                />
              </label>
            </div>
            <label className="settings-choice">
              <input
                type="checkbox"
                checked={draft.completion}
                onChange={(event) => update('completion', event.target.checked)}
              />
              {labels.completion}
            </label>
            <fieldset className="settings-log">
              <legend>{text.logFile}</legend>
              <label className="settings-choice">
                <input
                  type="radio"
                  name={logChoices}
                  checked={!custom}
                  onChange={() => {
                    setCustom(false)
                    updateLogFile(null)
                  }}
                />
                {labels.defaultPath(original.defaultLogPath)}
              </label>
              <label className="settings-choice">
                <input
                  type="radio"
                  name={logChoices}
                  checked={custom}
                  onChange={() => {
                    setCustom(true)
                    updateLogFile(picked)
                  }}
                />
                {labels.customPath}
              </label>
              {custom && draft.logFile && <p className="settings-path">{draft.logFile}</p>}
              <button type="button" ref={choosePath} onClick={() => void pick()}>
                {labels.choosePath}
              </button>
            </fieldset>
            <label className="settings-choice">
              <input
                type="checkbox"
                checked={draft.archive}
                onChange={(event) => update('archive', event.target.checked)}
              />
              {labels.archive}
            </label>
            {draft.archive && (
              <div className="settings-archive">
                <label>
                  {labels.archiveMonths}
                  <input
                    type="number"
                    min="1"
                    max="99"
                    step="1"
                    required
                    value={draft.archiveMonths}
                    aria-describedby={monthsHint}
                    aria-invalid={!validMonths(draft.archiveMonths)}
                    onChange={(event) => update('archiveMonths', event.target.value)}
                  />
                </label>
                <p className="settings-hint" id={monthsHint}>
                  {labels.archiveMonthsHint}
                </p>
                <fieldset className="settings-log">
                  <legend>{labels.archiveFolder}</legend>
                  <p className="settings-path">
                    {draft.archiveFolder ??
                      labels.defaultArchiveFolder(original.defaultArchiveFolder)}
                  </p>
                  <button type="button" ref={chooseFolder} onClick={() => void pickArchiveFolder()}>
                    {labels.chooseArchiveFolder}
                  </button>
                  {draft.archiveFolder !== null && (
                    <button
                      type="button"
                      onClick={() => {
                        update('archiveFolder', null)
                        chooseFolder.current?.focus()
                      }}
                    >
                      {labels.useDefaultArchiveFolder}
                    </button>
                  )}
                </fieldset>
              </div>
            )}
            <label className="settings-language">
              {labels.language}
              <select
                value={
                  draft.language === null
                    ? 'system'
                    : draft.language === 'en' || draft.language === 'de'
                      ? draft.language
                      : 'unsupported'
                }
                onChange={(event) =>
                  update('language', event.target.value === 'system' ? null : event.target.value)
                }
              >
                {Object.entries(languageOptions(text)).map(([key, label]) => (
                  <option key={key} value={key}>
                    {label}
                  </option>
                ))}
                {original.unsupportedLanguage !== null && (
                  <option value="unsupported" disabled>
                    {original.unsupportedLanguage || labels.unset}
                  </option>
                )}
              </select>
            </label>
            {platform === 'macos' && <p>{labels.macClose}</p>}
            {(platform === 'windows' || platform === 'linux') && (
              <label className="settings-choice">
                <input
                  type="checkbox"
                  checked={draft.closeToTray}
                  onChange={(event) => update('closeToTray', event.target.checked)}
                />
                {labels.closeToTray}
              </label>
            )}
            <label className="settings-choice">
              <input
                type="checkbox"
                checked={draft.autostart}
                onChange={(event) => {
                  update('autostart', event.target.checked)
                  setApplySavedAutostart(false)
                }}
              />
              {labels.autostart}
            </label>
            {registration && (
              <div aria-live="polite">
                <p>
                  {registration.kind === 'unavailable'
                    ? localizeMessage(registration.message, language)
                    : (platform === 'windows'
                        ? labels.autostartStatusForWindowsUser
                        : labels.autostartStatus)(
                        registration.kind === 'enabled' ? labels.enabled : labels.disabled,
                      )}
                </p>
                {(mismatch || autostartFailure || registration.kind === 'unavailable') && (
                  <p>
                    {labels.autostartSaved(
                      savedAutostart === true
                        ? labels.enabled
                        : savedAutostart === false
                          ? labels.disabled
                          : labels.autostartUnknown,
                    )}
                  </p>
                )}
              </div>
            )}
            {reconcile && (
              <label className="settings-choice">
                <input
                  type="checkbox"
                  checked={applySavedAutostart}
                  onChange={(event) => setApplySavedAutostart(event.target.checked)}
                />
                {labels.autostartApplySaved}
              </label>
            )}
          </fieldset>
        )}
        {problem?.conflict && original && draft && (
          <div className="settings-conflict">
            <table>
              <thead>
                <tr>
                  <td />
                  <th scope="col">{labels.loadedValues}</th>
                  <th scope="col">{labels.draftValues}</th>
                </tr>
              </thead>
              <tbody>
                {changesBetween(original, draft, text).map((change) => (
                  <tr key={change.label}>
                    <th scope="row">{change.label}</th>
                    <td>{change.loaded}</td>
                    <td>{change.draft}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p>{labels.reloadDiscards}</p>
          </div>
        )}
        <div className="settings-actions">
          <button
            type="button"
            ref={reloadButton}
            onClick={() => void reload()}
            disabled={operation !== null || (!original && !problem)}
          >
            {labels.reload}
          </button>
          <button type="button" data-initial-focus onClick={cancel} disabled={operation !== null}>
            {labels.cancel}
          </button>
          <button
            type="submit"
            className="suggested-action"
            disabled={operation !== null || !!blocked}
          >
            {labels.save}
          </button>
        </div>
      </form>
    </Modal>
  )
}
