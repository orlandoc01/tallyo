import type { FilingStatus, ItemizedDeductionCategory, ItemizedDeductionComputation, TaxBracket, TaxComputation, TaxDeduction, TaxDeductionGroup, TaxDividend, TaxEstimate, TaxItem, TaxItemGroup, TaxPayStub, TaxRates } from '../types/graphql'
import { owners } from './fixtures'

const UPDATED_AT = '2026-10-01T00:00:00Z'
export const TAX_FIXTURE_YEAR = new Date().getFullYear()

function bracket([from, to, rate, cumulativeTax]: [number, number | null, number, number]): TaxBracket {
  return { __typename: 'TaxBracket', from, to, rate, cumulativeTax }
}

export const sampleRates: TaxRates = {
  __typename: 'TaxRates',
  year: TAX_FIXTURE_YEAR,
  filingStatus: 'SINGLE',
  federal: {
    __typename: 'FederalTaxRates',
    standardDeduction: 16100,
    socialSecurityWageBase: 184500,
    socialSecurityRate: 0.062,
    medicareRate: 0.0145,
    additionalMedicareThreshold: 200000,
    additionalMedicareRate: 0.009,
    netInvestmentIncomeThreshold: 200000,
    netInvestmentIncomeRate: 0.038,
    capitalLossDeductionCap: 3000,
    k401DeferralLimit: 24500,
    foreignTaxCreditDeMinimis: 300,
    saltDeductionCap: 40400, saltPhaseDownThreshold: 505000, saltPhaseDownRate: 0.3, saltDeductionFloor: 10000, charitableFloorRate: 0.005, medicalFloorRate: 0.075,
    incomeBrackets: [
      [0, 12400, 0.1, 0], [12400, 50400, 0.12, 1240], [50400, 105700, 0.22, 5800], [105700, 201775, 0.24, 17966],
      [201775, 256225, 0.32, 41024], [256225, 640600, 0.35, 58448], [640600, null, 0.37, 192979],
    ].map((row) => bracket(row as [number, number | null, number, number])),
    preferentialBrackets: [[0, 49450, 0, 0], [49450, 545500, 0.15, 0], [545500, null, 0.2, 74408]].map((row) => bracket(row as [number, number | null, number, number])),
  },
  state: {
    __typename: 'StateTaxRates',
    state: 'CA',
    standardDeduction: 5900,
    sdiRate: 0.013,
    personalExemptionCredit: 158,
    exemptionPhaseOutThreshold: 244857,
    exemptionPhaseOutStep: 2500,
    exemptionPhaseOutReduction: 6,
    incomeBrackets: [
      [0, 11456, 0.01, 0], [11456, 27157, 0.02, 114.56], [27157, 42861, 0.04, 428.58], [42861, 59498, 0.06, 1056.74], [59498, 75197, 0.08, 2054.96],
      [75197, 384109, 0.093, 3310.88], [384109, 460927, 0.103, 32039.7], [460927, 768213, 0.113, 39951.95], [768213, 1000000, 0.123, 74675.27], [1000000, null, 0.133, 103185.07],
    ].map((row) => bracket(row as [number, number | null, number, number])),
    note: 'Top row includes the 1% Mental Health Services surcharge',
  },
}

// ponytail: the stub varies only the status-keyed constants; bracket tables stay the single-filer rows. The server owns the real tables.
interface StatusConstants {
  standardDeduction: number
  stateStandardDeduction: number
  threshold: number
  capitalLossDeductionCap: number
  foreignTaxCreditDeMinimis: number
  personalExemptionCredit: number
  exemptionPhaseOutThreshold: number
  exemptionPhaseOutReduction: number
  saltDeductionCap: number
  saltPhaseDownThreshold: number
  saltPhaseDownRate: number
  saltDeductionFloor: number
}

