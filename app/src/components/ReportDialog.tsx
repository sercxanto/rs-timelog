import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { copyReport, getReport, saveReport } from '../api'
import type { PeriodView } from '../bindings/PeriodView'
import type { ReportRequest } from '../bindings/ReportRequest'
import type { ReportStyleView } from '../bindings/ReportStyleView'
import type { ReportView } from '../bindings/ReportView'
import { errorMessage } from '../format'

type Preview = { request: ReportRequest } & ({ report: ReportView } | { error: string })
type ExportFeedback = { request: ReportRequest; error?: string; status?: string }

/** Opens a report preview initially matching the view in the main window. */
export function ReportDialog({
  period,
  anchorDate,
  reportStyle,
  onClose,
}: {
  period: PeriodView
  anchorDate: string
  reportStyle: ReportStyleView
  onClose: () => void
}) {
  const heading = useId()
  const dialog = useRef<HTMLDialogElement>(null)
  const periodField = useRef<HTMLSelectElement>(null)
  const [selectedPeriod, setPeriod] = useState<PeriodView | 'custom'>(period)
  const [style, setStyle] = useState(reportStyle)
  const [first, setFirst] = useState(anchorDate)
  const [last, setLast] = useState(anchorDate)
  const [preview, setPreview] = useState<Preview | null>(null)
  const [exporting, setExporting] = useState(false)
  const [feedback, setFeedback] = useState<ExportFeedback | null>(null)

  useLayoutEffect(() => {
    const element = dialog.current
    if (!element) return
    const opener = document.activeElement
    if (!element.open) {
      if (typeof element.showModal === 'function') element.showModal()
      else element.open = true
    }
    periodField.current?.focus()
    return () => {
      if (element.open) {
        if (typeof element.close === 'function') element.close()
        else element.open = false
      }
      if (opener instanceof HTMLElement) opener.focus()
    }
  }, [])

  const request = useMemo<ReportRequest | null>(() => {
    if (selectedPeriod === 'custom') {
      return first && last ? { range: { kind: 'custom', first, last }, style } : null
    }
    return { range: { kind: 'period', period: selectedPeriod, date: anchorDate }, style }
  }, [selectedPeriod, anchorDate, first, last, style])

  useEffect(() => {
    if (!request) return
    let superseded = false
    void getReport(request).then(
      (report) => {
        if (!superseded) setPreview({ request, report })
      },
      (failure) => {
        if (!superseded) setPreview({ request, error: errorMessage(failure) })
      },
    )
    return () => {
      superseded = true
    }
  }, [request])

  const current = preview?.request === request ? preview : null
  const report = current && 'report' in current ? current.report : null
  const result = feedback?.request === request ? feedback : null
  const error = current && 'error' in current ? current.error : result?.error
  const status = request ? (current ? result?.status : 'Loading report…') : 'Enter both dates.'

  async function exportReport(action: 'copy' | 'save') {
    if (!request || !report || exporting) return
    setExporting(true)
    setFeedback(null)
    try {
      if (action === 'copy') {
        await copyReport(report.text)
        setFeedback({ request, status: 'Report copied.' })
      } else if (await saveReport(report)) {
        setFeedback({ request, status: 'Report saved.' })
      }
    } catch (failure) {
      setFeedback({ request, error: errorMessage(failure) })
    } finally {
      setExporting(false)
    }
  }

  return (
    <dialog
      className="report-dialog"
      ref={dialog}
      aria-labelledby={heading}
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}
    >
      <h2 id={heading}>Reports</h2>
      <div className="report-controls">
        <label>
          Period
          <select
            ref={periodField}
            value={selectedPeriod}
            onChange={(event) => setPeriod(event.target.value as PeriodView | 'custom')}
          >
            <option value="day">Day</option>
            <option value="week">Week</option>
            <option value="month">Month</option>
            <option value="custom">Custom range</option>
          </select>
        </label>
        <label>
          Style
          <select
            value={style}
            onChange={(event) => setStyle(event.target.value as ReportStyleView)}
          >
            <option value="plain">Plain</option>
            <option value="categorized">Categorized</option>
          </select>
        </label>
        {selectedPeriod === 'custom' && (
          <>
            <label>
              From
              <input
                type="date"
                value={first}
                onChange={(event) => setFirst(event.target.value)}
                required
              />
            </label>
            <label>
              To
              <input
                type="date"
                value={last}
                onChange={(event) => setLast(event.target.value)}
                required
              />
            </label>
          </>
        )}
      </div>
      <textarea
        className="report-preview"
        aria-label="Report preview"
        value={report?.text ?? ''}
        readOnly
      />
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      <div role="status">{status}</div>
      <div className="report-actions">
        <button
          type="button"
          disabled={!report || exporting}
          onClick={() => void exportReport('copy')}
        >
          Copy
        </button>
        <button
          type="button"
          disabled={!report || exporting}
          onClick={() => void exportReport('save')}
        >
          Save…
        </button>
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
    </dialog>
  )
}
