import clsx from 'clsx'
import { Plus } from 'lucide-react'
import type { Category, Transaction } from '../../types/graphql'
import { accountDisplayLabel } from '../../utils/accounts'
import { AMOUNT_SIGN_HINT } from '../../utils/amount'
import { categoryTint } from '../../utils/categoryTint'
import { formatSignedCurrency } from '../../utils/currency'
import { formatDatetimeAsLocalDate } from '../../utils/dates'
import { hasCategory, transactionMerchant } from '../../utils/splits'
import { tagTintClass } from '../../utils/tagTints'
import { Avatar } from '../common/Avatar'
import { Button } from '../common/Button'
import { FormError, FormWarning, TextField } from '../common/FormControls'
import { MobileFilterFooter } from '../common/MobileFilterFooter'
import { MobileSheet } from '../common/MobileFilterDropdown'
import { RemoveButton } from '../common/RemoveButton'
import { SheetHero } from '../common/SheetHero'
import { useSheetSections } from '../common/useSheetSections'
import { CategoryPickList } from './CategoryPickList'
import { RemainderTag } from './RemainderTag'
import { SheetCategoryTrigger } from './SheetCategoryTrigger'
import { SPLIT_EDITOR_SUBTITLE, type SplitLine, type SplitTransactionForm } from './useSplitTransactionForm'

function SplitLineBlock({ categories, expanded, form, line, number, onPick, onToggle }: {
  categories: Category[]
  expanded: boolean
  form: SplitTransactionForm
  line: SplitLine
  number: number
  onPick: (ids: string[]) => void
  onToggle: () => void
}) {
  const needsCategory = line.isRemainder && !hasCategory(line)
  const category = categories.find((item) => item.id === line.categoryId)
  return (
    <div className={clsx('border-t py-3', needsCategory ? ['-mx-2 rounded-md border px-2', tagTintClass.amber] : 'border-border')} data-remainder={line.isRemainder ? (needsCategory ? 'needs-category' : 'categorized') : undefined}>
      <div className="mb-2 flex items-center gap-2 text-xs text-text-muted">
        <span>Part {number}</span>
        {line.isRemainder ? <RemainderTag needsCategory={needsCategory} /> : null}
        {needsCategory ? <span className="text-[var(--tint-amber-text)]">Needs a category</span> : null}
        <RemoveButton className="ml-auto" disabled={!form.canRemove} label={`Remove part ${number}`} onClick={() => form.removeLine(line.key)} />
      </div>
      <div className="flex items-end gap-2">
        <SheetCategoryTrigger category={category} className="min-w-0 flex-1" expanded={expanded} label={`Category for part ${number}`} onToggle={onToggle} tone={needsCategory ? 'warning' : 'default'} />
        <TextField autoFocus={number === 1} className="w-[108px] shrink-0" controlClassName="text-right tabular-nums" hideLabel inputMode="decimal" label={`Amount for part ${number}`} onChange={(amount) => form.patchLine(line.key, { amount })} placeholder="0.00" step="0.01" type="number" value={line.amount} variant="sheet" />
      </div>
      {expanded ? <div className="pt-2"><CategoryPickList categories={categories} onChange={onPick} selectedId={line.categoryId} /></div> : null}
      <TextField className="mt-2" hideLabel label={`Note for part ${number}`} onChange={(notes) => form.patchLine(line.key, { notes })} placeholder="Note (optional)" value={line.notes} variant="sheet" />
    </div>
  )
}

export function SplitTransactionSheet({ categories, form, onCancel, original }: {
  categories: Category[]
  form: SplitTransactionForm
  onCancel: () => void
  original: Transaction
}) {
  const { open, pickOne, toggle } = useSheetSections<string>()
  const merchant = transactionMerchant(original)
  const footer = (
    <MobileFilterFooter
      note={form.issue}
      noteTone="warning"
      onPrimary={() => { void form.save() }}
      onSecondary={onCancel}
      primaryDisabled={form.saving || form.issue !== null}
      primaryLabel={form.saving ? 'Saving...' : 'Save split'}
      secondaryLabel="Cancel"
    />
  )

  return (
    <MobileSheet bodyClassName="pb-2" footer={footer} hideClose labelledBy="split-transaction-sheet-title" maxHeight="84%" onClose={onCancel} title={form.title}>
      <SheetHero
        avatar={<Avatar name={merchant} size={40} src={original.logoUrl} tint={categoryTint(original.category)} />}
        sub={`${formatDatetimeAsLocalDate(original.datetime)} · ${accountDisplayLabel(original.account)}`}
        title={merchant}
        value={formatSignedCurrency(original.amount)}
      />
      <p className="pb-3 text-xs text-text-muted">{SPLIT_EDITOR_SUBTITLE}</p>
      {form.bankChangeNote ? <FormWarning className="mb-3" variant="amber">{form.bankChangeNote}</FormWarning> : null}
      {form.error ? <FormError className="mb-3">{form.error}</FormError> : null}

      {form.lines.map((line, index) => (
        <SplitLineBlock
          categories={categories}
          expanded={open === line.key}
          form={form}
          key={line.key}
          line={line}
          number={index + 1}
          onPick={pickOne((categoryId) => form.patchLine(line.key, { categoryId }))}
          onToggle={toggle(line.key)}
        />
      ))}

      <div className="border-t border-border py-2">
        <Button className="touch-manipulation" onClick={form.addLine} ref={form.addPartRef} size="sm" variant="ghost-accent"><Plus aria-hidden className="h-3.5 w-3.5" />Add part</Button>
      </div>
      <div className="flex items-baseline justify-between gap-3 border-t border-border py-3">
        <span className="text-sm font-medium text-text-1">Remaining</span>
        <span className={clsx('text-base font-semibold tabular-nums', form.remaining === 0 ? 'text-text-1' : 'text-warning')}>{formatSignedCurrency(form.remaining)}</span>
      </div>
      <p className="pb-3 text-xs text-text-3">{AMOUNT_SIGN_HINT}</p>
    </MobileSheet>
  )
}
