import type { DiagnosticKindView } from '../bindings/DiagnosticKindView'
import type { DiagnosticView } from '../bindings/DiagnosticView'

const DESCRIPTIONS: Record<DiagnosticKindView, string> = {
  invalidLine: 'not an entry',
  outOfOrder: 'older than a line above',
  invalidUtf8: 'not valid UTF-8',
  byteOrderMark: 'byte order mark',
}

/** Says which lines of the log file are suspicious, listed on demand. */
export function DiagnosticsBanner(props: { diagnostics: DiagnosticView[]; logPath: string }) {
  const { diagnostics, logPath } = props
  if (diagnostics.length === 0) return null
  // A line may have more than one finding.
  const lines = new Set(diagnostics.map((diagnostic) => diagnostic.line)).size

  return (
    <details className="banner banner-warning diagnostics">
      <summary>{lines === 1 ? '1 line needs attention' : `${lines} lines need attention`}</summary>
      <p>In {logPath}:</p>
      <ul>
        {diagnostics.map(({ line, kind, text }) => (
          <li key={`${line} ${kind}`}>
            Line {line} ({DESCRIPTIONS[kind]}): <code>{text}</code>
          </li>
        ))}
      </ul>
    </details>
  )
}
