import clsx from 'clsx'
import { Plus } from 'lucide-react'
import type { FormEvent } from 'react'
import { useIsMobile } from '../../hooks/useIsMobile'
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
import { Modal, ModalActions, ModalFooter } from '../common/Modal'
import { ModalHeader } from '../common/ModalHeader'
import { RemoveButton } from '../common/RemoveButton'
import { CategorySelect } from './CategorySelect'
import { RemainderTag } from './RemainderTag'
import { SplitTransactionSheet } from './SplitTransactionSheet'
import { SPLIT_EDITOR_SUBTITLE, useSplitTransactionForm, type SplitLine, type SplitTransactionForm } from './useSplitTransactionForm'

const LINE_GRID = 'grid items-end gap-2 [grid-template-columns:minmax(0,1.2fr)_minmax(0,1fr)_112px_28px]'

function SplitLineRow({ categories, form, line, number }: { categories: Category[]; form: SplitTransactionForm; line: SplitLine; number: number }) {
  const needsCategory = line.isRemainder && !hasCategory(line)
  const controls = (
    <div className={LINE_GRID}>
      <CategorySelect categories={categories} hideLabel label={`Category for part ${number}`} onChange={(categoryId) => form.patchLine(line.key, { categoryId })} placeholder="Choose category" tone={needsCategory ? 'warning' : 'default'} value={line.categoryId} />
      <TextField hideLabel label={`Note for part ${number}`} onChange={(notes) => form.patchLine(line.key, { notes })} placeholder="Optional" value={line.notes} />
      <TextField autoFocus={number === 1} controlClassName="text-right tabular-nums" hideLabel inputMode="decimal" label={`Amount for part ${number}`} onChange={(amount) => form.patchLine(line.key, { amount })} placeholder="0.00" step="0.01" type="number" value={line.amount} />
      <RemoveButton className="mb-[5px] justify-self-center" disabled={!form.canRemove} label={`Remove part ${number}`} onClick={() => form.removeLine(line.key)} />
    </div>
  )
  if (!line.isRemainder) return controls
  return (
    <div className={clsx('-mx-2 rounded-md border p-2', needsCategory ? tagTintClass.amber : 'border-border')} data-remainder={needsCategory ? 'needs-category' : 'categorized'}>
      <div className="mb-2 flex items-center gap-2 text-xs">
        <RemainderTag needsCategory={needsCategory} />
        {needsCategory ? <span>Needs a category</span> : null}
      </div>
      {controls}
    </div>
  )
}

function SplitSummaryCard({ original }: { original: Transaction }) {
  const merchant = transactionMerchant(original)
  return (
    <div className="flex items-center gap-3 rounded-md bg-raised px-3 py-2.5">
      <Avatar name={merchant} size={40} src={original.logoUrl} tint={categoryTint(original.category)} />
      <div className="min-w-0 flex-1">
        <div className="truncate text-sm font-semibold text-text-1">{merchant}</div>
        <div className="truncate text-xs text-text-3">{formatDatetimeAsLocalDate(original.datetime)} · {accountDisplayLabel(original.account)}</div>
      </div>
      <span className="shrink-0 text-base font-semibold tabular-nums text-text-1">{formatSignedCurrency(original.amount)}</span>
    </div>
  )
}

export function SplitTransactionModal({ categories, onCancel, onSaved, original, parts }: {
  categories: Category[]
  onCancel: () => void
  onSaved: () => void
  original: Transaction
  parts: Transaction[]
}) {
  const isMobile = useIsMobile()
  const form = useSplitTransactionForm({ original, parts, onSaved })

  if (isMobile) return <SplitTransactionSheet categories={categories} form={form} onCancel={onCancel} original={original} />

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    void form.save()
  }

  const { title } = form
  return (
    <Modal label={title} onClose={onCancel} scrollable size="xl">
      <form className="space-y-4" noValidate onSubmit={handleSubmit}>
        <ModalHeader closeLabel={`Close ${title.toLowerCase()}`} onClose={onCancel} subtitle={SPLIT_EDITOR_SUBTITLE} title={title} />
        <SplitSummaryCard original={original} />
        {form.bankChangeNote ? <FormWarning variant="amber">{form.bankChangeNote}</FormWarning> : null}

        <div className="space-y-2">
          <div aria-hidden className={clsx(LINE_GRID, 'text-xs text-text-muted')}>
            <span>Category</span>
            <span>Note</span>
            <span className="text-right">Amount</span>
            <span />
          </div>
          {form.lines.map((line, index) => <SplitLineRow categories={categories} form={form} key={line.key} line={line} number={index + 1} />)}
          <Button onClick={form.addLine} ref={form.addPartRef} size="sm" variant="ghost-accent"><Plus aria-hidden className="h-3.5 w-3.5" />Add part</Button>
        </div>

        <div className="border-t border-border pt-3">
          <div className="flex items-baseline justify-between gap-3">
            <span className="text-[13px] text-text-2">Remaining</span>
            <span className={clsx('text-base font-semibold tabular-nums', form.remaining === 0 ? 'text-text-1' : 'text-warning')}>{formatSignedCurrency(form.remaining)}</span>
          </div>
          <p className="mt-1 min-h-4 text-right text-xs text-text-3" role="status">{form.issue}</p>
        </div>

        <p className="text-xs text-text-3">{AMOUNT_SIGN_HINT}</p>
        {form.error ? <FormError>{form.error}</FormError> : null}

        <ModalFooter>
          <ModalActions busy={form.saving} disabled={form.saving || form.issue !== null} onCancel={onCancel} submitLabel="Save split" />
        </ModalFooter>
      </form>
    </Modal>
  )
}
