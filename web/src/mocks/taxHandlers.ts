import { HttpResponse } from 'msw'
import type { CreateTaxDeductionInput, CreateTaxDividendInput, CreateTaxItemInput, CreateTaxPayStubInput, DeductionMethod, DeleteTaxDeductionInput, DeleteTaxDividendInput, DeleteTaxItemInput, DeleteTaxPayStubInput, Owner, SetTaxDeductionMethodInput, SetTaxProfileInput, TaxDeduction, TaxDividend, TaxEstimate, TaxEstimateInput, TaxItem, TaxPayStub, TaxProfile, UpdateTaxDeductionInput, UpdateTaxDividendInput, UpdateTaxItemInput, UpdateTaxPayStubInput } from '../types/graphql'
import { owners } from './fixtures'
import { api } from './graphqlLink'
import { emptyComputation, isSupportedProfile, ratesFor, sampleRates, round2, taxEstimateKey, taxEstimates } from './taxFixtures'

// ponytail: the stub never recomputes `computation` after a mutation; the server owns the calculator, so dev:stub figures stay static.
const NOW = '2026-10-18T00:00:00Z'
let nextId = 100

function estimateFor(ownerId: string, year: number) {
  return taxEstimates.get(taxEstimateKey(ownerId, year)) ?? null
}

// ponytail: no calculator in the stub, so a joint estimate shows whichever spouse's static computation has data.
function jointView(estimate: TaxEstimate): TaxEstimate {
  const { profile } = estimate
  const partner = profile.filingStatus === 'MARRIED_FILING_JOINTLY' && profile.partner ? estimateFor(profile.partner.id, profile.year) : null
  if (!partner) return estimate
  return {
    ...estimate,
    payStubs: [...estimate.payStubs, ...partner.payStubs],
    dividends: [...estimate.dividends, ...partner.dividends],
    items: [...estimate.items, ...partner.items],
    deductions: [...estimate.deductions, ...partner.deductions],
    hasSourceData: estimate.hasSourceData || partner.hasSourceData,
    computation: estimate.hasSourceData ? estimate.computation : partner.computation,
  }
}

const MAX_AMOUNT = 1_000_000_000

type ProfileFields = Pick<TaxProfile, 'filingStatus' | 'residentState' | 'partner'>

// ponytail: the method changes only which stored figure `deduction` reports; tax is not recomputed.
function setDeductionMethod(estimate: TaxEstimate, method: DeductionMethod) {
  estimate.profile.deductionMethod = method
  const federal = estimate.computation?.federal
  if (federal) Object.assign(federal, { deductionMethod: method, deduction: method === 'ITEMIZED' ? federal.itemized.total : federal.standardDeduction })
  return estimate.profile
}

function upsertProfile(owner: Owner, year: number, fields: ProfileFields, method: DeductionMethod) {
  const existing = estimateFor(owner.id, year)
  const supported = isSupportedProfile(year, fields.residentState)
  const estimate: TaxEstimate = {
    __typename: 'TaxEstimate',
    profile: { __typename: 'TaxProfile', id: existing?.profile.id ?? `tax-profile-${nextId++}`, owner, year, ...fields, deductionMethod: method, updatedAt: NOW },
    payStubs: existing?.payStubs ?? [],
    dividends: existing?.dividends ?? [],
    items: existing?.items ?? [],
    deductions: existing?.deductions ?? [],
    supported,
    hasSourceData: existing?.hasSourceData ?? false,
    rates: supported ? ratesFor(fields.filingStatus) : null,
    computation: supported ? (existing?.computation ?? emptyComputation(fields.residentState)) : null,
  }
  taxEstimates.set(taxEstimateKey(owner.id, year), estimate)
  return setDeductionMethod(estimate, method)
}

function unpairFormerPartners(year: number, pairing: string[]) {
  return [...taxEstimates.values()]
    .map((estimate) => estimate.profile)
    .filter((profile) => profile.year === year && profile.partner && pairing.includes(profile.partner.id) && !pairing.includes(profile.owner.id))
    .map((profile) => upsertProfile(profile.owner, year, { filingStatus: 'SINGLE', residentState: profile.residentState, partner: null }, profile.deductionMethod))
}

