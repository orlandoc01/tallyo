import { beforeEach, describe, expect, it } from 'vitest'
import type { DeductionMethod, FilingStatus } from '../types/graphql'
import { owners } from './fixtures'
import { ratesFor, resetTaxFixtures, TAX_FIXTURE_YEAR, taxEstimateKey, taxEstimates } from './taxFixtures'

const YEAR = TAX_FIXTURE_YEAR
const [alex, sam] = owners

async function mutate(name: string, field: string, selection: string, input: Record<string, unknown>) {
  const response = await fetch(new URL('/query', location.href), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ query: `mutation ${name}($input: ${name}Input!) { ${field}(input: $input) { ${selection} } }`, variables: { input } }),
  })
  return await response.json() as { data?: Record<string, { profile: { id: string }; affectedProfiles: Array<{ id: string }>; deduction: { id: string } }>; errors?: Array<{ message: string }> }
}

function setMethod(ownerId: string, method: DeductionMethod) {
  return mutate('SetTaxDeductionMethod', 'setTaxDeductionMethod', 'profile { id } affectedProfiles { id }', { ownerId, year: YEAR, method })
}

function setProfile(ownerId: string, filingStatus: FilingStatus, partnerOwnerId: string | null = null) {
  return mutate('SetTaxProfile', 'setTaxProfile', 'profile { id } affectedProfiles { id }', { ownerId, year: YEAR, filingStatus, residentState: 'CA', partnerOwnerId })
}

function estimateOf(ownerId: string) {
  return taxEstimates.get(taxEstimateKey(ownerId, YEAR))!
}

function methodOf(ownerId: string) {
  const { profile, computation } = estimateOf(ownerId)
  expect(computation!.federal.deductionMethod).toBe(profile.deductionMethod)
  return profile.deductionMethod
}

beforeEach(resetTaxFixtures)

describe('SetTaxDeductionMethod stub', () => {
  it('switches the profile and which stored figure the deduction reports, without recomputing tax', async () => {
    const before = structuredClone(estimateOf(alex.id).computation!.federal)
    const result = await setMethod(alex.id, 'ITEMIZED')
    expect(result.data!.setTaxDeductionMethod).toMatchObject({ profile: { id: 'tax-profile-1' }, affectedProfiles: [] })
    expect(methodOf(alex.id)).toBe('ITEMIZED')
    expect(estimateOf(alex.id).computation!.federal).toEqual({ ...before, deductionMethod: 'ITEMIZED', deduction: before.itemized.total })
    await setMethod(alex.id, 'STANDARD')
    expect(estimateOf(alex.id).computation!.federal).toEqual(before)
  })

  it('errors when the owner has no profile for the year', async () => {
    const result = await setMethod(sam.id, 'ITEMIZED')
    expect(result.errors).toEqual([{ message: 'set up a tax profile first' }])
  })

  it('sets the partner too and returns the partner profile', async () => {
    await setProfile(alex.id, 'MARRIED_FILING_JOINTLY', sam.id)
    const result = await setMethod(sam.id, 'ITEMIZED')
    expect(result.data!.setTaxDeductionMethod.affectedProfiles).toMatchObject([{ id: 'tax-profile-1', deductionMethod: 'ITEMIZED' }])
    expect([methodOf(alex.id), methodOf(sam.id)]).toEqual(['ITEMIZED', 'ITEMIZED'])
  })
})

describe('SetTaxProfile stub and the deduction method', () => {
  it('keeps the method of an existing profile and gives it to a new mirror', async () => {
    await setMethod(alex.id, 'ITEMIZED')
    await setProfile(alex.id, 'MARRIED_FILING_SEPARATELY', sam.id)
    expect([methodOf(alex.id), methodOf(sam.id)]).toEqual(['ITEMIZED', 'ITEMIZED'])
  })

  it('gives a created profile its existing partner method', async () => {
    await setMethod(alex.id, 'ITEMIZED')
    await setProfile(sam.id, 'MARRIED_FILING_JOINTLY', alex.id)
    expect([methodOf(alex.id), methodOf(sam.id)]).toEqual(['ITEMIZED', 'ITEMIZED'])
  })

  it('gives a re-pointed mirror the method of the profile being set, and leaves it alone on un-pairing', async () => {
    await setProfile(sam.id, 'SINGLE')
    await setMethod(sam.id, 'ITEMIZED')
    await setProfile(alex.id, 'MARRIED_FILING_JOINTLY', sam.id)
    expect([methodOf(alex.id), methodOf(sam.id)]).toEqual(['STANDARD', 'STANDARD'])
    await setMethod(alex.id, 'ITEMIZED')
    await setProfile(alex.id, 'SINGLE')
    expect([methodOf(alex.id), methodOf(sam.id)]).toEqual(['ITEMIZED', 'ITEMIZED'])
  })
})

