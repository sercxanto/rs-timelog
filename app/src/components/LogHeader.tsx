import type { ComponentProps, MouseEvent, ReactElement } from 'react'
import type { PeriodView } from '../bindings/PeriodView'
import type { Navigation } from '../shortcuts'
import { useTexts } from '../i18n'
import { AppMenu } from './AppMenu'
import { Icon } from './icons'

type LogHeaderProps = {
  period: PeriodView
  heading: string | undefined
  canPrevious: boolean
  canNext: boolean
  navigate: (target: Navigation) => void
  menu: ComponentProps<typeof AppMenu>
}

/**
 * Keeps a click on a button from moving the focus away from the entry field.
 * The buttons can still be reached by the keyboard.
 */
function keepFocus(event: MouseEvent) {
  event.preventDefault()
}

export function LogHeader({
  period,
  heading,
  canPrevious,
  canNext,
  navigate,
  menu,
}: LogHeaderProps): ReactElement {
  const text = useTexts()
  return (
    <header className="log-navigation">
      <div className="nav-group">
        <button
          type="button"
          className="icon-button"
          onMouseDown={keepFocus}
          aria-label={text.previous(period)}
          title={text.previous(period)}
          aria-keyshortcuts="Alt+ArrowLeft"
          disabled={!canPrevious}
          onClick={() => navigate('previous')}
        >
          <Icon name="previous" />
        </button>
        <button
          type="button"
          className="icon-button"
          onMouseDown={keepFocus}
          aria-label={text.today}
          title={text.today}
          aria-keyshortcuts="Alt+Home"
          onClick={() => navigate('today')}
        >
          <Icon name="today" />
        </button>
        <button
          type="button"
          className="icon-button"
          onMouseDown={keepFocus}
          aria-label={text.next(period)}
          title={text.next(period)}
          aria-keyshortcuts="Alt+ArrowRight"
          disabled={!canNext}
          onClick={() => navigate('next')}
        >
          <Icon name="next" />
        </button>
      </div>
      <h1>{heading}</h1>
      <AppMenu {...menu} />
    </header>
  )
}
