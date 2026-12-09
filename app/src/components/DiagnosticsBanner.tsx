import type { DiagnosticView } from '../bindings/DiagnosticView'
import { useTexts } from '../i18n'

/** Says which lines of the log file are suspicious, listed on demand. */
export function DiagnosticsBanner(props: { diagnostics: DiagnosticView[]; logPath: string }) {
  const labels = useTexts()
  const { diagnostics, logPath } = props
  if (diagnostics.length === 0) return null
  // A line may have more than one finding.
  const lines = new Set(diagnostics.map((diagnostic) => diagnostic.line)).size
  // Entries are still added, in UTF-8: the user is to know before the file mixes encodings.
  const encoding = diagnostics.some(({ kind }) => kind === 'invalidUtf8' || kind === 'nulCharacter')

  return (
    <details className="banner banner-warning diagnostics">
      <summary>
        {labels.diagnosticCount(lines)}
        {encoding && ` · ${labels.diagnosticEncoding}`}
      </summary>
      {encoding && <p>{labels.diagnosticEncodingAdvice}</p>}
      <p>{labels.diagnosticFile(logPath)}</p>
      <ul>
        {diagnostics.map(({ line, kind, text }) => (
          <li key={`${line} ${kind}`}>
            {labels.diagnosticLine(line, labels.diagnostic[kind])} <code>{text}</code>
          </li>
        ))}
      </ul>
    </details>
  )
}
