import type { MutationResult } from '../../hooks/useSaveAction'
import type { DeductionMethod, TaxBracket, TaxComputation, TaxRates } from '../../types/graphql'
import { formatCurrency } from '../../utils/currency'
import { FILING_STATUS_SHORT_LABELS, money, owedCell, percent, wholeDollars, type LedgerCell } from './taxFormat'

export type MutationPromise = Promise<MutationResult>

export const TAX_CARD_GRID = 'grid grid-cols-[repeat(auto-fit,minmax(360px,1fr))] gap-3'

export interface SelectChoice {
  label: string
  value: string
}

interface InlineFieldBase {
  key: string
  label: string
  /** Header of the numeric column the input sits under; unknown or absent columns render in a labelled detail row. */
  column?: string
  placeholder?: string
  optional?: boolean
}

/** A select starts on its first option; the chosen option's value arrives in `InlineFormValues.text`. */
export type InlineField = (InlineFieldBase & { kind: 'text' }) | (InlineFieldBase & { kind: 'amount'; min?: number }) | (InlineFieldBase & { kind: 'select'; options: SelectChoice[] })

export interface InlineFormValues {
  text: Record<string, string>
  amount: Record<string, number>
}

export interface InlineFormSpec {
  fields: InlineField[]
  hint: string
  onSubmit: (values: InlineFormValues) => MutationPromise
}

export interface InlineEditChanges {
  label?: string
  select?: string
  cells: Array<number | undefined>
}

export interface InlineEditSpec {
  /** Present when the row's label is editable. */
  label?: string
  select?: { label: string; value: string; options: SelectChoice[] }
  /** Plain-number prefill per column; null leaves that cell as text. */
  cells: Array<string | null>
  /** Receives only the fields changed to a valid value; returns null when nothing needs saving. */
  onCommit: (changes: InlineEditChanges) => MutationPromise | null
}

export interface LedgerLineRow {
  kind: 'line'
  key: string
  label: string
  cells: Array<LedgerCell | null>
  total?: boolean
  indent?: boolean
  tag?: 'manual'
  owner?: string
  chip?: string
  note?: string
  muted?: boolean
  onRemove?: () => MutationPromise
  edit?: InlineEditSpec
}

interface LedgerHeadingRow {
  kind: 'heading'
  key: string
  label: string
}

export interface LedgerGroupRow {
  kind: 'group'
  key: string
  label: string
  total: LedgerCell
  children: LedgerLineRow[]
  add?: InlineFormSpec
}

interface LedgerAddRow {
  kind: 'add'
  key: string
  label: string
  form: InlineFormSpec
}

export interface LedgerDeductionRow {
  kind: 'deduction'
  key: string
  label: string
  method: DeductionMethod
  value: string
  hint?: { text: string; tone: 'neutral' | 'muted' | 'warning' }
  /** Absent for a read-only session, which gets no switch. */
  onMethodChange?: (method: DeductionMethod) => MutationPromise
  children: LedgerLineRow[]
  add?: InlineFormSpec
}

export type LedgerRow = LedgerLineRow | LedgerHeadingRow | LedgerGroupRow | LedgerAddRow | LedgerDeductionRow

type StaticLineRow = LedgerLineRow & { edit?: undefined }

/** Rows without inline edits; a ledger showing these needs no edit wiring. */
export type StaticLedgerRow = StaticLineRow | LedgerHeadingRow | LedgerAddRow | (LedgerGroupRow & { children: StaticLineRow[] })

export const LEDGER_TEMPLATES = {
  single: 'minmax(240px,1fr) minmax(100px,140px) 0px',
  payStub: 'minmax(200px,1fr) minmax(100px,140px) 0px',
  income: 'minmax(240px,1fr) minmax(100px,130px) minmax(100px,130px) 0px',
  settlement: 'minmax(120px,1.3fr) minmax(80px,100px) minmax(80px,100px) minmax(90px,110px) 0px',
  payroll: 'minmax(200px,1fr) minmax(100px,120px) minmax(100px,120px) minmax(100px,120px) 0px',
  dividends: 'minmax(200px,1fr) minmax(90px,110px) minmax(90px,110px) minmax(90px,110px) minmax(80px,100px) 0px',
  brackets: 'minmax(0,1fr) 90px 60px 100px 0px',
  constants: 'minmax(0,1fr) minmax(100px,140px) 0px',
} as const

