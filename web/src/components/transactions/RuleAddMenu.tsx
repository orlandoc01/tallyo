import { Plus } from 'lucide-react'
import { useCallback, useRef, useState, type RefObject } from 'react'
import { useDismiss } from '../../hooks/useDismiss'
import { ActionMenuItem } from '../common/ActionMenuItem'
import { Button } from '../common/Button'
import { PickerShell } from '../common/PickerShell'
import type { RuleRowKey } from './useRuleFormFields'

export interface RuleRowOption {
  key: RuleRowKey
  label: string
  hint: string
}

export function RuleAddMenu({ buttonRef, label, onAdd, options, shownRows }: {
  buttonRef: RefObject<HTMLButtonElement | null>
  label: string
  onAdd: (key: RuleRowKey) => void
  options: readonly RuleRowOption[]
  shownRows: ReadonlySet<RuleRowKey>
}) {
  const [open, setOpen] = useState(false)
  const wrapperRef = useRef<HTMLDivElement>(null)
  const close = useCallback(() => {
    if (wrapperRef.current?.contains(document.activeElement)) buttonRef.current?.focus({ preventScroll: true })
    setOpen(false)
  }, [buttonRef])
  useDismiss(open, close, [wrapperRef])
  const hiddenOptions = options.filter((option) => !shownRows.has(option.key))
  if (hiddenOptions.length === 0) return null

  return (
    <div className="relative" ref={wrapperRef}>
      <Button aria-expanded={open} aria-haspopup="dialog" className="-ml-2.5" onClick={() => setOpen(!open)} ref={buttonRef} size="sm" variant="ghost-accent">
        <Plus aria-hidden className="h-3.5 w-3.5" />{label}
      </Button>
      {open ? (
        <div aria-label={label} className="absolute left-0 z-30 mt-1 w-[268px]" role="dialog">
          <PickerShell>
            {hiddenOptions.map((option) => (
              <ActionMenuItem hint={option.hint} key={option.key} onClick={() => { setOpen(false); onAdd(option.key) }}>{option.label}</ActionMenuItem>
            ))}
          </PickerShell>
        </div>
      ) : null}
    </div>
  )
}
