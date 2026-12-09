import { useId } from 'react'
import { useTexts } from '../i18n'
import { type ShortcutAction, shortcutLabel } from '../shortcuts'
import { Modal } from './Modal'

type Row = { label: string; keys: string | null }

/** Lists the keyboard shortcuts of the main window, as gtimelog does. */
export function ShortcutsDialog({ mac, onClose }: { mac: boolean; onClose: () => void }) {
  const heading = useId()
  const text = useTexts()
  const keys = (action: ShortcutAction) => shortcutLabel(action, mac, text.ctrlKey)
  const general = text.shortcutActions
  // Option is Alt on a Mac, and the native menu bar quits with Cmd+Q.
  const alt = mac ? '⌥' : 'Alt+'
  const groups: { title: string; rows: Row[]; note?: string }[] = [
    {
      title: text.view,
      rows: (['chronological', 'grouped', 'summary'] as const).map((detail) => ({
        label: text.views[detail],
        keys: keys(detail),
      })),
    },
    {
      title: text.period,
      rows: (['day', 'week', 'month'] as const).map((period) => ({
        label: text.periods[period],
        keys: keys(period),
      })),
    },
    {
      title: text.shortcutGroups.navigation,
      rows: [
        { label: general.previous, keys: `${alt}←` },
        { label: general.next, keys: `${alt}→` },
        { label: general.today, keys: `${alt}${text.homeKey}` },
      ],
      note: text.shortcutNavigationNote,
    },
    {
      title: text.shortcutGroups.general,
      rows: [
        ...(['search', 'entry', 'editor', 'reports', 'settings', 'menu', 'shortcuts'] as const).map(
          (action) => ({ label: general[action], keys: keys(action) }),
        ),
        { label: general.quit, keys: mac ? '⌘Q' : text.quitShortcut },
      ],
    },
  ]

  return (
    <Modal className="report-dialog shortcuts-dialog" labelledBy={heading} onDismiss={onClose}>
      <h2 id={heading}>{text.keyboardShortcuts}</h2>
      <div className="shortcuts-groups">
        {/* The general shortcuts take a column of their own. */}
        {[groups.slice(0, -1), groups.slice(-1)].map((column) => (
          <div key={column[0].title}>
            {column.map(({ title, rows, note }) => (
              <section key={title}>
                <h3>{title}</h3>
                <table>
                  <tbody>
                    {rows
                      .filter((row) => row.keys !== null)
                      .map((row) => (
                        <tr key={row.label}>
                          <th scope="row">{row.label}</th>
                          <td>
                            <kbd>{row.keys}</kbd>
                          </td>
                        </tr>
                      ))}
                  </tbody>
                </table>
                {note && <p className="shortcuts-note">{note}</p>}
              </section>
            ))}
          </div>
        ))}
      </div>
      <div className="report-actions">
        <button type="button" data-initial-focus onClick={onClose}>
          {text.close}
        </button>
      </div>
    </Modal>
  )
}
