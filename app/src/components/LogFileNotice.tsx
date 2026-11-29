import type { LogView } from '../bindings/LogView'

/** Says that the log file, or even its folder, is not there. */
export function LogFileNotice({
  view,
  addingDisabled,
}: {
  view: Pick<LogView, 'logFileStatus' | 'logPath'>
  addingDisabled: boolean
}) {
  const { logFileStatus, logPath } = view
  if (logFileStatus === 'exists') return null

  return (
    <p role="status" className="banner banner-warning">
      {logFileStatus === 'folderMissing'
        ? `The folder of the log file does not exist: ${logPath}. ` +
          'Adding entries will fail: rs-timelog does not create the folder.'
        : addingDisabled
          ? `The log file does not exist: ${logPath}.`
          : `The log file does not exist yet: ${logPath}. The first entry will create it.`}
    </p>
  )
}