const STATUS_CONSTANTS: Record<FilingStatus, StatusConstants> = {
  SINGLE: { standardDeduction: 16100, stateStandardDeduction: 5900, threshold: 200000, capitalLossDeductionCap: 3000, foreignTaxCreditDeMinimis: 300, personalExemptionCredit: 158, exemptionPhaseOutThreshold: 244857, exemptionPhaseOutReduction: 6, saltDeductionCap: 40400, saltPhaseDownThreshold: 505000, saltPhaseDownRate: 0.3, saltDeductionFloor: 10000 },
  MARRIED_FILING_JOINTLY: { standardDeduction: 32200, stateStandardDeduction: 11800, threshold: 250000, capitalLossDeductionCap: 3000, foreignTaxCreditDeMinimis: 600, personalExemptionCredit: 316, exemptionPhaseOutThreshold: 489719, exemptionPhaseOutReduction: 12, saltDeductionCap: 40400, saltPhaseDownThreshold: 505000, saltPhaseDownRate: 0.3, saltDeductionFloor: 10000 },
  MARRIED_FILING_SEPARATELY: { standardDeduction: 16100, stateStandardDeduction: 5900, threshold: 125000, capitalLossDeductionCap: 1500, foreignTaxCreditDeMinimis: 300, personalExemptionCredit: 158, exemptionPhaseOutThreshold: 244857, exemptionPhaseOutReduction: 6, saltDeductionCap: 20200, saltPhaseDownThreshold: 252500, saltPhaseDownRate: 0.15, saltDeductionFloor: 5000 },
  HEAD_OF_HOUSEHOLD: { standardDeduction: 24150, stateStandardDeduction: 11800, threshold: 200000, capitalLossDeductionCap: 3000, foreignTaxCreditDeMinimis: 300, personalExemptionCredit: 158, exemptionPhaseOutThreshold: 367291, exemptionPhaseOutReduction: 6, saltDeductionCap: 40400, saltPhaseDownThreshold: 505000, saltPhaseDownRate: 0.3, saltDeductionFloor: 10000 },
}

export function ratesFor(filingStatus: FilingStatus): TaxRates {
  const { standardDeduction, stateStandardDeduction, threshold, capitalLossDeductionCap, foreignTaxCreditDeMinimis, personalExemptionCredit, exemptionPhaseOutThreshold, exemptionPhaseOutReduction, saltDeductionCap, saltPhaseDownThreshold, saltPhaseDownRate, saltDeductionFloor } = STATUS_CONSTANTS[filingStatus]
  return {
    ...sampleRates,
    filingStatus,
    federal: { ...sampleRates.federal, standardDeduction, additionalMedicareThreshold: threshold, netInvestmentIncomeThreshold: threshold, capitalLossDeductionCap, foreignTaxCreditDeMinimis, saltDeductionCap, saltPhaseDownThreshold, saltPhaseDownRate, saltDeductionFloor },
    state: { ...sampleRates.state, standardDeduction: stateStandardDeduction, personalExemptionCredit, exemptionPhaseOutThreshold, exemptionPhaseOutReduction },
  }
}

function payStub(id: string, employer: string, values: Omit<TaxPayStub, '__typename' | 'id' | 'owner' | 'employer' | 'updatedAt'>): TaxPayStub {
  return { __typename: 'TaxPayStub', id, owner: owners[0], employer, updatedAt: UPDATED_AT, ...values }
}

function dividend(id: string, fund: string, institution: string, gross: number, qualified: number, usGovernment: number, foreignTaxPaid = 0): TaxDividend {
  return { __typename: 'TaxDividend', id, owner: owners[0], fund, institution, gross, qualified, nonQualified: round2(gross - qualified), usGovernment, foreignTaxPaid, updatedAt: UPDATED_AT }
}

function item(id: string, group: TaxItemGroup, name: string, amount: number): TaxItem {
  return { __typename: 'TaxItem', id, owner: owners[0], group, name, amount, updatedAt: UPDATED_AT }
}

function deduction(id: string, group: TaxDeductionGroup, name: string, amount: number): TaxDeduction {
  return { __typename: 'TaxDeduction', id, owner: owners[0], group, name, amount, updatedAt: UPDATED_AT }
}

