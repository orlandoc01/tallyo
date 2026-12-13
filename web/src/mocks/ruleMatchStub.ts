import type { RuleMatchInput, RuleMatchPreview, Transaction } from '../types/graphql'
import { allTransactions } from './fixtures'

const MAX_PREVIEW_TRANSACTIONS = 4

function asciiLower(text: string) {
  return text.replace(/[A-Z]/g, (letter) => letter.toLowerCase())
}

function normalizedPattern(pattern: string | null | undefined) {
  return asciiLower(pattern?.trim() ?? '')
}

function nameMatches(transaction: Transaction, merchantPattern: string, originalPattern: string) {
  const merchantSubject = asciiLower(transaction.merchantName ?? transaction.originalName ?? '')
  const originalSubject = asciiLower(transaction.originalName ?? '')
  return (merchantPattern !== '' && merchantSubject.includes(merchantPattern))
    || (originalPattern !== '' && originalSubject.includes(originalPattern))
}

function newestFirst(a: Transaction, b: Transaction) {
  return b.datetime.localeCompare(a.datetime) || b.id.localeCompare(a.id)
}

// The fixtures have fixed dates, so the contract's 90-day window is not applied.
export function stubRuleMatchPreview(input: RuleMatchInput): RuleMatchPreview {
  const merchantPattern = normalizedPattern(input.merchantPattern)
  const originalPattern = normalizedPattern(input.originalPattern)
  const accountIds = input.accountIds ?? []
  const matches = merchantPattern === '' && originalPattern === '' ? [] : allTransactions
    .filter((transaction) => !transaction.pending && transaction.splitParent == null)
    .filter((transaction) => nameMatches(transaction, merchantPattern, originalPattern))
    .filter((transaction) => input.amountMin == null || transaction.amount >= input.amountMin)
    .filter((transaction) => input.amountMax == null || transaction.amount <= input.amountMax)
    .filter((transaction) => accountIds.length === 0 || accountIds.includes(transaction.account.id))
    .sort(newestFirst)
  return { __typename: 'RuleMatchPreview', totalCount: matches.length, transactions: matches.slice(0, MAX_PREVIEW_TRANSACTIONS) }
}
