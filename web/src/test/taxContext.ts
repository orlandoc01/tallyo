import { act } from '@testing-library/react'
import { vi } from 'vitest'
import type { TaxSourceContext } from '../components/taxes/taxSourceRows'
import type { TaxMutations } from '../hooks/useTaxMutations'

const MUTATION_NAMES = ['setTaxProfile', 'setTaxDeductionMethod', 'createTaxPayStub', 'updateTaxPayStub', 'deleteTaxPayStub', 'createTaxDividend', 'updateTaxDividend', 'deleteTaxDividend', 'createTaxItem', 'updateTaxItem', 'deleteTaxItem', 'createTaxDeduction', 'updateTaxDeduction', 'deleteTaxDeduction'] as const
type FakeMutations = Record<(typeof MUTATION_NAMES)[number], ReturnType<typeof vi.fn>>

export function fakeTaxContext(writable = true): TaxSourceContext & { mutations: FakeMutations; errors: Record<string, string>; onEditError: ReturnType<typeof vi.fn<TaxSourceContext['onEditError']>> } {
  const mutations = Object.fromEntries(MUTATION_NAMES.map((name) => [name, vi.fn(async () => ({}))])) as FakeMutations
  const errors: Record<string, string> = {}
  const onEditError = vi.fn((source: string, message: string | null) => {
    if (message === null) delete errors[source]
    else errors[source] = message
  })
  return { ownerId: 'owner-1', year: 2026, code: 'CA', writable, errors, onEditError, mutations: mutations as unknown as TaxMutations & FakeMutations }
}

export function heldMutation(mock: FakeMutations[keyof FakeMutations]) {
  let settle!: (result: { error?: { message: string } }) => void
  mock.mockReturnValueOnce(new Promise((resolve) => { settle = resolve }))
  return (result: { error?: { message: string } } = {}) => act(async () => { settle(result) })
}
