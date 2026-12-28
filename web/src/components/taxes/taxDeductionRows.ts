import type { FederalTaxComputation, FederalTaxRates, TaxDeduction, TaxDeductionGroup } from '../../types/graphql'
import { DEDUCTION_CHIPS, DEDUCTION_FALLBACK_NAMES, DEDUCTION_GROUPS, DEDUCTION_LABELS } from './itemizedCategories'
import { money, percent, wholeDollars } from './taxFormat'
import type { InlineFormSpec, LedgerDeductionRow, LedgerLineRow, SelectChoice } from './taxLedgerRows'
import { nonNegative, plainNumber, type TaxSourceContext } from './taxSourceRows'

export interface DeductionSource {
  federal: FederalTaxComputation
  rates: FederalTaxRates
  deductions: TaxDeduction[]
}

const GROUP_CHOICES: SelectChoice[] = DEDUCTION_GROUPS.map((group) => ({ label: DEDUCTION_LABELS[group], value: group }))

function groupOf(value: string | undefined) {
  return DEDUCTION_GROUPS.find((group) => group === value)
}

function deductionHint({ deductionMethod, itemized, standardDeduction }: FederalTaxComputation): LedgerDeductionRow['hint'] {
  const diff = Math.round(itemized.total - standardDeduction)
  if (deductionMethod === 'ITEMIZED') {
    return diff >= 0 ? { text: `${wholeDollars(diff)} more than standard`, tone: 'muted' } : { text: `Standard is ${wholeDollars(-diff)} higher`, tone: 'warning' }
  }
  return diff > 0 ? { text: `Itemizing would deduct ${wholeDollars(diff)} more`, tone: 'neutral' } : undefined
}

const LIMIT_LABELS: Record<TaxDeductionGroup, ((source: DeductionSource) => string) | null> = {
  STATE_LOCAL_TAX: ({ federal }) => `Above the ${wholeDollars(federal.itemized.saltCap)} cap`,
  MORTGAGE_INTEREST: null,
  CHARITABLE_GIFT: ({ rates }) => `Less ${percent(rates.charitableFloorRate)} of AGI`,
  MEDICAL_EXPENSE: ({ rates }) => `Less ${percent(rates.medicalFloorRate)} of AGI`,
  OTHER: null,
}

function derivedLines({ stateWithheld, stateDisabilityInsurance, stateEstimatedPayments }: FederalTaxComputation['itemized'], code: string): LedgerLineRow[] {
  const lines: Array<[key: string, label: string, note: string, amount: number]> = [
    ['withheld', `${code} income tax withheld`, 'from pay stubs', stateWithheld],
    ['sdi', `${code} SDI`, 'from pay stubs', stateDisabilityInsurance],
    ['estimated', `${code} estimated payments`, 'from estimated payments', stateEstimatedPayments],
  ]
  return lines.filter(([, , , amount]) => amount > 0).map(([key, label, note, amount]) => ({ kind: 'line', key: `derived-${key}`, label, cells: [money(amount)], indent: true, chip: DEDUCTION_CHIPS.STATE_LOCAL_TAX, note }))
}

function deductionLine(deduction: TaxDeduction, { mutations, writable }: TaxSourceContext): LedgerLineRow {
  return {
    kind: 'line',
    key: deduction.id,
    label: deduction.name,
    cells: [money(deduction.amount)],
    indent: true,
    chip: DEDUCTION_CHIPS[deduction.group],
    owner: deduction.owner.name,
    ...(writable ? {
      onRemove: () => mutations.deleteTaxDeduction({ input: { id: deduction.id } }),
      edit: {
        label: deduction.name,
        select: { label: 'Category', value: deduction.group, options: GROUP_CHOICES },
        cells: [plainNumber(deduction.amount)],
        onCommit: ({ label: name, select, cells: [amount] }) => {
          const changes = { group: groupOf(select), name, amount: nonNegative(amount) }
          return Object.values(changes).every((value) => value === undefined) ? null : mutations.updateTaxDeduction({ input: { id: deduction.id, ...changes } })
        },
      },
    } : {}),
  }
}

function limitLines(source: DeductionSource): LedgerLineRow[] {
  return source.federal.itemized.categories.flatMap(({ group, limitAdjustment }) => {
    const label = LIMIT_LABELS[group]
    return label && limitAdjustment < 0 ? [{ kind: 'line', key: `limit-${group}`, label: label(source), cells: [money(limitAdjustment)], indent: true, chip: DEDUCTION_CHIPS[group], muted: true }] : []
  })
}

function addForm({ ownerId, year, mutations }: TaxSourceContext): InlineFormSpec {
  return {
    fields: [
      { key: 'group', label: 'Category', kind: 'select', options: GROUP_CHOICES },
      { key: 'name', label: 'Description', kind: 'text', placeholder: 'Description', optional: true },
      { key: 'amount', label: 'Amount', kind: 'amount', column: 'Amount', placeholder: '0.00', min: 0 },
    ],
    hint: 'Enter the amount paid. Caps and floors are applied for you.',
    onSubmit: ({ text, amount }) => {
      const group = groupOf(text.group)
      return group ? mutations.createTaxDeduction({ input: { ownerId, year, group, name: text.name || DEDUCTION_FALLBACK_NAMES[group], amount: amount.amount } }) : Promise.resolve({ error: { message: `Unknown category ${text.group}` } })
    },
  }
}

export function deductionRow(source: DeductionSource, ctx: TaxSourceContext): LedgerDeductionRow {
  const { federal, deductions } = source
  const { ownerId, year, mutations, writable } = ctx
  const readOnlyLabel = federal.deductionMethod === 'ITEMIZED' ? 'Itemized deductions' : 'Standard deduction'
  return {
    kind: 'deduction',
    key: 'deduction',
    label: writable ? 'Deduction' : readOnlyLabel,
    method: federal.deductionMethod,
    value: money(-federal.deduction).value,
    children: [
      ...derivedLines(federal.itemized, ctx.code),
      ...DEDUCTION_GROUPS.flatMap((group) => deductions.filter((deduction) => deduction.group === group).map((deduction) => deductionLine(deduction, ctx))),
      ...limitLines(source),
    ],
    ...(writable ? {
      hint: deductionHint(federal),
      onMethodChange: (method) => mutations.setTaxDeductionMethod({ input: { ownerId, year, method } }),
      add: addForm(ctx),
    } : {}),
  }
}