export interface TaxRowContext {
  computation: TaxComputation
  rates: TaxRates
  code: string
}

function line(key: string, label: string, cells: Array<LedgerCell | null>, extra: Pick<LedgerLineRow, 'total' | 'tag'> = {}): StaticLineRow {
  return { kind: 'line', key, label, cells, ...extra }
}

function preferentialRatesLabel(rates: TaxRates) {
  return rates.federal.preferentialBrackets.map((bracket, index, all) => index === all.length - 1 ? percent(bracket.rate) : String(Math.round(bracket.rate * 100))).join(' / ')
}

function heading(key: string, label: string): LedgerHeadingRow {
  return { kind: 'heading', key, label }
}

export function settlementRows({ computation, code }: TaxRowContext): StaticLedgerRow[] {
  const { federal, payroll, state, totals } = computation
  const paidTotal = federal.withheld + federal.estimatedPayments + payroll.totalWithheld + state.withheld + state.estimatedPayments + state.sdiWithheld
  const safeHarborPaid = federal.withheld + federal.estimatedPayments
  return [
    line('federal', 'Federal income tax', [money(federal.totalIncomeTax), money(federal.withheld + federal.estimatedPayments), owedCell(federal.owed)]),
    line('payroll', 'Federal payroll (Medicare + Social Security)', [money(payroll.totalLiability), money(payroll.totalWithheld), owedCell(payroll.owed)]),
    line('state', `${code} income tax`, [money(state.incomeTax), money(state.withheld + state.estimatedPayments), owedCell(state.owed)]),
    line('sdi', `${code} SDI`, [money(state.sdiWithheld), money(state.sdiWithheld), owedCell(0)]),
    line('total', 'Total', [money(totals.totalTaxes), money(paidTotal), owedCell(totals.totalOwed)], { total: true }),
    heading('safe-harbor', 'Federal safe harbor'),
    line('safe-harbor-90', '90% of income tax', [money(federal.safeHarborLiability), money(safeHarborPaid), federal.safeHarborShortfall > 0 ? { value: formatCurrency(federal.safeHarborShortfall), tone: 'negative' } : { value: 'On track', tone: 'positive' }]),
  ]
}

export function incomeRows({ computation, code }: TaxRowContext): StaticLedgerRow[] {
  const { income } = computation
  const both = (amount: number) => [money(amount), money(amount)]
  const federalOnly = (amount: number) => [money(amount), null]
  return [
    heading('wages', 'Wages'),
    line('medicare-wages', 'Medicare wages (Box 5)', both(income.medicareWages)),
    line('k401', '401(k) elective deferrals (Box 12D)', both(-income.k401Deferrals)),
    line('other-pre-tax', 'Other pre-tax (§125 / HSA)', both(-income.otherPreTax)),
    line('other-wages', 'Other wages / adjustments', both(income.otherWages)),
    line('taxable-wages', 'Taxable wages (Box 1 / Box 16)', both(income.taxableWages), { total: true }),
    heading('investment', 'Investment income'),
    line('interest', 'Interest', both(income.interest)),
    line('qualified', 'Qualified dividends', both(income.qualifiedDividends)),
    line('non-qualified', 'Non-qualified dividends', both(income.nonQualifiedDividends)),
    line('us-govt', `${code}-exempt dividends (US govt obligations)`, [null, money(-income.usGovernmentDividends)]),
    line('foreign-tax', 'Foreign tax paid (Box 7)', federalOnly(income.foreignTaxPaid)),
    heading('capital-gains', 'Capital gains'),
    line('stcg', 'Short-term capital gain / (loss)', federalOnly(income.shortTermCapitalGain)),
    line('ltcg', 'Long-term capital gain / (loss)', federalOnly(income.longTermCapitalGain)),
    line('net-gain', 'Net capital gain / (loss)', federalOnly(income.netCapitalGain), { total: true }),
    line('ordinary-stcg', 'Ordinary STCG (after LTCG-loss offset)', federalOnly(income.ordinaryShortTermGain)),
    line('preferential-ltcg', 'Preferential LTCG (after STCG-loss offset)', federalOnly(income.preferentialLongTermGain)),
    line('cap-loss', 'Capital loss deduction', federalOnly(income.capitalLossDeduction)),
    heading('totals', 'Totals'),
    line('hsa-add-back', `${code} HSA add-back`, [null, money(income.hsaContributions)]),
    line('agi', 'AGI', [money(income.federalAgi), money(income.stateAgi)], { total: true }),
    line('nii', 'Net investment income (for NIIT)', federalOnly(income.netInvestmentIncome)),
    line('preferential', 'Preferential income (QD + LTCG)', federalOnly(income.preferentialIncome)),
  ]
}