describe('tax deduction stubs', () => {
  const deduction = 'deduction { id group name amount }'

  it('creates, updates and deletes a line without touching hasSourceData or the computation', async () => {
    const before = structuredClone(estimateOf(alex.id).computation)
    const created = await mutate('CreateTaxDeduction', 'createTaxDeduction', deduction, { ownerId: alex.id, year: YEAR, group: 'MEDICAL_EXPENSE', name: 'Dentist', amount: 420 })
    const { id } = created.data!.createTaxDeduction.deduction
    expect(estimateOf(alex.id).deductions.at(-1)).toMatchObject({ id, owner: alex, group: 'MEDICAL_EXPENSE', name: 'Dentist', amount: 420 })
    await mutate('UpdateTaxDeduction', 'updateTaxDeduction', deduction, { id, group: 'OTHER' })
    expect(estimateOf(alex.id).deductions.at(-1)).toMatchObject({ id, group: 'OTHER', name: 'Dentist', amount: 420 })
    await mutate('DeleteTaxDeduction', 'deleteTaxDeduction', 'success', { id })
    expect(estimateOf(alex.id).deductions.map((line) => line.id)).toEqual(['tax-deduction-1', 'tax-deduction-2', 'tax-deduction-3'])
    expect(estimateOf(alex.id).computation).toEqual(before)
  })

  it('does not count deductions as source data', async () => {
    await setProfile(sam.id, 'SINGLE')
    await mutate('CreateTaxDeduction', 'createTaxDeduction', deduction, { ownerId: sam.id, year: YEAR, group: 'CHARITABLE_GIFT', name: 'Animal shelter', amount: 300 })
    expect(estimateOf(sam.id)).toMatchObject({ hasSourceData: false, deductions: [{ name: 'Animal shelter' }] })
  })

  it('rejects a negative amount and a line without a profile', async () => {
    expect((await mutate('CreateTaxDeduction', 'createTaxDeduction', deduction, { ownerId: alex.id, year: YEAR, group: 'OTHER', name: 'Fee', amount: -1 })).errors).toEqual([{ message: 'amounts must not be negative' }])
    expect((await mutate('UpdateTaxDeduction', 'updateTaxDeduction', deduction, { id: 'tax-deduction-1', amount: -1 })).errors).toEqual([{ message: 'amounts must not be negative' }])
    expect((await mutate('CreateTaxDeduction', 'createTaxDeduction', deduction, { ownerId: sam.id, year: YEAR, group: 'OTHER', name: 'Fee', amount: 1 })).errors).toEqual([{ message: 'set up a tax profile first' }])
    expect(estimateOf(alex.id).deductions).toHaveLength(3)
  })

  it('rejects an amount over the upper bound', async () => {
    const message = 'amounts must not exceed $1,000,000,000'
    expect((await mutate('CreateTaxDeduction', 'createTaxDeduction', deduction, { ownerId: alex.id, year: YEAR, group: 'OTHER', name: 'Fee', amount: 1_000_000_000.01 })).errors).toEqual([{ message }])
    expect((await mutate('UpdateTaxDeduction', 'updateTaxDeduction', deduction, { id: 'tax-deduction-1', amount: 1_000_000_000.01 })).errors).toEqual([{ message }])
    expect(estimateOf(alex.id).deductions.map((line) => line.amount)).toEqual([6000, 11000, 1200])
  })

  it('reports an unknown id as an error on update and as success false on delete', async () => {
    expect((await mutate('UpdateTaxDeduction', 'updateTaxDeduction', deduction, { id: 'tax-deduction-404', amount: 1 })).errors).toEqual([{ message: 'tax deduction tax-deduction-404 not found' }])
    const deleted = await mutate('DeleteTaxDeduction', 'deleteTaxDeduction', 'success', { id: 'tax-deduction-404' })
    expect(deleted.errors).toBeUndefined()
    expect(deleted.data).toMatchObject({ deleteTaxDeduction: { success: false } })
    expect(estimateOf(alex.id).deductions).toHaveLength(3)
  })
})

describe('ratesFor', () => {
  it('halves the SALT figures and the phase-down rate for married filing separately only', () => {
    expect(ratesFor('MARRIED_FILING_SEPARATELY').federal).toMatchObject({ saltDeductionCap: 20200, saltPhaseDownThreshold: 252500, saltPhaseDownRate: 0.15, saltDeductionFloor: 5000 })
    for (const status of ['SINGLE', 'MARRIED_FILING_JOINTLY', 'HEAD_OF_HOUSEHOLD'] as const) {
      expect(ratesFor(status).federal).toMatchObject({ saltDeductionCap: 40400, saltPhaseDownThreshold: 505000, saltPhaseDownRate: 0.3, saltDeductionFloor: 10000 })
    }
  })
})
