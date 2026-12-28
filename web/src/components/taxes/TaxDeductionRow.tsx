import clsx from 'clsx'
import { useState } from 'react'
import type { DeductionMethod } from '../../types/graphql'
import { Caret } from '../common/Caret'
import { SegmentedControl } from '../common/SegmentedControl'
import { maskMoneyText } from './taxFormat'
import type { LedgerDeductionRow, MutationPromise } from './taxLedgerRows'

const METHOD_OPTIONS = [{ label: 'Standard', value: 'STANDARD' }, { label: 'Itemized', value: 'ITEMIZED' }] as const satisfies ReadonlyArray<{ label: string; value: DeductionMethod }>

const HINT_TONE_CLASS: Record<NonNullable<LedgerDeductionRow['hint']>['tone'], string> = { neutral: 'text-text-2', muted: 'text-text-muted', warning: 'text-warning' }

export function TaxDeductionRow({ gridTemplate, masked, open, row, saving, onSave, onToggle }: {
  gridTemplate: string
  masked: boolean
  open: boolean
  row: LedgerDeductionRow
  /** The last change is still being saved or refetched. */
  saving: boolean
  onSave: (mutation: MutationPromise, method: DeductionMethod) => void
  onToggle: () => void
}) {
  const [pending, setPending] = useState<DeductionMethod | null>(null)
  const { onMethodChange } = row

  function change(method: DeductionMethod) {
    if (saving || method === row.method || !onMethodChange) return
    setPending(method)
    onSave(onMethodChange(method), method)
  }

  return (
    <div aria-busy={saving || undefined} className="grid min-h-10 items-center gap-3 border-t border-border px-4 text-[13px]" style={{ gridTemplateColumns: gridTemplate }}>
      <div className="flex min-w-0 items-center gap-2">
        {row.method === 'ITEMIZED' ? (
          <button aria-expanded={open} aria-label="Itemized line items" className="-mx-1.5 inline-flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded hover:bg-raised" onClick={onToggle} type="button">
            <Caret open={open} />
          </button>
        ) : null}
        <span className="shrink-0 text-text-1">{row.label}</span>
        {onMethodChange ? <SegmentedControl ariaLabel="Deduction method" busy={saving} onChange={change} options={METHOD_OPTIONS} size="sm" value={saving && pending ? pending : row.method} /> : null}
        {row.hint ? <span className={clsx('truncate text-xs', HINT_TONE_CLASS[row.hint.tone])}>{maskMoneyText(row.hint.text, masked)}</span> : null}
      </div>
      <span className="text-right tabular-nums">{maskMoneyText(row.value, masked)}</span>
      <span />
    </div>
  )
}
