import { useState } from 'react'
import { useIsMobile } from '../../hooks/useIsMobile'
import { useTransactionSplit } from '../../hooks/useSelectedTransaction'
import type { Category, Transaction } from '../../types/graphql'
import { Modal } from '../common/Modal'
import { SplitTransactionModal } from './SplitTransactionModal'
import { TransactionDetailsPane, type TransactionDetailsPaneProps } from './TransactionDetailsPane'
import { TransactionDetailsSheet } from './TransactionDetailsSheet'
import { TransactionLookupDialog } from './TransactionLookupDialog'

export type DetailsView = 'details' | 'split'

type OverlayProps = Omit<TransactionDetailsPaneProps, 'focusSplitAction' | 'onSplit'> & {
  /** Close when an edit in the details view turns the transaction from unreviewed to reviewed (Review's queue). */
  closeOnReviewed?: boolean
  initialView?: DetailsView
  label: string
  titleId: string
}

function SplitTransactionEditor({ categories, onCancel, onSaved, transaction }: {
  categories: Category[]
  onCancel: () => void
  onSaved: () => void
  transaction: Transaction
}) {
  const parentId = transaction.splitParent?.id
  const { lookup, transaction: parent } = useTransactionSplit(parentId)

  if (!parentId) return <SplitTransactionModal categories={categories} onCancel={onCancel} onSaved={onSaved} original={transaction} parts={[]} />
  if (parent) return <SplitTransactionModal categories={categories} key={parent.id} onCancel={onCancel} onSaved={onSaved} original={parent} parts={parent.splitParts} />
  return <TransactionLookupDialog lookup={lookup} onClose={onCancel} title="Edit split" />
}

export function TransactionDetailsOverlay({ closeOnReviewed = false, initialView = 'details', label, ...pane }: OverlayProps) {
  const isMobile = useIsMobile()
  const [view, setView] = useState<DetailsView>(initialView)
  const [editorClosedFor, setEditorClosedFor] = useState<string>()

  if (view === 'split') {
    return (
      <SplitTransactionEditor
        categories={pane.categories}
        onCancel={initialView === 'split' ? pane.onClose : () => { setEditorClosedFor(pane.transaction.id); setView('details') }}
        onSaved={() => { pane.onSplitChange?.(); pane.onClose() }}
        transaction={pane.transaction}
      />
    )
  }

  const details = {
    ...pane,
    focusSplitAction: editorClosedFor === pane.transaction.id,
    onSplit: (saved?: Transaction) => {
      if (saved) pane.onUpdate?.(saved)
      setView('split')
    },
    onUpdate: (updated: Transaction) => {
      pane.onUpdate?.(updated)
      if (closeOnReviewed && !pane.transaction.isReviewed && updated.isReviewed) pane.onClose()
    },
  }
  if (isMobile) return <TransactionDetailsSheet key={pane.transaction.id} {...details} />
  return (
    <Modal label={label} onClose={pane.onClose} scrollable>
      <TransactionDetailsPane key={pane.transaction.id} {...details} />
    </Modal>
  )
}
