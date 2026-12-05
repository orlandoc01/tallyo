import clsx from 'clsx'
import type { ReactNode } from 'react'
import type { Transaction } from '../../types/graphql'
import { formatCurrency } from '../../utils/currency'
import { pluralize } from '../../utils/pluralize'
import { amountBeforeChange, isRemainderLine, remainderNeedsCategory } from '../../utils/splits'
import { FormError, FormWarning } from '../common/FormControls'
import { CategoryTag } from '../common/Tag'
import { TransactionAmount } from '../common/TransactionAmount'
import { RemainderTag } from './RemainderTag'
import type { SplitDetails } from './useSplitDetails'

const variantClass = {
  pane: { heading: 'min-h-7 text-[11px] uppercase tracking-[0.6px] text-text-muted', row: 'min-h-10' },
  sheet: { heading: 'text-xs text-text-muted', row: 'min-h-11' },
} as const

function sheetPartLabel(part: Transaction, current: boolean) {
  if (!current) return part.notes
  return part.notes ? `This part · ${part.notes}` : 'This part'
}

export function TransactionSplitBlock({ actions, className, footnote, onOpenTransaction, split, transaction, variant }: {
  actions?: ReactNode
  className?: string
  footnote?: ReactNode
  onOpenTransaction?: (transaction: Transaction) => void
  split: SplitDetails
  transaction: Transaction
  variant: keyof typeof variantClass
}) {
  const classes = variantClass[variant]
  const { original, parts } = split
  const before = original && parts ? amountBeforeChange(original, parts) : null

  return (
    <section aria-label="Split" className={className}>
      <div className={clsx('flex flex-wrap items-center justify-between gap-2', classes.heading)}>
        <span>Split of {split.originalAmount}</span>
        {variant === 'sheet' && parts ? <span>{pluralize(parts.length, 'part')}</span> : null}
        {actions ? <span className="flex items-center gap-2 normal-case tracking-normal">{actions}</span> : null}
      </div>
      {split.loadError ? <FormError className="mt-2">{split.loadError}</FormError> : null}
      {parts ? (
        <div className="mt-2 divide-y divide-border overflow-hidden rounded-md border border-border">
          {parts.map((part) => {
            const current = part.id === transaction.id
            return (
              <button
                aria-current={current ? 'true' : undefined}
                className={clsx('flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-raised', classes.row, current && 'bg-raised')}
                key={part.id}
                onClick={() => { if (!current) onOpenTransaction?.(part) }}
                type="button"
              >
                <CategoryTag category={part.category} />
                {isRemainderLine(part) ? <RemainderTag needsCategory={remainderNeedsCategory(part)} /> : null}
                <span className="min-w-0 flex-1 truncate text-xs text-text-3">{variant === 'sheet' ? sheetPartLabel(part, current) : part.notes}</span>
                {variant === 'pane' && current ? <span className="shrink-0 text-xs text-text-3">This part</span> : null}
                <span className="min-w-[84px] shrink-0 text-right"><TransactionAmount amount={part.amount} italic /></span>
              </button>
            )
          })}
        </div>
      ) : null}
      {footnote}
      {before !== null && original ? (
        <FormWarning className="mt-2" variant="amber">
          The bank changed this charge from {formatCurrency(before)} to {formatCurrency(original.amount)} after it was split. The difference is in the remainder part.
        </FormWarning>
      ) : null}
    </section>
  )
}
