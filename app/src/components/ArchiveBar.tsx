import type { ArchiveDueView } from '../bindings/ArchiveDueView'
import { useTexts } from '../i18n'

/** Says that complete months can be archived, and offers to do it or to wait. */
export function ArchiveBar({
  due,
  onArchive,
  onLater,
}: {
  due: ArchiveDueView
  onArchive: () => void
  onLater: () => void
}) {
  const { archiveDialog: text } = useTexts()
  return (
    <div role="status" className="banner banner-warning archive-bar">
      <span>{text.due(due.first, due.last, due.entries)}</span>
      <span className="archive-bar-actions">
        <button type="button" onClick={onArchive}>
          {text.archive}
        </button>
        <button type="button" onClick={onLater}>
          {text.later}
        </button>
      </span>
    </div>
  )
}