function isMarried(filingStatus: TaxProfile['filingStatus']) {
  return filingStatus === 'MARRIED_FILING_JOINTLY' || filingStatus === 'MARRIED_FILING_SEPARATELY'
}

function requireEstimate(ownerId: string, year: number) {
  const estimate = estimateFor(ownerId, year)
  if (!estimate) throw new Error('set up a tax profile first')
  return estimate
}

function findEstimateWith<K extends 'payStubs' | 'dividends' | 'items'>(list: K, id: string) {
  for (const estimate of taxEstimates.values()) {
    const rows = estimate[list] as Array<{ id: string }>
    const index = rows.findIndex((row) => row.id === id)
    if (index >= 0) return { estimate, rows, index }
  }
  throw new Error(`unknown ${list} id ${id}`)
}

function touch(estimate: TaxEstimate) {
  estimate.hasSourceData = estimate.payStubs.length + estimate.dividends.length + estimate.items.length > 0
}

type GraphqlBody = { data?: Record<string, unknown>; errors?: Array<{ message: string }> }

function findDeduction(id: string) {
  for (const { deductions } of taxEstimates.values()) {
    const index = deductions.findIndex((deduction) => deduction.id === id)
    if (index >= 0) return { deductions, index }
  }
  return null
}

function withErrors(handler: () => Record<string, unknown>) {
  try {
    return HttpResponse.json<GraphqlBody>({ data: handler() })
  } catch (error) {
    return HttpResponse.json<GraphqlBody>({ errors: [{ message: error instanceof Error ? error.message : 'tax mutation failed' }] })
  }
}

function payStubFromInput(input: CreateTaxPayStubInput, owner: Owner): TaxPayStub {
  const k401Deferrals = input.k401Deferrals ?? 0
  const otherPreTax = input.otherPreTax ?? 0
  const socialSecurityWages = input.socialSecurityWages ?? input.medicareWages
  return {
    __typename: 'TaxPayStub',
    id: `tax-stub-${nextId++}`,
    owner,
    employer: input.employer,
    medicareWages: input.medicareWages,
    taxableWages: round2(input.medicareWages - Math.min(k401Deferrals, sampleRates.federal.k401DeferralLimit) - otherPreTax),
    k401Deferrals,
    otherPreTax,
    hsaContributions: input.hsaContributions ?? 0,
    socialSecurityWages,
    federalWithheld: input.federalWithheld,
    socialSecurityWithheld: input.socialSecurityWithheld ?? round2(Math.min(socialSecurityWages, sampleRates.federal.socialSecurityWageBase) * sampleRates.federal.socialSecurityRate),
    medicareWithheld: input.medicareWithheld ?? round2(input.medicareWages * sampleRates.federal.medicareRate),
    stateWithheld: input.stateWithheld,
    sdiWithheld: input.sdiWithheld ?? round2(input.medicareWages * sampleRates.state.sdiRate),
    updatedAt: NOW,
  }
}

function dividendFromInput(input: CreateTaxDividendInput, owner: Owner): TaxDividend {
  return {
    __typename: 'TaxDividend',
    id: `tax-div-${nextId++}`,
    owner,
    fund: input.fund,
    institution: input.institution ?? null,
    gross: input.gross,
    qualified: input.qualified,
    nonQualified: round2(input.gross - input.qualified),
    usGovernment: input.usGovernment ?? 0,
    foreignTaxPaid: input.foreignTaxPaid ?? 0,
    updatedAt: NOW,
  }
}

function definedFields<T extends object>(input: T): Partial<T> {
  return Object.fromEntries(Object.entries(input).filter(([key, value]) => key !== 'id' && value !== null && value !== undefined)) as Partial<T>
}

