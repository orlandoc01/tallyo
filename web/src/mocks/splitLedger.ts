import type { SplitTransactionInput, Transaction, UpdateTransactionInput } from '../types/graphql'
import { toCents } from '../utils/splits'
import { allTransactions, categories, splitOriginals, tags, uncategorizedCategory } from './fixtures'

const initialLedger = [...allTransactions]
const initialOriginals = [...splitOriginals]
let createdParts = 0

export function resetSplitLedger() {
  allTransactions.splice(0, allTransactions.length, ...initialLedger)
  splitOriginals.splice(0, splitOriginals.length, ...initialOriginals)
  createdParts = 0
}

export function isSplitOriginal(id: string) {
  return splitOriginals.some((transaction) => transaction.id === id)
}

export function isLedgerPart(id: string) {
  return allTransactions.some((transaction) => transaction.id === id && transaction.splitParent != null)
}

function partsOf(originalId: string) {
  return allTransactions.filter((transaction) => transaction.splitParent?.id === originalId)
}

function categoryFor(id: string) {
  return [uncategorizedCategory, ...categories].find((category) => category.id === id)
}

export function withSplitParts(transaction: Transaction): Transaction {
  return { ...transaction, splitParts: partsOf(transaction.id) }
}

export function findTransaction(id: string): Transaction | null {
  const original = splitOriginals.find((transaction) => transaction.id === id)
  if (original) return withSplitParts(original)
  return allTransactions.find((transaction) => transaction.id === id) ?? null
}

function removeFromLedger(ids: Set<string>) {
  const kept = allTransactions.filter((transaction) => !ids.has(transaction.id))
  allTransactions.splice(0, allTransactions.length, ...kept)
}

function splitRejection(target: Transaction | undefined, input: SplitTransactionInput) {
  if (!target) return 'transaction not found'
  if (target.splitParent) return 'a part of a split cannot be split'
  if (target.pending) return 'a pending transaction cannot be split'
  if (input.parts.length < 2) return 'a split needs at least two parts'
  const keptIds = input.parts.flatMap((part) => part.id ? [part.id] : [])
  const ownIds = new Set(partsOf(target.id).map((part) => part.id))
  if (keptIds.some((id) => !ownIds.has(id))) return 'a part does not belong to this transaction'
  if (new Set(keptIds).size !== keptIds.length) return 'a part is listed more than once'
  if (input.parts.some((part) => toCents(part.amount) === 0)) return 'a part cannot be zero'
  if (input.parts.some((part) => categoryFor(part.categoryId) === undefined || part.categoryId === uncategorizedCategory.id)) return 'every part needs a category'
  const total = input.parts.reduce((sum, part) => sum + toCents(part.amount), 0)
  return total === toCents(target.amount) ? null : 'parts must add up to the transaction amount'
}

export function splitTransaction(input: SplitTransactionInput): { error: string } | { transaction: Transaction } {
  const existingOriginal = splitOriginals.find((transaction) => transaction.id === input.id)
  const target = existingOriginal ?? allTransactions.find((transaction) => transaction.id === input.id)
  const error = splitRejection(target, input)
  if (error || !target) return { error: error ?? 'transaction not found' }

  const original: Transaction = { ...target, splitParts: [] }
  const oldParts = partsOf(original.id)
  const parts = input.parts.map((part): Transaction => {
    const kept = oldParts.find((item) => item.id === part.id)
    return {
      ...(kept ?? { ...original, id: `${original.id}-part-${createdParts += 1}`, notes: null, isSplitRemainder: false }),
      amount: part.amount,
      category: categoryFor(part.categoryId)!,
      isReviewed: true,
      splitParent: original,
      ...(part.notes == null ? {} : { notes: part.notes.trim() || null }),
    }
  })

  removeFromLedger(new Set([original.id, ...oldParts.map((part) => part.id)]))
  allTransactions.push(...parts)
  splitOriginals.splice(0, splitOriginals.length, ...splitOriginals.filter((transaction) => transaction.id !== original.id), original)
  return { transaction: { ...original, splitParts: parts } }
}

export function unsplitTransaction(id: string): { error: string } | { transaction: Transaction } {
  const original = splitOriginals.find((transaction) => transaction.id === id)
  if (!original) return { error: 'transaction is not split' }
  removeFromLedger(new Set(partsOf(id).map((part) => part.id)))
  splitOriginals.splice(splitOriginals.indexOf(original), 1)
  const restored: Transaction = { ...original, isReviewed: false, splitParts: [] }
  allTransactions.push(restored)
  return { transaction: restored }
}

export function updateLedgerPart(input: UpdateTransactionInput): Transaction | null {
  const index = allTransactions.findIndex((transaction) => transaction.id === input.id && transaction.splitParent != null)
  if (index < 0) return null
  const part = allTransactions[index]
  const { categoryId, tagIds, ...fields } = input.updates
  const updated: Transaction = {
    ...part,
    ...Object.fromEntries(Object.entries(fields).filter(([, value]) => value !== undefined)),
    category: (categoryId != null ? categoryFor(categoryId) : undefined) ?? part.category,
    isReviewed: categoryId != null ? true : part.isReviewed,
    tags: tagIds ? tags.filter((tag) => tagIds.includes(tag.id)) : part.tags,
  }
  allTransactions[index] = updated
  return updated
}
