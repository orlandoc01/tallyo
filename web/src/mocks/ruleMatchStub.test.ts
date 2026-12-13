import { describe, expect, it } from 'vitest'
import type { RuleMatchInput } from '../types/graphql'
import { allTransactions, transactions } from './fixtures'
import { stubRuleMatchPreview } from './ruleMatchStub'

function matchedIds(input: RuleMatchInput) {
  return stubRuleMatchPreview(input).transactions.map((transaction) => transaction.id)
}

describe('rule match stub', () => {
  it('matches when either pattern matches, newest first', () => {
    expect(matchedIds({ merchantPattern: 'chipotle', originalPattern: 'TARGET RET' })).toEqual(['txn-07-unreviewed', 'txn-06-restaurant-1', 'txn-2', 'txn-04-restaurant-1'])
  })

  it('trims the patterns and ignores case', () => {
    expect(matchedIds({ merchantPattern: '  tArGeT ' })).toEqual(['txn-2', 'txn-1'])
    expect(matchedIds({ originalPattern: ' store ' })).toEqual(['txn-1'])
  })

  it('folds the case of ASCII letters only', () => {
    allTransactions.push({ ...transactions[2], id: 'txn-accent', merchantName: 'CAFÉ' })
    expect(matchedIds({ merchantPattern: 'cafÉ' })).toEqual(['txn-accent'])
    expect(stubRuleMatchPreview({ merchantPattern: 'café' }).totalCount).toBe(0)
  })

  it('tests the merchant pattern on the original name only when there is no merchant name', () => {
    expect(stubRuleMatchPreview({ merchantPattern: 'acme' }).totalCount).toBe(0)
    expect(matchedIds({ originalPattern: 'acme' })).toEqual(['txn-06-income', 'txn-04-income'])

    allTransactions.push({ ...transactions[2], id: 'txn-unnamed', merchantName: null })
    expect(matchedIds({ merchantPattern: 'CLOUDFLARE' })).toEqual(['txn-unnamed', 'txn-cloudflare'])
    allTransactions.push({ ...transactions[2], id: 'txn-blank', merchantName: '' })
    expect(matchedIds({ merchantPattern: 'CLOUDFLARE' })).toEqual(['txn-unnamed', 'txn-cloudflare'])
  })

  it('returns nothing without a name pattern', () => {
    expect(stubRuleMatchPreview({})).toEqual({ __typename: 'RuleMatchPreview', totalCount: 0, transactions: [] })
    expect(stubRuleMatchPreview({ merchantPattern: '   ', originalPattern: '', amountMin: 0, accountIds: ['acct-1'] }).totalCount).toBe(0)
  })

  it('treats both amount bounds as inclusive', () => {
    expect(matchedIds({ merchantPattern: 'chipotle', amountMin: 18.2, amountMax: 65 })).toEqual(['txn-07-unreviewed', 'txn-06-restaurant-1'])
    expect(matchedIds({ merchantPattern: 'chipotle', amountMin: 65.01 })).toEqual(['txn-04-restaurant-1'])
    expect(matchedIds({ merchantPattern: 'target', amountMax: -52.12 })).toEqual(['txn-2'])
  })

  it('keeps only the listed accounts, and every account when none is listed', () => {
    expect(stubRuleMatchPreview({ merchantPattern: 'target', accountIds: ['acct-2'] }).totalCount).toBe(0)
    expect(stubRuleMatchPreview({ merchantPattern: 'target', accountIds: ['acct-2', 'acct-1'] }).totalCount).toBe(2)
    expect(stubRuleMatchPreview({ merchantPattern: 'target', accountIds: [] }).totalCount).toBe(2)
  })

  it('leaves out pending transactions, split originals and split parts, and includes hidden ones', () => {
    expect(matchedIds({ merchantPattern: 'pizza hut' })).toEqual(['txn-06-restaurant-2'])
    expect(matchedIds({ merchantPattern: 'trader joe' })).toEqual(['txn-04-groceries'])
    expect(matchedIds({ merchantPattern: 'employer' })).toEqual(['txn-06-income', 'txn-04-income'])
    expect(stubRuleMatchPreview({ merchantPattern: 'target' }).transactions.map((transaction) => transaction.isHidden)).toEqual([true, false])
  })

  it('returns the newest four and counts every match', () => {
    const preview = stubRuleMatchPreview({ merchantPattern: 'e' })
    expect(preview.totalCount).toBe(11)
    expect(preview.transactions.map((transaction) => transaction.id)).toEqual(['txn-07-unreviewed', 'txn-06-groceries', 'txn-06-restaurant-1', 'txn-06-income'])
  })
})
