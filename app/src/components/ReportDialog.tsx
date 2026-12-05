import { useEffect, useId, useMemo, useRef, useState } from 'react'
import { copyReport, getReport, saveReport } from '../api'
import type { PeriodView } from '../bindings/PeriodView'
import type { ReportRequest } from '../bindings/ReportRequest'
import type { ReportStyleView } from '../bindings/ReportStyleView'
import type { ReportView } from '../bindings/ReportView'
import { localizedError, useLanguage, useTexts } from '../i18n'
import type { LanguageView } from '../bindings/LanguageView'
import { Modal } from './Modal'

type PreviewRequest = { query: ReportRequest; language: LanguageView }
type Preview = { request: PreviewRequest } & ({ report: ReportView } | { error: string })
type ExportFeedback = { request: PreviewRequest; error?: string; status?: string }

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
  const text = useTexts()
  const language = useLanguage()
  const exportingNow = useRef(false)
  const [selectedPeriod, setPeriod] = useState<PeriodView | 'custom'>(period)
  const [style, setStyle] = useState(reportStyle)
  const [first, setFirst] = useState(anchorDate)
  const [last, setLast] = useState(anchorDate)
  const [preview, setPreview] = useState<Preview | null>(null)
  const [exporting, setExporting] = useState(false)
  const [feedback, setFeedback] = useState<ExportFeedback | null>(null)

  const request = useMemo<PreviewRequest | null>(() => {
    if (selectedPeriod === 'custom') {
      return first && last
        ? { query: { range: { kind: 'custom', first, last }, style }, language }
        : null
    }
    return {
      query: { range: { kind: 'period', period: selectedPeriod, date: anchorDate }, style },
      language,
    }
  }, [selectedPeriod, anchorDate, first, last, language, style])

  useEffect(() => {
    if (!request) return
    let superseded = false
    void getReport(request.query).then(
      (report) => {
        if (!superseded) setPreview({ request, report })
      },
      (failure) => {
        if (!superseded) setPreview({ request, error: localizedError(failure, request.language) })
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
  const status = request ? (current ? result?.status : text.reportLoading) : text.reportEnterDates

  async function exportReport(action: 'copy' | 'save') {
    if (!request || !report || exportingNow.current) return
    exportingNow.current = true
    setExporting(true)
    setFeedback(null)
    try {
      if (action === 'copy') {
        await copyReport(report.text)
        setFeedback({ request, status: text.reportCopied })
      } else if (await saveReport(report)) {
        setFeedback({ request, status: text.reportSaved })
      }
    } catch (failure) {
      setFeedback({ request, error: localizedError(failure, request.language) })
    } finally {
      exportingNow.current = false
      setExporting(false)
    }
  }

  return (
    <Modal className="report-dialog" labelledBy={heading} onDismiss={onClose}>
      <h2 id={heading}>{text.reports}</h2>
      <div className="report-controls">
        <label>
          {text.period}
          <select
            data-initial-focus
            value={selectedPeriod}
            onChange={(event) => setPeriod(event.target.value as PeriodView | 'custom')}
          >
            <option value="day">{text.periods.day}</option>
            <option value="week">{text.periods.week}</option>
            <option value="month">{text.periods.month}</option>
            <option value="custom">{text.reportCustom}</option>
          </select>
        </label>
        <label>
          {text.reportStyle}
          <select
            value={style}
            onChange={(event) => setStyle(event.target.value as ReportStyleView)}
          >
            <option value="plain">{text.reportStyles.plain}</option>
            <option value="categorized">{text.reportStyles.categorized}</option>
          </select>
        </label>
        {selectedPeriod === 'custom' && (
          <>
            <label>
              {text.reportFrom}
              <input
                type="date"
                value={first}
                onChange={(event) => setFirst(event.target.value)}
                required
              />
            </label>
            <label>
              {text.reportTo}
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
        aria-label={text.reportPreview}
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
          {text.copy}
        </button>
        <button
          type="button"
          disabled={!report || exporting}
          onClick={() => void exportReport('save')}
        >
          {text.saveAs}
        </button>
        <button type="button" onClick={onClose}>
          {text.close}
        </button>
      </div>
    </Modal>
  )
}