export function round2(value: number) {
  return Math.round(value * 100) / 100
}

function itemizedCategory(group: TaxDeductionGroup, entered = 0, limitAdjustment = 0): ItemizedDeductionCategory {
  return { __typename: 'ItemizedDeductionCategory', group, entered, limitAdjustment, allowed: round2(entered + limitAdjustment) }
}

const emptyItemized: ItemizedDeductionComputation = {
  __typename: 'ItemizedDeductionComputation',
  stateWithheld: 0,
  stateDisabilityInsurance: 0,
  stateEstimatedPayments: 0,
  categories: (['STATE_LOCAL_TAX', 'MORTGAGE_INTEREST', 'CHARITABLE_GIFT', 'MEDICAL_EXPENSE', 'OTHER'] as const).map((group) => itemizedCategory(group)),
  saltCap: 0,
  total: 0,
}

// Consistent with the sample pay stubs, deductions and AGI below: charity loses 0.5% of 178,100.
const sampleItemized: ItemizedDeductionComputation = {
  __typename: 'ItemizedDeductionComputation',
  stateWithheld: 12000,
  stateDisabilityInsurance: 2340,
  stateEstimatedPayments: 0,
  categories: [
    itemizedCategory('STATE_LOCAL_TAX', 20340),
    itemizedCategory('MORTGAGE_INTEREST', 11000),
    itemizedCategory('CHARITABLE_GIFT', 1200, -890.5),
    itemizedCategory('MEDICAL_EXPENSE'),
    itemizedCategory('OTHER'),
  ],
  saltCap: 40400,
  total: 31649.5,
}

const sampleComputation: TaxComputation = {
  __typename: 'TaxComputation',
  income: {
    __typename: 'TaxIncomeComputation',
    medicareWages: 180000, k401Deferrals: 15000, otherPreTax: 0, hsaContributions: 0, otherWages: 0, taxableWages: 165000,
    interest: 100, grossDividends: 16000, qualifiedDividends: 7800, nonQualifiedDividends: 8200, usGovernmentDividends: 6000, foreignTaxPaid: 300, foreignSourceDividends: 4000,
    shortTermCapitalGain: -8000, longTermCapitalGain: 500, netCapitalGain: -7500, ordinaryShortTermGain: 0, preferentialLongTermGain: 0, capitalLossDeduction: -3000,
    federalAgi: 178100, stateAgi: 172100, netInvestmentIncome: 13100, preferentialIncome: 7800, grossIncome: 196100,
  },
  federal: {
    __typename: 'FederalTaxComputation',
    agi: 178100, standardDeduction: 16100, deductionMethod: 'STANDARD', deduction: 16100, itemized: sampleItemized, taxableIncome: 162000, ordinaryTaxableIncome: 154200, preferentialTaxableIncome: 7800,
    ordinaryIncomeTax: 29606, preferentialTax: 1170, foreignTaxCredit: 300, foreignTaxCreditLimit: 300, netInvestmentIncomeTax: 0, totalIncomeTax: 30476,
    marginalRate: 0.24, preferentialMarginalRate: 0.15, effectiveRate: 0.1711, withheld: 33000, estimatedPayments: 0, owed: -2524,
    safeHarborLiability: 27428.4, safeHarborShortfall: 0,
  },
  payroll: {
    __typename: 'PayrollTaxComputation',
    medicareWages: 180000, medicareTax: 2610, additionalMedicareTax: 0, socialSecurityTax: 11160, totalLiability: 13770,
    socialSecurityWithheld: 11160, medicareWithheld: 2610, totalWithheld: 13770, owed: 0,
  },
  state: {
    __typename: 'StateTaxComputation',
    state: 'CA', agi: 172100, standardDeduction: 5900, taxableIncome: 166200, bracketTax: 11774.16, exemptionCredit: 158, incomeTax: 11616.16, marginalRate: 0.093,
    withheld: 12000, estimatedPayments: 0, owed: -383.84, sdiWithheld: 2340,
  },
  totals: { __typename: 'TaxTotals', totalTaxes: 58202.16, totalOwed: -2907.84, effectiveRateOfGrossIncome: 0.2968 },
}

