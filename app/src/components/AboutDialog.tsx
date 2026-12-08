import { type MouseEvent, useEffect, useId, useState } from 'react'
import { getAppVersion, openAboutLink } from '../api'
import type { AboutLinkView } from '../bindings/AboutLinkView'
import { localizedError, useLanguage, useTexts } from '../i18n'
import { Modal } from './Modal'

const PROJECT_URL = 'https://github.com/sercxanto/rs-timelog'
const GTIMELOG_URL = 'https://github.com/gtimelog/gtimelog'

/** Names the app, its version, where it comes from and its licence. */
export function AboutDialog({ onClose }: { onClose: () => void }) {
  const heading = useId()
  const text = useTexts()
  const language = useLanguage()
  const [version, setVersion] = useState<string | null>(null)
  const [failure, setFailure] = useState<string | null>(null)

  useEffect(() => {
    let current = true
    getAppVersion().then(
      (found) => {
        if (current) setVersion(found)
      },
      () => {},
    )
    return () => {
      current = false
    }
  }, [])

  // The system browser shows the page; the webview must not navigate away.
  function open(event: MouseEvent, link: AboutLinkView) {
    event.preventDefault()
    setFailure(null)
    openAboutLink(link).catch((error: unknown) => setFailure(localizedError(error, language)))
  }

  return (
    <Modal className="report-dialog" labelledBy={heading} onDismiss={onClose}>
      <h2 id={heading}>{text.about}</h2>
      {version && <p>{text.aboutVersion(version)}</p>}
      <p>{text.aboutText}</p>
      <p>
        {text.aboutInspired}{' '}
        <a href={GTIMELOG_URL} onClick={(event) => open(event, 'gtimelog')}>
          gtimelog
        </a>
      </p>
      <p>
        {text.aboutWebsite}:{' '}
        <a href={PROJECT_URL} onClick={(event) => open(event, 'project')}>
          {PROJECT_URL}
        </a>
      </p>
      <p>{text.aboutLicense}</p>
      {failure && (
        <p role="alert" className="banner banner-error">
          {failure}
        </p>
      )}
      <div className="report-actions">
        <button type="button" data-initial-focus onClick={onClose}>
          {text.close}
        </button>
      </div>
    </Modal>
  )
}