export const taxHandlers = [
  api.query('TaxEstimate', ({ variables }) => {
    const input = variables.input as TaxEstimateInput
    const estimate = estimateFor(input.ownerId, input.year)
    return HttpResponse.json({ data: { taxEstimate: estimate && jointView(estimate) } })
  }),
  api.mutation('SetTaxProfile', ({ variables }) => withErrors(() => {
    const input = variables.input as SetTaxProfileInput
    const residentState = input.residentState.toUpperCase()
    if (!/^[A-Z]{2}$/.test(residentState)) throw new Error('resident state must be a two-letter code')
    const owner = owners.find((candidate) => candidate.id === input.ownerId) ?? owners[0]
    const partner = input.partnerOwnerId ? owners.find((candidate) => candidate.id === input.partnerOwnerId) ?? null : null
    if (input.partnerOwnerId && (!isMarried(input.filingStatus) || !partner || partner.id === owner.id)) throw new Error('partnerOwnerId requires a married filing status and another existing owner')
    const fields = { filingStatus: input.filingStatus, residentState }
    const unpaired = unpairFormerPartners(input.year, partner ? [owner.id, partner.id] : [owner.id])
    const method = (estimateFor(owner.id, input.year) ?? (partner && estimateFor(partner.id, input.year)))?.profile.deductionMethod ?? 'STANDARD'
    const profile = upsertProfile(owner, input.year, { ...fields, partner }, method)
    const mirror = partner ? [upsertProfile(partner, input.year, { ...fields, partner: owner }, method)] : []
    return { setTaxProfile: { __typename: 'SetTaxProfilePayload', profile, affectedProfiles: [...mirror, ...unpaired] } }
  })),
  api.mutation('SetTaxDeductionMethod', ({ variables }) => withErrors(() => {
    const input = variables.input as SetTaxDeductionMethodInput
    const profile = setDeductionMethod(requireEstimate(input.ownerId, input.year), input.method)
    const partner = profile.partner ? estimateFor(profile.partner.id, input.year) : null
    return { setTaxDeductionMethod: { __typename: 'SetTaxDeductionMethodPayload', profile, affectedProfiles: partner ? [setDeductionMethod(partner, input.method)] : [] } }
  })),
  api.mutation('CreateTaxPayStub', ({ variables }) => withErrors(() => {
    const input = variables.input as CreateTaxPayStubInput
    const estimate = requireEstimate(input.ownerId, input.year)
    const payStub = payStubFromInput(input, estimate.profile.owner)
    estimate.payStubs.push(payStub)
    touch(estimate)
    return { createTaxPayStub: { __typename: 'CreateTaxPayStubPayload', payStub } }
  })),
  api.mutation('UpdateTaxPayStub', ({ variables }) => withErrors(() => {
    const input = variables.input as UpdateTaxPayStubInput
    const { rows, index } = findEstimateWith('payStubs', input.id)
    const payStub = { ...rows[index], ...definedFields(input), updatedAt: NOW } as TaxPayStub
    payStub.taxableWages = round2(payStub.medicareWages - Math.min(payStub.k401Deferrals, sampleRates.federal.k401DeferralLimit) - payStub.otherPreTax)
    rows[index] = payStub
    return { updateTaxPayStub: { __typename: 'UpdateTaxPayStubPayload', payStub } }
  })),
  api.mutation('DeleteTaxPayStub', ({ variables }) => withErrors(() => {
    const { estimate, rows, index } = findEstimateWith('payStubs', (variables.input as DeleteTaxPayStubInput).id)
    rows.splice(index, 1)
    touch(estimate)
    return { deleteTaxPayStub: { __typename: 'DeleteTaxPayStubPayload', success: true } }
  })),
  api.mutation('CreateTaxDividend', ({ variables }) => withErrors(() => {
    const input = variables.input as CreateTaxDividendInput
    if (input.qualified > input.gross) throw new Error('qualified must not exceed gross')
    const estimate = requireEstimate(input.ownerId, input.year)
    const dividend = dividendFromInput(input, estimate.profile.owner)
    estimate.dividends.push(dividend)
    touch(estimate)
    return { createTaxDividend: { __typename: 'CreateTaxDividendPayload', dividend } }
  })),
  api.mutation('UpdateTaxDividend', ({ variables }) => withErrors(() => {
    const input = variables.input as UpdateTaxDividendInput
    const { rows, index } = findEstimateWith('dividends', input.id)
    const dividend = { ...rows[index], ...definedFields(input), updatedAt: NOW } as TaxDividend
    if (dividend.qualified > dividend.gross) throw new Error('qualified must not exceed gross')
    dividend.nonQualified = round2(dividend.gross - dividend.qualified)
    rows[index] = dividend
    return { updateTaxDividend: { __typename: 'UpdateTaxDividendPayload', dividend } }
  })),
  api.mutation('DeleteTaxDividend', ({ variables }) => withErrors(() => {
    const { estimate, rows, index } = findEstimateWith('dividends', (variables.input as DeleteTaxDividendInput).id)
    rows.splice(index, 1)
    touch(estimate)
    return { deleteTaxDividend: { __typename: 'DeleteTaxDividendPayload', success: true } }
  })),
  api.mutation('CreateTaxItem', ({ variables }) => withErrors(() => {
    const input = variables.input as CreateTaxItemInput
    const estimate = requireEstimate(input.ownerId, input.year)
    const item: TaxItem = { __typename: 'TaxItem', id: `tax-item-${nextId++}`, owner: estimate.profile.owner, group: input.group, name: input.name, amount: input.amount, updatedAt: NOW }
    estimate.items.push(item)
    touch(estimate)
    return { createTaxItem: { __typename: 'CreateTaxItemPayload', item } }
  })),
  api.mutation('UpdateTaxItem', ({ variables }) => withErrors(() => {
    const input = variables.input as UpdateTaxItemInput
    const { rows, index } = findEstimateWith('items', input.id)
    const item = { ...rows[index], ...definedFields(input), updatedAt: NOW } as TaxItem
    rows[index] = item
    return { updateTaxItem: { __typename: 'UpdateTaxItemPayload', item } }
  })),
  api.mutation('DeleteTaxItem', ({ variables }) => withErrors(() => {
    const { estimate, rows, index } = findEstimateWith('items', (variables.input as DeleteTaxItemInput).id)
    rows.splice(index, 1)
    touch(estimate)
    return { deleteTaxItem: { __typename: 'DeleteTaxItemPayload', success: true } }
  })),
  api.mutation('CreateTaxDeduction', ({ variables }) => withErrors(() => {
    const input = variables.input as CreateTaxDeductionInput
    if (input.amount < 0) throw new Error('amounts must not be negative')
    if (input.amount > MAX_AMOUNT) throw new Error('amounts must not exceed $1,000,000,000')
    const estimate = requireEstimate(input.ownerId, input.year)
    const deduction: TaxDeduction = { __typename: 'TaxDeduction', id: `tax-deduction-${nextId++}`, owner: estimate.profile.owner, group: input.group, name: input.name, amount: input.amount, updatedAt: NOW }
    estimate.deductions.push(deduction)
    return { createTaxDeduction: { __typename: 'CreateTaxDeductionPayload', deduction } }
  })),
  api.mutation('UpdateTaxDeduction', ({ variables }) => withErrors(() => {
    const input = variables.input as UpdateTaxDeductionInput
    const found = findDeduction(input.id)
    if (!found) throw new Error(`tax deduction ${input.id} not found`)
    const deduction = { ...found.deductions[found.index], ...definedFields(input), updatedAt: NOW } as TaxDeduction
    if (deduction.amount < 0) throw new Error('amounts must not be negative')
    if (deduction.amount > MAX_AMOUNT) throw new Error('amounts must not exceed $1,000,000,000')
    found.deductions[found.index] = deduction
    return { updateTaxDeduction: { __typename: 'UpdateTaxDeductionPayload', deduction } }
  })),
  api.mutation('DeleteTaxDeduction', ({ variables }) => withErrors(() => {
    const found = findDeduction((variables.input as DeleteTaxDeductionInput).id)
    found?.deductions.splice(found.index, 1)
    return { deleteTaxDeduction: { __typename: 'DeleteTaxDeductionPayload', success: found !== null } }
  })),
]
