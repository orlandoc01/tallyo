import { categories, uncategorizedCategory } from '../mocks/fixtures'
import { amountBeforeChange, canSplit, fromCents, isRemainderLine, isSplitPart, remainderNeedsCategory, toCents, transactionMerchant } from './splits'

const line = (amount: number, isSplitRemainder = false, category = categories[0]) => ({ amount, category, isSplitRemainder })

describe('split helpers', () => {
  it('recognises a part by its parent', () => {
    expect(isSplitPart({ splitParent: { id: 'txn-1' } })).toBe(true)
    expect(isSplitPart({ splitParent: null })).toBe(false)
    expect(isSplitPart({})).toBe(false)
  })

  it('tells a remainder line from one that still needs a category', () => {
    expect(isRemainderLine(line(7, true))).toBe(true)
    expect(isRemainderLine(line(7))).toBe(false)
    expect(remainderNeedsCategory(line(7, true, uncategorizedCategory))).toBe(true)
    expect(remainderNeedsCategory(line(7, true))).toBe(false)
    expect(remainderNeedsCategory(line(7, false, uncategorizedCategory))).toBe(false)
  })

  it('allows splitting only posted transactions that are not parts', () => {
    expect(canSplit({ pending: false })).toBe(true)
    expect(canSplit({ pending: true })).toBe(false)
    expect(canSplit({ pending: false, splitParent: { id: 'txn-1' } })).toBe(false)
  })

  it('converts to whole cents and back', () => {
    expect(toCents(0.1) + toCents(0.2)).toBe(toCents(0.3))
    expect(toCents(-12.345)).toBe(-1234)
    expect(fromCents(1999)).toBe(19.99)
  })

  it('derives the amount before the bank changed it only from an uncategorized remainder line', () => {
    expect(amountBeforeChange({ amount: 57 }, [line(30), line(20)])).toBeNull()
    expect(amountBeforeChange({ amount: 57 }, [line(30), line(20), line(7, true, uncategorizedCategory)])).toBe(50)
    expect(amountBeforeChange({ amount: 57 }, [line(30), line(20), line(7, true)])).toBeNull()
    expect(amountBeforeChange({ amount: 0.3 }, [line(0.2), line(0.1, true, uncategorizedCategory)])).toBe(0.2)
  })

  it('names a transaction by merchant, then original name', () => {
    expect(transactionMerchant({ merchantName: 'Target', originalName: 'TARGET STORE' })).toBe('Target')
    expect(transactionMerchant({ merchantName: null, originalName: 'TARGET STORE' })).toBe('TARGET STORE')
    expect(transactionMerchant({ merchantName: null, originalName: null })).toBe('Unknown merchant')
  })
})
