import { createGraphqlClient } from '../graphql/client'
import { UPDATE_TRANSACTION_MUTATION } from '../graphql/mutations'
import { UNCATEGORIZED_CATEGORY_ID } from '../utils/categoryTint'
import { toCents } from '../utils/splits'
import { allTransactions, splitOriginals } from './fixtures'
import { findTransaction, isLedgerPart, splitTransaction, unsplitTransaction, updateLedgerPart } from './splitLedger'

const part = (amount: number, categoryId = '1') => ({ amount, categoryId })

describe('stub split ledger', () => {
  it('lists parts and keeps originals reachable by id only', () => {
    expect(splitOriginals).toHaveLength(3)
    for (const original of splitOriginals) {
      const found = findTransaction(original.id)
      expect(allTransactions.some((transaction) => transaction.id === original.id)).toBe(false)
      expect(found?.splitParts.reduce((sum, item) => sum + toCents(item.amount), 0)).toBe(toCents(original.amount))
      expect(found?.splitParts.every((item) => item.splitParent?.id === original.id && item.splitParts.length === 0)).toBe(true)
      expect(() => JSON.stringify(found)).not.toThrow()
    }
    expect(findTransaction('txn-07-split-a')?.splitParent?.id).toBe('txn-07-split')
    expect(findTransaction('missing')).toBeNull()
  })

  it.each([
    ['missing', [part(1), part(2)], 'transaction not found'],
    ['txn-07-split-a', [part(30), part(31.15)], 'a part of a split cannot be split'],
    ['txn-07-pending', [part(20), part(3.5)], 'a pending transaction cannot be split'],
    ['txn-1', [part(62.3)], 'a split needs at least two parts'],
    ['txn-1', [part(62.3), part(0)], 'a part cannot be zero'],
    ['txn-1', [part(60), part(2.3, UNCATEGORIZED_CATEGORY_ID)], 'every part needs a category'],
    ['txn-1', [part(60), part(2)], 'parts must add up to the transaction amount'],
    ['txn-07-split', [{ ...part(61.15), id: 'txn-07-split-a' }, { ...part(35.25), id: 'txn-07-changed-a' }], 'a part does not belong to this transaction'],
    ['txn-07-split', [{ ...part(61.15), id: 'txn-07-split-a' }, { ...part(35.25), id: 'txn-07-split-a' }], 'a part is listed more than once'],
  ])('rejects splitting %s with %j', (id, parts, error) => {
    expect(splitTransaction({ id, parts })).toEqual({ error })
  })

  it('splits, edits in the order sent, and unsplits back to an unreviewed original', () => {
    const created = splitTransaction({ id: 'txn-1', parts: [{ ...part(0.1), notes: ' ' }, part(62.2, '5')] })
    if ('error' in created) throw new Error(created.error)
    const [first, second] = created.transaction.splitParts
    expect(allTransactions.some((transaction) => transaction.id === 'txn-1')).toBe(false)
    expect([first.notes, first.isReviewed, second.category.id]).toEqual([null, true, '5'])

    const edited = splitTransaction({ id: 'txn-1', parts: [{ id: second.id, amount: 40, categoryId: '5', notes: 'kept' }, part(20), part(2.3)] })
    if ('error' in edited) throw new Error(edited.error)
    expect(edited.transaction.splitParts.map((item) => item.amount)).toEqual([40, 20, 2.3])
    expect(edited.transaction.splitParts[0]).toMatchObject({ id: second.id, notes: 'kept' })
    expect(isLedgerPart(first.id)).toBe(false)
    const partIds = allTransactions.filter((transaction) => transaction.splitParent?.id === 'txn-1').map((transaction) => transaction.id)
    expect(new Set(partIds).size).toBe(3)

    expect(unsplitTransaction('txn-1')).toMatchObject({ transaction: { id: 'txn-1', isReviewed: false, splitParts: [] } })
    expect(allTransactions.filter((transaction) => transaction.splitParent?.id === 'txn-1')).toEqual([])
    expect(unsplitTransaction('txn-1')).toEqual({ error: 'transaction is not split' })
  })

  it('rejects an update to a split original', async () => {
    const result = await createGraphqlClient().mutation(UPDATE_TRANSACTION_MUTATION, { input: { id: 'txn-07-split', updates: { notes: 'x' } } }).toPromise()
    expect(result.error?.message).toContain('a split transaction cannot be updated')
  })

  it('keeps edits to a part and marks a categorized one reviewed', () => {
    expect(updateLedgerPart({ id: 'txn-1', updates: { notes: 'x' } })).toBeNull()
    const updated = updateLedgerPart({ id: 'txn-07-changed-remainder', updates: { categoryId: '2', tagIds: ['tag-1'] } })
    expect(updated).toMatchObject({ category: { id: '2' }, isReviewed: true, isSplitRemainder: true, tags: [{ id: 'tag-1' }] })
    expect(findTransaction('txn-07-changed-remainder')).toBe(updated)
  })
})
