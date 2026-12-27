import { type SubmitEvent, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import { getDesktopPlatform, getPreferences, reloadPreferences, savePreferences } from '../api'
import { AutostartControl } from './AutostartControl'
import type { Preferences } from '../bindings/Preferences'
import type { PreferenceValues } from '../bindings/PreferenceValues'
import { type Catalog, localizedError, useLanguage, useTexts } from '../i18n'
import { chooseArchiveFolder, chooseLogFile, unrelatedLogPath } from '../logFileDialog'
import { useDialogAction } from '../useDialogAction'
import { Modal } from './Modal'

type Draft = Omit<PreferenceValues, 'hours' | 'officeHours' | 'archiveMonths' | 'logFile'> & {
  logFile: { custom: boolean; picked: string | null }
  hours: string
  officeHours: string
  archiveMonths: string
}

function draftFrom(values: PreferenceValues): Draft {
  return {
    ...values,
    logFile: { custom: values.logFile !== null, picked: values.logFile },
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

export function SettingsDialog({
  onClose,
  onApplied,
  onUnavailable,
}: {
  onClose: () => void
  onApplied: (preferences: Preferences, source: 'save' | 'reload') => void
  onUnavailable: () => void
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
  const { busy, isRunning, run } = useDialogAction()
  const [problem, setProblem] = useState<{ failure: unknown; conflict: boolean } | null>(null)
  const opening = useRef(false)
  const form = useRef<HTMLFormElement>(null)
  const hoursField = useRef<HTMLInputElement>(null)
  const choosePath = useRef<HTMLButtonElement>(null)
  const chooseFolder = useRef<HTMLButtonElement>(null)

  function setLoaded(values: Preferences) {
    setOriginal(values)
    setDraft(draftFrom(values.values))
  }

  useEffect(() => {
    if (opening.current) return
    opening.current = true
    // A valid result belongs only to this form. Recovery must also reach the
    // app when the user has already dismissed it.
    void getPreferences().then(
      (values) => {
        if (values === null) onUnavailable()
        else setLoaded(values)
      },
      (failure) => setProblem({ failure, conflict: false }),
    )
    void getDesktopPlatform().then(setPlatform, () => setPlatform(null))
  }, [onUnavailable])

  useLayoutEffect(() => {
    if (original) hoursField.current?.focus()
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
    if (!isRunning()) onClose()
  }

  function attempt(action: () => Promise<void>) {
    return run(async () => {
      try {
        await action()
      } catch (failure) {
        const conflict =
          typeof failure === 'object' &&
          failure !== null &&
          'kind' in failure &&
          failure.kind === 'conflict'
        setProblem((previous) => ({ failure, conflict: conflict || previous?.conflict === true }))
      }
    })
  }

  async function pick() {
    await attempt(async () => {
      const path = await chooseLogFile(text)
      if (path === null) return
      updateLogFile({ custom: true, picked: path })
    })
    requestAnimationFrame(() => choosePath.current?.focus())
  }

  async function pickArchiveFolder() {
    await attempt(async () => {
      const path = await chooseArchiveFolder(text)
      if (path !== null) update('archiveFolder', path)
    })
    requestAnimationFrame(() => chooseFolder.current?.focus())
  }

  function reload() {
    return attempt(async () => {
      const values = await reloadPreferences()
      if (values === null) {
        onUnavailable()
        return
      }
      setLoaded(values)
      onApplied(values, 'reload')
      setProblem(null)
    })
  }

  const blocked =
    !original ||
    !draft ||
    problem?.conflict ||
    (draft.logFile.custom && !draft.logFile.picked) ||
    (draft.archive && !validMonths(draft.archiveMonths))

  function submit(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    save(false)
  }

  function save(confirmUnrelated: boolean) {
    if (blocked || !original || !draft) return
    if (confirmUnrelated && !form.current?.reportValidity()) return
    void attempt(async () => {
      setProblem(null)
      const values = {
        ...draft,
        logFile: draft.logFile.custom ? draft.logFile.picked : null,
        hours: Number(draft.hours),
        officeHours: Number(draft.officeHours),
        // Hidden while archiving is off: an invalid leftover keeps the saved value.
        archiveMonths: validMonths(draft.archiveMonths)
          ? Number(draft.archiveMonths)
          : original.values.archiveMonths,
      }
      const applied = confirmUnrelated
        ? await savePreferences(original.revision, values, true)
        : await savePreferences(original.revision, values)
      onApplied(applied, 'save')
    })
  }

  return (
    <Modal className="settings-dialog" title={text.settings} onDismiss={cancel}>
      {!original && !problem && <p role="status">{labels.loading}</p>}
      {original && (
        <>
          <p>{labels.file(original.settingsPath)}</p>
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
            <button type="button" disabled={busy} onClick={() => save(true)}>
              {text.useAnyway}
            </button>
          )}
        </div>
      )}
      <form ref={form} onSubmit={submit} aria-busy={busy}>
        {original && draft && (
          <fieldset className="settings-fields" disabled={busy}>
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
                  checked={!draft.logFile.custom}
                  onChange={() => updateLogFile({ ...draft.logFile, custom: false })}
                />
                {labels.defaultPath(original.defaultLogPath)}
              </label>
              <label className="settings-choice">
                <input
                  type="radio"
                  name={logChoices}
                  checked={draft.logFile.custom}
                  onChange={() => updateLogFile({ ...draft.logFile, custom: true })}
                />
                {labels.customPath}
              </label>
              {draft.logFile.custom && draft.logFile.picked && (
                <p className="settings-path">{draft.logFile.picked}</p>
              )}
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
            <AutostartControl />
          </fieldset>
        )}
        {problem?.conflict && <p>{labels.reloadDiscards}</p>}
        <div className="settings-actions">
          <button
            type="button"
            onClick={() => void reload()}
            disabled={busy || (!original && !problem)}
          >
            {labels.reload}
          </button>
          <button type="button" data-initial-focus onClick={cancel} disabled={busy}>
            {labels.cancel}
          </button>
          <button type="submit" className="suggested-action" disabled={busy || !!blocked}>
            {labels.save}
          </button>
        </div>
      </form>
    </Modal>
  )
}