export function emptyComputation(state: string): TaxComputation {
  const zero = <T extends object>(typename: string, template: T): T => Object.fromEntries(Object.keys(template).map((key) => [key, key === '__typename' ? typename : key === 'state' ? state : 0])) as T
  return {
    __typename: 'TaxComputation',
    income: zero('TaxIncomeComputation', sampleComputation.income),
    federal: { ...zero('FederalTaxComputation', sampleComputation.federal), deductionMethod: 'STANDARD', itemized: structuredClone(emptyItemized) },
    payroll: zero('PayrollTaxComputation', sampleComputation.payroll),
    state: zero('StateTaxComputation', sampleComputation.state),
    totals: zero('TaxTotals', sampleComputation.totals),
  }
}

export function isSupportedProfile(year: number, residentState: string) {
  return year === TAX_FIXTURE_YEAR && residentState === 'CA'
}

export function sampleEstimate(): TaxEstimate {
  return {
    __typename: 'TaxEstimate',
    profile: { __typename: 'TaxProfile', id: 'tax-profile-1', owner: owners[0], year: TAX_FIXTURE_YEAR, filingStatus: 'SINGLE', residentState: 'CA', partner: null, deductionMethod: 'STANDARD', updatedAt: UPDATED_AT },
    payStubs: [
      payStub('tax-stub-1', 'Acme Corp', { medicareWages: 120000, taxableWages: 120000, k401Deferrals: 0, otherPreTax: 0, hsaContributions: 0, socialSecurityWages: 120000, federalWithheld: 24000, socialSecurityWithheld: 7440, medicareWithheld: 1740, stateWithheld: 9000, sdiWithheld: 1560 }),
      payStub('tax-stub-2', 'Globex', { medicareWages: 60000, taxableWages: 45000, k401Deferrals: 15000, otherPreTax: 0, hsaContributions: 0, socialSecurityWages: 60000, federalWithheld: 9000, socialSecurityWithheld: 3720, medicareWithheld: 870, stateWithheld: 3000, sdiWithheld: 780 }),
    ],
    dividends: [
      dividend('tax-div-1', 'Treasury Index', 'Bank One', 3000, 0, 3000),
      dividend('tax-div-2', 'Treasury Index', 'Broker Two', 2000, 0, 2000),
      dividend('tax-div-3', 'Total Market Index', 'Broker Two', 6000, 5400, 0),
      dividend('tax-div-4', 'International Index', 'Broker Two', 4000, 2400, 0, 300),
      dividend('tax-div-5', 'Short Treasury', 'Bank Three', 1000, 0, 1000),
    ],
    deductions: [
      deduction('tax-deduction-1', 'STATE_LOCAL_TAX', 'County property tax', 6000),
      deduction('tax-deduction-2', 'MORTGAGE_INTEREST', 'Home loan interest', 11000),
      deduction('tax-deduction-3', 'CHARITABLE_GIFT', 'Food bank', 1200),
    ],
    items: [
      item('tax-item-1', 'INTEREST', 'Exchange', 100),
      item('tax-item-2', 'SHORT_TERM_CAPITAL_GAIN', 'Exchange', -8000),
      item('tax-item-3', 'LONG_TERM_CAPITAL_GAIN', 'Exchange', 500),
    ],
    supported: true,
    hasSourceData: true,
    rates: structuredClone(sampleRates),
    computation: structuredClone(sampleComputation),
  }
}

export const taxEstimates = new Map<string, TaxEstimate>()

export function taxEstimateKey(ownerId: string, year: number) {
  return `${ownerId}:${year}`
}

export function resetTaxFixtures() {
  taxEstimates.clear()
  taxEstimates.set(taxEstimateKey(owners[0].id, TAX_FIXTURE_YEAR), sampleEstimate())
}

resetTaxFixtures()
