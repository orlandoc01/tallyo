import { useRef, useState } from 'react'
import type { Category, Transaction } from '../../types/graphql'
import { formatCurrency } from '../../utils/currency'
import { remainderNeedsCategory, transactionMerchant } from '../../utils/splits'
import { Button } from '../common/Button'
import { FormWarning } from '../common/FormControls'
import { CategoryDropdown } from './CategoryDropdown'
import type { DetailsView } from './TransactionDetailsOverlay'
import { isApprovable, reviewActions, type ReviewAction } from './reviewActions'
import { MobileTransactionRow, TransactionRow } from './TransactionRow'

const ACTION_LABEL: Record<ReviewAction, { text: string; name: (merchant: string) => string }> = {
  split: { text: 'Split', name: (merchant) => `Split ${merchant}` },
  'edit-split': { text: 'Edit split', name: (merchant) => `Edit split for ${merchant}` },
  approve: { text: 'Approve', name: (merchant) => `Approve ${merchant}` },
}

export interface ReviewQueueContext {
  canWriteTransactions: boolean
  categories: Category[]
  hasActionColumn: boolean
  onApprove: (transaction: Transaction) => void
  onCategorize: (transaction: Transaction, categoryId: string) => void
  onOpen: (transaction: Transaction, view: DetailsView) => void
  updatingIds: Set<string>
}

export function ReviewQueueItem({ ctx, mobile = false, transaction }: { ctx: ReviewQueueContext; mobile?: boolean; transaction: Transaction }) {
  const [choosingCategory, setChoosingCategory] = useState(false)
  const chooseCategoryRef = useRef<HTMLButtonElement>(null)
  const merchant = transactionMerchant(transaction)
  const updating = ctx.updatingIds.has(transaction.id)
  const actions = reviewActions(transaction, ctx.canWriteTransactions)

  const buttons = actions.map((action) => (
    <Button
      aria-label={mobile ? ACTION_LABEL[action].name(merchant) : undefined}
      disabled={updating}
      key={action}
      onClick={(event) => {
        event.stopPropagation()
        if (action === 'approve') ctx.onApprove(transaction)
        else ctx.onOpen(transaction, 'split')
      }}
      size="sm"
      variant="secondary"
    >
      {ACTION_LABEL[action].text}
    </Button>
  ))
  const note = remainderNeedsCategory(transaction) ? (
    <FormWarning variant="amber">
      The amount changed by {formatCurrency(transaction.amount)} after this was split. Choose a category for the difference, or edit the split to move it into another part.
    </FormWarning>
  ) : null
  const row = {
    categories: ctx.categories,
    divider: false,
    isUpdatingCategory: updating,
    onCategoryChange: (target: Transaction, category: Category) => ctx.onCategorize(target, category.id),
    onDetailsOpen: (target: Transaction) => ctx.onOpen(target, 'details'),
    showDate: true,
    transaction,
  }

  if (!mobile) {
    return (
      <div className="border-b border-border">
        <TransactionRow {...row} action={<span className="flex items-center gap-2">{buttons}</span>} hasActionColumn={ctx.hasActionColumn} />
        {note ? <div className="pb-2.5 pl-[66px] pr-5">{note}</div> : null}
      </div>
    )
  }

  const needsCategory = !isApprovable(transaction)
  return (
    <div className="border-b border-border">
      <MobileTransactionRow {...row} />
      {note ? <div className="px-4 pb-2">{note}</div> : null}
      {needsCategory || buttons.length > 0 ? (
        <div className="flex justify-end gap-2 px-4 pb-2.5">
          {needsCategory ? (
            <>
              <Button aria-label={`Choose category for ${merchant}`} disabled={updating} onClick={() => setChoosingCategory((open) => !open)} ref={chooseCategoryRef} size="sm" variant="secondary">Choose category</Button>
              <CategoryDropdown anchorRef={chooseCategoryRef} categories={ctx.categories} isOpen={choosingCategory} onClose={() => setChoosingCategory(false)} onSelect={(category) => ctx.onCategorize(transaction, category.id)} />
            </>
          ) : null}
          {buttons}
        </div>
      ) : null}
    </div>
  )
}
