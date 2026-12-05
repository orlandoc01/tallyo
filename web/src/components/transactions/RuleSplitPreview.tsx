import clsx from 'clsx'
import type { Category } from '../../types/graphql'
import { formatSignedCurrency } from '../../utils/currency'
import { percentLabel, ruleSplitPreview, sampleAmountCents } from '../../utils/ruleSplit'
import { fromCents } from '../../utils/splits'
import type { FieldVariant } from '../common/FormControls'
import { TextField } from '../common/FormControls'
import type { RuleFormFieldsState } from './useRuleFormFields'

const UNSPLIT_NOTE = 'With this amount fewer than two parts are above zero, so the rule would leave the transaction unsplit and send it to Review.'

export function RuleSplitPreview({ categories, fields, variant = 'default' }: {
  categories: Category[]
  fields: Pick<RuleFormFieldsState, 'splitLines' | 'restLine' | 'sampleAmount' | 'setSampleAmount'>
  variant?: Extract<FieldVariant, 'default' | 'sheet'>
}) {
  const sampleCents = sampleAmountCents(fields.sampleAmount)
  const preview = sampleCents === null ? null : ruleSplitPreview(fields, sampleCents)
  const note = preview && !preview.wouldSplit ? UNSPLIT_NOTE : null
  const rows = [
    ...fields.splitLines.map((line) => ({ key: line.key, categoryId: line.categoryId, how: line.allocation === 'PERCENT' ? percentLabel(line.value) : 'fixed' })),
    { key: 'rest', categoryId: fields.restLine.categoryId, how: 'rest' },
  ]

  return (
    <div className="rounded-md border border-border bg-raised p-3">
      <div className="flex items-center justify-between gap-3">
        <span className="text-[13px] font-semibold text-text-1">Preview</span>
        <span className="flex items-center gap-2">
          <span aria-hidden className="text-xs text-text-muted">Sample amount</span>
          <TextField className="w-[104px]" controlClassName="text-right tabular-nums" hideLabel inputMode="decimal" label="Sample amount" onChange={fields.setSampleAmount} placeholder="0.00" value={fields.sampleAmount} variant={variant} />
        </span>
      </div>
      <ul className="mt-2 space-y-1.5">
        {rows.map((row, index) => {
          const category = categories.find((item) => item.id === row.categoryId)
          const cents = preview?.partCents[index]
          return (
            <li className="flex items-baseline gap-2 text-[13px]" key={row.key}>
              <span className={clsx('min-w-0 truncate', category ? 'text-text-1' : 'text-text-faint')}>{category ? `${category.emoji} ${category.name}` : 'No category yet'}</span>
              <span className="shrink-0 text-xs text-text-muted">{row.how}</span>
              <span className={clsx('ml-auto shrink-0 tabular-nums', cents === 0 ? 'text-warning' : 'text-text-1')}>{cents === undefined ? null : formatSignedCurrency(fromCents(cents))}</span>
            </li>
          )
        })}
      </ul>
      <div className="mt-2 flex items-baseline justify-between gap-3 border-t border-border pt-2 text-xs text-text-muted">
        <span>Parts sum</span>
        <span className="tabular-nums">{sampleCents === null ? null : formatSignedCurrency(fromCents(sampleCents))}</span>
      </div>
      <p className={note ? 'mt-2 text-xs text-warning' : 'sr-only'} role="status">{note}</p>
    </div>
  )
}
