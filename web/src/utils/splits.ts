import type { Transaction } from '../types/graphql'
import { parseOptionalAmount } from './amount'
import { UNCATEGORIZED_CATEGORY_ID } from './categoryTint'

type SplitPartLike = { splitParent?: Pick<Transaction, 'id'> | null }
type RemainderLike = Pick<Transaction, 'isSplitRemainder'> & { category: Pick<Transaction['category'], 'id'> }

export function isSplitPart(transaction: SplitPartLike) {
  return transaction.splitParent != null
}

export function isRemainderLine(transaction: RemainderLike) {
  return transaction.isSplitRemainder
}

export function remainderNeedsCategory(transaction: RemainderLike) {
  return isRemainderLine(transaction) && transaction.category.id === UNCATEGORIZED_CATEGORY_ID
}

export function canSplit(transaction: SplitPartLike & Pick<Transaction, 'pending'>) {
  return !transaction.pending && !isSplitPart(transaction)
}

export function toCents(amount: number) {
  return Math.round(amount * 100)
}

export function fromCents(cents: number) {
  return cents / 100
}

export function amountInputCents(value: string) {
  const amount = parseOptionalAmount(value)
  return amount === undefined ? 0 : toCents(amount)
}

export function hasCategory(line: { categoryId: string }) {
  return line.categoryId !== '' && line.categoryId !== UNCATEGORIZED_CATEGORY_ID
}

/** The original's amount before the bank changed it, or null unless an uncategorized remainder line holds the difference. */
export function amountBeforeChange(original: Pick<Transaction, 'amount'>, parts: ReadonlyArray<RemainderLike & Pick<Transaction, 'amount'>>) {
  const remainder = parts.find(remainderNeedsCategory)
  return remainder ? fromCents(toCents(original.amount) - toCents(remainder.amount)) : null
}

export function transactionMerchant(transaction: Pick<Transaction, 'merchantName' | 'originalName'>) {
  return transaction.merchantName || transaction.originalName || 'Unknown merchant'
}