export function federalRows({ computation, rates }: TaxRowContext, deduction: LedgerDeductionRow): LedgerRow[] {
  const { federal, income } = computation
  return [
    line('agi', 'AGI', [money(federal.agi)]),
    deduction,
    line('taxable', 'Taxable income', [money(federal.taxableIncome)], { total: true }),
    line('preferential', 'Preferential income (QD + LTCG)', [money(income.preferentialIncome)]),
    line('ordinary-taxable', 'Ordinary taxable income', [money(federal.ordinaryTaxableIncome)]),
    line('preferential-taxable', 'Preferential taxable income', [money(federal.preferentialTaxableIncome)]),
    line('ordinary-tax', 'Ordinary income tax', [money(federal.ordinaryIncomeTax)]),
    line('preferential-tax', `Preferential tax (${preferentialRatesLabel(rates)} stacked on ordinary)`, [money(federal.preferentialTax)]),
    line('ftc', 'Foreign tax credit', [money(-federal.foreignTaxCredit)]),
    line('niit', 'Net investment income tax', [money(federal.netInvestmentIncomeTax)]),
    line('total', 'Total federal income tax', [money(federal.totalIncomeTax)], { total: true }),
    line('withheld', 'Federal income tax withheld', [money(federal.withheld)]),
    line('estimated', 'Estimated payments made', [money(federal.estimatedPayments)]),
    line('owed', 'Income tax owed / (refund)', [owedCell(federal.owed)], { total: true }),
  ]
}

export function payrollRows({ computation, rates }: TaxRowContext): StaticLedgerRow[] {
  const { payroll } = computation
  const { medicareRate, additionalMedicareRate, socialSecurityRate } = rates.federal
  return [
    line('medicare-wages', 'Medicare wages (Box 5)', [money(payroll.medicareWages), null, null]),
    line('medicare', `Medicare ${percent(medicareRate)}`, [money(payroll.medicareTax), money(payroll.medicareWithheld), owedCell(payroll.medicareTax - payroll.medicareWithheld)]),
    line('additional-medicare', `Additional Medicare ${percent(additionalMedicareRate)} over threshold`, [money(payroll.additionalMedicareTax), money(0), owedCell(payroll.additionalMedicareTax)]),
    line('social-security', `Social Security ${percent(socialSecurityRate)} to wage base`, [money(payroll.socialSecurityTax), money(payroll.socialSecurityWithheld), owedCell(payroll.socialSecurityTax - payroll.socialSecurityWithheld)]),
    line('net', 'Payroll net owed / (excess withheld)', [null, null, owedCell(payroll.owed)], { total: true }),
  ]
}

export function stateRows({ computation, code }: TaxRowContext): StaticLedgerRow[] {
  const { state } = computation
  return [
    line('agi', `${code} AGI`, [money(state.agi)]),
    line('std', 'Standard deduction', [money(-state.standardDeduction)]),
    line('taxable', 'Taxable income', [money(state.taxableIncome)], { total: true }),
    line('bracket-tax', 'Tax from brackets', [money(state.bracketTax)]),
    line('exemption-credit', 'Personal exemption credit', [money(-state.exemptionCredit)]),
    line('income-tax', 'Income tax', [money(state.incomeTax)], { total: true }),
    line('withheld', `${code} income tax withheld`, [money(state.withheld)]),
    line('estimated', 'Estimated payments made', [money(state.estimatedPayments)]),
    line('owed', `${code} owed / (refund)`, [owedCell(state.owed)], { total: true }),
    heading('other', 'Other'),
    line('sdi', `${code} SDI withheld`, [money(state.sdiWithheld)]),
  ]
}

