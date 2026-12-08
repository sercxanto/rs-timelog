import { useEffect, useId, useRef, useState } from 'react'
import { archiveOldEntries, getArchivePreview } from '../api'
import type { ArchivePreviewView } from '../bindings/ArchivePreviewView'
import type { ArchiveResultView } from '../bindings/ArchiveResultView'
import { localizedError, useLanguage, useTexts } from '../i18n'
import { Modal } from './Modal'

/**
 * Asks before old entries leave the log file: which months, how many entries,
 * where they go. Nothing moves until the user chooses to archive.
 */
export function ArchiveDialog({
  onClose,
  onArchived,
  onFailed,
}: {
  onClose: () => void
  /** Called with what moved; the caller closes the dialog and reads the log again. */
  onArchived: (result: ArchiveResultView) => void
  /** Called when archiving failed, which may have changed the log file nevertheless. */
  onFailed: () => void
}) {
  const language = useLanguage()
  const { archiveDialog: text } = useTexts()
  const heading = useId()
  const [preview, setPreview] = useState<ArchivePreviewView | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const [running, setRunning] = useState(false)
  const busy = useRef(false)

  useEffect(() => {
    let closed = false
    getArchivePreview().then(
      (found) => {
        if (!closed) setPreview(found)
      },
      (failure: unknown) => {
        if (!closed) setProblem(localizedError(failure, language))
      },
    )
    return () => {
      closed = true
    }
  }, [language])

  function cancel() {
    if (!busy.current) onClose()
  }

  async function archive() {
    if (busy.current) return
    busy.current = true
    setRunning(true)
    setProblem(null)
    try {
      const result = await archiveOldEntries()
      onArchived(result)
    } catch (failure) {
      setProblem(localizedError(failure, language))
      onFailed()
    } finally {
      busy.current = false
      setRunning(false)
    }
  }

  return (
    <Modal className="archive-dialog" labelledBy={heading} onDismiss={cancel}>
      <h2 id={heading}>{text.title}</h2>
      {!preview && !problem && <p role="status">{text.loading}</p>}
      {problem && (
        <p role="alert" className="banner banner-error">
          {problem}
        </p>
      )}
      {preview?.kind === 'due' && (
        <>
          <p>{text.willMove(preview.due.first, preview.due.last, preview.due.entries)}</p>
          <p>{text.folder(preview.folder)}</p>
          <p>{text.closeElsewhere}</p>
          <p>{text.backupStays}</p>
        </>
      )}
      {preview?.kind === 'nothingDue' && (
        <>
          <p>{text.nothingDue(preview.oldestKept)}</p>
          <p>{text.folder(preview.folder)}</p>
        </>
      )}
      <div className="archive-actions" aria-busy={running}>
        <button type="button" data-initial-focus disabled={running} onClick={cancel}>
          {text.cancel}
        </button>
        <button
          type="button"
          disabled={running || preview?.kind !== 'due'}
          onClick={() => void archive()}
        >
          {text.run}
        </button>
      </div>
    </Modal>
  )
}
