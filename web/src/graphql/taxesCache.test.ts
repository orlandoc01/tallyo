import { describe, expect, it, vi } from 'vitest'
import type { Cache } from '@urql/exchange-graphcache'
import { adminMutationUpdaters } from './cache/admin'
import { taxMutationUpdaters } from './cache/taxes'
import { invalidateRootVariants, type InvalidatingCache } from './cache/shared'

function fakeCache() {
  const invalidate = vi.fn()
  const cache: InvalidatingCache = {
    inspectFields: () => [
      { fieldName: 'taxEstimate', arguments: { input: { ownerId: 'owner-1', year: 2026 } } },
      { fieldName: 'taxEstimate', arguments: { input: { ownerId: 'owner-2', year: 2025 } } },
      { fieldName: 'owners', arguments: null },
    ],
    updateQuery: () => undefined,
    invalidate,
  }
  return { cache, invalidate }
}

describe('invalidateRootVariants', () => {
  it('invalidates every cached variant of the named roots with their arguments', () => {
    const { cache, invalidate } = fakeCache()
    invalidateRootVariants(cache, 'taxEstimate')
    expect(invalidate.mock.calls).toEqual([
      ['Query', 'taxEstimate', { input: { ownerId: 'owner-1', year: 2026 } }],
      ['Query', 'taxEstimate', { input: { ownerId: 'owner-2', year: 2025 } }],
    ])
  })

  it('is wired for every tax mutation', () => {
    const { cache, invalidate } = fakeCache()
    const names = Object.keys(taxMutationUpdaters)
    expect(names).toEqual(['setTaxProfile', 'setTaxDeductionMethod', 'createTaxPayStub', 'updateTaxPayStub', 'deleteTaxPayStub', 'createTaxDividend', 'updateTaxDividend', 'deleteTaxDividend', 'createTaxItem', 'updateTaxItem', 'deleteTaxItem', 'createTaxDeduction', 'updateTaxDeduction', 'deleteTaxDeduction'])
    for (const name of names) taxMutationUpdaters[name]({}, {}, cache as unknown as Cache)
    expect(invalidate).toHaveBeenCalledTimes(names.length * 2)
  })

  it('invalidates the owners list and every tax estimate when an owner is deleted', () => {
    const { cache, invalidate } = fakeCache()
    adminMutationUpdaters.deleteOwner({}, { id: 'owner-2' }, cache as unknown as Cache)
    expect(invalidate.mock.calls).toEqual([
      ['Query', 'owners'],
      ['Query', 'taxEstimate', { input: { ownerId: 'owner-1', year: 2026 } }],
      ['Query', 'taxEstimate', { input: { ownerId: 'owner-2', year: 2025 } }],
    ])
    adminMutationUpdaters.createOwner({}, {}, cache as unknown as Cache)
    expect(invalidate).toHaveBeenCalledTimes(4)
  })
})
