import { act, renderHook, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { transactions, uncategorizedCategory } from '../../mocks/fixtures'
import { findTransaction } from '../../mocks/splitLedger'
import { captureMutation, mockGraphqlError } from '../../test/msw'
import { createProvidersWrapper } from '../../test/renderWithProviders'
import type { Transaction } from '../../types/graphql'
import { useSplitTransactionForm } from './useSplitTransactionForm'

const target = transactions[0]

function renderForm(original: Transaction, parts: Transaction[] = []) {
  const onSaved = vi.fn()
  const hook = renderHook(() => useSplitTransactionForm({ original, parts, onSaved }), { wrapper: createProvidersWrapper({ withGraphql: true }) })
  return { ...hook, onSaved }
}

function splitWithParts(id: string) {
  const original = findTransaction(id)
  if (!original) throw new Error(`missing fixture ${id}`)
  return original
}

describe('useSplitTransactionForm', () => {
  it('opens a new split with one line holding the whole amount and the original category', () => {
    const { result } = renderForm(target)
    expect(result.current.title).toBe('Split transaction')
    expect(result.current.lines).toEqual([{ key: 'line-0', categoryId: target.category.id, amount: '62.3', notes: '', isRemainder: false }])
    expect(result.current.issue).toBe('A split needs at least two parts.')
    expect(result.current.remaining).toBe(0)
    expect(result.current.canRemove).toBe(false)

    const uncategorized = renderForm({ ...target, category: uncategorizedCategory })
    expect(uncategorized.result.current.lines[0].categoryId).toBe('')
  })

  it('opens an edit with one line per part in order', () => {
    const original = splitWithParts('txn-07-changed')
    const { result } = renderForm(original, original.splitParts)
    expect(result.current.title).toBe('Edit split')
    expect(result.current.lines.map(({ id, amount, categoryId, notes, isRemainder }) => ({ id, amount, categoryId, notes, isRemainder }))).toEqual([
      { id: 'txn-07-changed-a', amount: '30', categoryId: '2', notes: '', isRemainder: false },
      { id: 'txn-07-changed-b', amount: '20', categoryId: '1', notes: 'Team lunch', isRemainder: false },
      { id: 'txn-07-changed-remainder', amount: '7', categoryId: '', notes: '', isRemainder: true },
    ])
    expect(result.current.issue).toBe('Choose a category for each part.')
    expect(result.current.bankChangeNote).toBe('The bank changed this charge from $50.00 to $57.00 after it was split. The $7.00 difference is in the remainder part. Give it a category, or remove it and add the amount to another part.')

    act(() => result.current.patchLine('txn-07-changed-remainder', { categoryId: '5' }))
    expect(result.current.bankChangeNote).toBeNull()
    expect(result.current.issue).toBeNull()
  })

  it('reports the first issue that applies and adds a part for what remains', () => {
    const { result } = renderForm(target)
    act(() => result.current.patchLine('line-0', { amount: '40' }))
    expect(result.current.remaining).toBe(22.3)
    act(() => result.current.addLine())
    expect(result.current.lines[1]).toMatchObject({ amount: '22.3', categoryId: '', isRemainder: false })
    expect(result.current.issue).toBe('Choose a category for each part.')

    act(() => result.current.patchLine(result.current.lines[1].key, { amount: '' }))
    expect(result.current.issue).toBe('Every part needs an amount other than zero.')
    act(() => result.current.patchLine(result.current.lines[1].key, { amount: '0' }))
    expect(result.current.issue).toBe('Every part needs an amount other than zero.')
    act(() => result.current.patchLine(result.current.lines[1].key, { amount: '20', categoryId: '5' }))
    expect(result.current.issue).toBe('The parts must add up to $62.30.')
    act(() => result.current.patchLine(result.current.lines[1].key, { amount: '22.30' }))
    expect(result.current.issue).toBeNull()

    act(() => result.current.addLine())
    expect(result.current.lines[2].amount).toBe('')
    act(() => result.current.removeLine(result.current.lines[2].key))
    act(() => result.current.removeLine(result.current.lines[1].key))
    act(() => result.current.removeLine('line-0'))
    expect(result.current.lines).toHaveLength(1)
  })

  it('orders the messages as two parts, amount, category, then sum when several apply', () => {
    const { result } = renderForm({ ...target, category: uncategorizedCategory })
    act(() => result.current.patchLine('line-0', { amount: '0' }))
    expect(result.current.issue).toBe('A split needs at least two parts.')

    act(() => result.current.patchLine('line-0', { amount: '10' }))
    act(() => result.current.addLine())
    const second = result.current.lines[1].key
    act(() => result.current.patchLine(second, { amount: '0' }))
    expect(result.current.issue).toBe('Every part needs an amount other than zero.')

    act(() => result.current.patchLine(second, { amount: '5' }))
    expect(result.current.remaining).toBe(47.3)
    expect(result.current.issue).toBe('Choose a category for each part.')

    act(() => result.current.patchLine('line-0', { categoryId: '1' }))
    act(() => result.current.patchLine(second, { categoryId: '5' }))
    expect(result.current.issue).toBe('The parts must add up to $62.30.')
  })

  it('treats the Uncategorized category as no category', () => {
    const original = splitWithParts('txn-07-changed')
    const { result } = renderForm(original, original.splitParts)
    act(() => result.current.patchLine('txn-07-changed-remainder', { categoryId: uncategorizedCategory.id }))
    expect(result.current.issue).toBe('Choose a category for each part.')
    expect(result.current.bankChangeNote).not.toBeNull()

    const split = splitWithParts('txn-07-split')
    const edited = renderForm(split, split.splitParts)
    act(() => edited.result.current.patchLine('txn-07-split-a', { categoryId: uncategorizedCategory.id }))
    expect(edited.result.current.issue).toBe('Choose a category for each part.')
  })

  it('compares in whole cents and accepts mixed signs', () => {
    const cents = renderForm({ ...target, amount: 0.3 })
    act(() => cents.result.current.patchLine('line-0', { amount: '0.1' }))
    act(() => cents.result.current.addLine())
    expect(cents.result.current.lines[1].amount).toBe('0.2')
    act(() => cents.result.current.patchLine(cents.result.current.lines[1].key, { categoryId: '5' }))
    expect(cents.result.current.remaining).toBe(0)
    expect(cents.result.current.issue).toBeNull()

    const paycheck = splitWithParts('txn-07-income')
    const mixed = renderForm(paycheck, paycheck.splitParts)
    expect(mixed.result.current.lines.map((line) => line.amount)).toEqual(['-4200', '900', '300'])
    expect(mixed.result.current.issue).toBeNull()
    act(() => mixed.result.current.patchLine('txn-07-income-b', { amount: '800' }))
    expect(mixed.result.current.issue).toBe('The parts must add up to -$3,000.00.')
  })

  it('sends only id, amount, category and trimmed notes for each line', async () => {
    const original = splitWithParts('txn-07-split')
    const splitTransaction = captureMutation('SplitTransaction', { splitTransaction: { __typename: 'SplitTransactionPayload', transaction: original } })
    const { result, onSaved } = renderForm(original, original.splitParts)

    act(() => result.current.patchLine('txn-07-split-a', { amount: '50.10', notes: '  ' }))
    act(() => result.current.patchLine('txn-07-split-b', { notes: ' Gift ' }))
    act(() => result.current.addLine())
    act(() => result.current.patchLine(result.current.lines[2].key, { categoryId: '8' }))
    await act(() => result.current.save())

    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1))
    expect(splitTransaction.input).toEqual({
      id: 'txn-07-split',
      parts: [
        { id: 'txn-07-split-a', amount: 50.1, categoryId: '1', notes: '' },
        { id: 'txn-07-split-b', amount: 35.25, categoryId: '5', notes: 'Gift' },
        { amount: 11.05, categoryId: '8', notes: '' },
      ],
    })
  })

  it('does not save while there is an issue and keeps a server error', async () => {
    const blocked = captureMutation('SplitTransaction', {})
    const invalid = renderForm(target)
    await act(() => invalid.result.current.save())
    expect(blocked.called).toBe(false)

    mockGraphqlError('SplitTransaction', 'split transactions are not supported yet', { kind: 'mutation' })
    const original = splitWithParts('txn-07-split')
    const { result, onSaved } = renderForm(original, original.splitParts)
    await act(() => result.current.save())
    await waitFor(() => expect(result.current.error).toContain('split transactions are not supported yet'))
    expect(onSaved).not.toHaveBeenCalled()
  })
})
