import { invalidateRootVariants, TAX_ROOTS, type MutationUpdaters } from './shared'

const TAX_MUTATIONS = [
  'setTaxProfile',
  'createTaxPayStub',
  'updateTaxPayStub',
  'deleteTaxPayStub',
  'createTaxDividend',
  'updateTaxDividend',
  'deleteTaxDividend',
  'createTaxItem',
  'updateTaxItem',
  'deleteTaxItem',
] as const

export const taxMutationUpdaters: MutationUpdaters = Object.fromEntries(
  TAX_MUTATIONS.map((name) => [name, (_result, _args, cache) => invalidateRootVariants(cache, ...TAX_ROOTS)]),
)
