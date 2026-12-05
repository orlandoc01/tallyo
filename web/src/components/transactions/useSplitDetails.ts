import { useMutation } from 'urql'
import { UNSPLIT_TRANSACTION_MUTATION } from '../../graphql/mutations'
import { useSaveAction } from '../../hooks/useSaveAction'
import { useTransactionSplit } from '../../hooks/useSelectedTransaction'
import type { Transaction, UpdateTransactionPayload } from '../../types/graphql'
import { formatTransactionAmount } from '../../utils/currency'
import { transactionMerchant } from '../../utils/splits'

export function useSplitDetails(transaction: Transaction, { onOpenTransaction, onSplitChange }: {
  onOpenTransaction?: (transaction: Transaction) => void
  onSplitChange?: () => void
}) {
  const parent = transaction.splitParent ?? null
  const { lookup, transaction: original } = useTransactionSplit(parent?.id)
  const [, unsplitTransaction] = useMutation<{ unsplitTransaction: UpdateTransactionPayload }, { id: string }>(UNSPLIT_TRANSACTION_MUTATION)
  const { error: unsplitError, saving: unsplitting, save } = useSaveAction()
  if (!parent) return null

  const parentId = parent.id
  async function unsplit() {
    await save(() => unsplitTransaction({ id: parentId }), (result) => {
      onSplitChange?.()
      const restored = result.data?.unsplitTransaction.transaction
      if (restored) onOpenTransaction?.(restored)
    })
  }

  return {
    loadError: lookup.error?.message ?? null,
    merchant: transactionMerchant(original ?? transaction),
    original,
    originalAmount: formatTransactionAmount(parent.amount),
    parts: original?.splitParts,
    unsplit,
    unsplitError,
    unsplitting,
  }
}

export type SplitDetails = NonNullable<ReturnType<typeof useSplitDetails>>
