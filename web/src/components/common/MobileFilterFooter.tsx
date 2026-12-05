import clsx from 'clsx'
import { Button, type ButtonVariant } from './Button'

interface MobileFilterFooterProps {
  note?: string | null
  noteTone?: 'muted' | 'warning'
  primaryDisabled?: boolean
  primaryLabel?: string
  primaryVariant?: ButtonVariant
  secondaryAutoFocus?: boolean
  secondaryDisabled?: boolean
  secondaryLabel?: string
  secondaryVariant?: ButtonVariant
  onPrimary: () => void
  onSecondary?: () => void
}

export function MobileFilterFooter({ note, noteTone = 'muted', primaryDisabled = false, secondaryAutoFocus = false, secondaryDisabled = false, primaryLabel = 'Apply', primaryVariant = 'primary', secondaryLabel = 'Clear all', secondaryVariant = 'secondary', onPrimary, onSecondary }: MobileFilterFooterProps) {
  return (
    <div className="shrink-0 border-t border-border px-4 pb-7 pt-3">
      <p className={note ? clsx('mb-2 text-xs', noteTone === 'warning' ? 'text-warning' : 'text-text-muted') : 'sr-only'} role="status">{note}</p>
      <div className="flex gap-3">
        {onSecondary ? <Button autoFocus={secondaryAutoFocus} className="flex-1 touch-manipulation" disabled={secondaryDisabled} onClick={onSecondary} size="lg" variant={secondaryVariant}>{secondaryLabel}</Button> : null}
        <Button className="flex-1 touch-manipulation" disabled={primaryDisabled} onClick={onPrimary} size="lg" variant={primaryVariant}>{primaryLabel}</Button>
      </div>
    </div>
  )
}