function constant(key: string, label: string, value: string): StaticLineRow {
  return line(key, label, [{ value, tone: 'accent' }], { tag: 'manual' })
}

export function federalConstantRows({ federal, filingStatus }: TaxRates): StaticLedgerRow[] {
  const status = FILING_STATUS_SHORT_LABELS[filingStatus]
  return [
    constant('std', `Standard deduction (${status})`, wholeDollars(federal.standardDeduction)),
    constant('ss-base', 'Social Security wage base', wholeDollars(federal.socialSecurityWageBase)),
    constant('ss-rate', 'Social Security rate', percent(federal.socialSecurityRate)),
    constant('medicare-rate', 'Medicare rate', percent(federal.medicareRate)),
    constant('add-medicare-threshold', `Additional Medicare threshold (${status})`, wholeDollars(federal.additionalMedicareThreshold)),
    constant('add-medicare-rate', 'Additional Medicare rate', percent(federal.additionalMedicareRate)),
    constant('niit-threshold', `NIIT threshold (${status})`, wholeDollars(federal.netInvestmentIncomeThreshold)),
    constant('niit-rate', 'NIIT rate', percent(federal.netInvestmentIncomeRate)),
    constant('cap-loss', 'Capital loss deduction cap', wholeDollars(federal.capitalLossDeductionCap)),
    constant('k401', '401(k) elective deferral limit', wholeDollars(federal.k401DeferralLimit)),
    constant('ftc-de-minimis', `Foreign tax credit de minimis (${status})`, wholeDollars(federal.foreignTaxCreditDeMinimis)),
    constant('salt-cap', `SALT deduction cap (${status})`, wholeDollars(federal.saltDeductionCap)),
    constant('salt-threshold', `SALT phase-down threshold (${status})`, wholeDollars(federal.saltPhaseDownThreshold)),
    constant('salt-rate', `SALT phase-down rate (${status})`, percent(federal.saltPhaseDownRate)),
    constant('salt-floor', `SALT deduction floor (${status})`, wholeDollars(federal.saltDeductionFloor)),
    constant('charitable-floor', 'Charitable gift floor', `${percent(federal.charitableFloorRate)} of AGI`),
    constant('medical-floor', 'Medical expense floor', `${percent(federal.medicalFloorRate)} of AGI`),
  ]
}

export function stateConstantRows({ filingStatus, state }: TaxRates): StaticLedgerRow[] {
  const status = FILING_STATUS_SHORT_LABELS[filingStatus]
  return [
    constant('std', `Standard deduction (${status})`, wholeDollars(state.standardDeduction)),
    constant('sdi-rate', 'SDI rate', percent(state.sdiRate)),
    constant('exemption-credit', `Personal exemption credit (${status})`, wholeDollars(state.personalExemptionCredit)),
    constant('exemption-threshold', `Exemption phase-out threshold (${status})`, wholeDollars(state.exemptionPhaseOutThreshold)),
    constant('exemption-step', 'Exemption phase-out step', wholeDollars(state.exemptionPhaseOutStep)),
    constant('exemption-reduction', 'Exemption credit lost per step', wholeDollars(state.exemptionPhaseOutReduction)),
  ]
}

export function bracketRows(brackets: TaxBracket[]): StaticLedgerRow[] {
  return brackets.map((bracket, index) => line(`bracket-${index}`, wholeDollars(bracket.from), [
    { value: bracket.to === null || bracket.to === undefined ? 'and up' : wholeDollars(bracket.to) },
    { value: percent(bracket.rate) },
    { value: wholeDollars(bracket.cumulativeTax) },
  ]))
}
