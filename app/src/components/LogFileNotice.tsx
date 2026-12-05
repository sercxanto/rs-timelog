import type { LogView } from '../bindings/LogView'
import { useTexts } from '../i18n'

/** Says that the log file, or even its folder, is not there. */
export function LogFileNotice({
  view,
  addingDisabled,
}: {
  view: Pick<LogView, 'logFileStatus' | 'logPath'>
  addingDisabled: boolean
}) {
  const text = useTexts()
  const { logFileStatus, logPath } = view
  if (logFileStatus === 'exists') return null

  return (
    <p role="status" className="banner banner-warning">
      {logFileStatus === 'folderMissing'
        ? text.folderMissing(logPath)
        : addingDisabled
          ? text.logMissing(logPath)
          : text.logWillBeCreated(logPath)}
    </p>
  )
}
