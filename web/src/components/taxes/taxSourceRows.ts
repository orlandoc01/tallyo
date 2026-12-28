import type { TaxMutations } from '../../hooks/useTaxMutations'
import type { TaxDividend, TaxItem, TaxItemGroup, TaxPayStub, UpdateTaxDividendInput, UpdateTaxPayStubInput } from '../../types/graphql'
import { roundCents } from '../../utils/amount'
import { money, percent } from './taxFormat'
import type { InlineField, InlineFormSpec, LedgerLineRow, LedgerRow } from './taxLedgerRows'

export interface TaxSourceContext {
  ownerId: string
  year: number
  code: string
  mutations: TaxMutations
  writable: boolean
  onEditError: (source: string, message: string | null) => void
}

type PayStubField = keyof Omit<UpdateTaxPayStubInput, 'id' | 'employer'>

function itemGroupLabels(code: string): Record<TaxItemGroup, string> {
  return {
    INTEREST: 'Interest',
    OTHER_WAGES: 'Other wages / adjustments',
    SHORT_TERM_CAPITAL_GAIN: 'Short-term capital gain / (loss)',
    LONG_TERM_CAPITAL_GAIN: 'Long-term capital gain / (loss)',
    FEDERAL_ESTIMATED_PAYMENT: 'Federal (IRS)',
    STATE_ESTIMATED_PAYMENT: `${code} estimated payments`,
  }
}

export function plainNumber(amount: number) {
  return String(roundCents(amount))
}

export function nonNegative(value: number | undefined, max = Infinity) {
  return value !== undefined && value >= 0 && value <= max ? value : undefined
}

export function payStubRows(stub: TaxPayStub, { code, mutations, writable }: Pick<TaxSourceContext, 'code' | 'mutations' | 'writable'>): LedgerRow[] {
  const rows: Array<[key: string, label: string, field: PayStubField | 'taxableWages']> = [
    ['box1', 'Box 1 — Federal taxable wages', 'taxableWages'],
    ['box2', 'Box 2 — Federal income tax withheld', 'federalWithheld'],
    ['box3', 'Box 3 — Social Security wages', 'socialSecurityWages'],
    ['box4', 'Box 4 — Social Security tax withheld', 'socialSecurityWithheld'],
    ['box5', 'Box 5 — Medicare wages', 'medicareWages'],
    ['box6', 'Box 6 — Medicare tax withheld', 'medicareWithheld'],
    ['box12d', 'Box 12D — 401(k) elective deferrals', 'k401Deferrals'],
    ['s125', 'Section 125 / HSA pre-tax', 'otherPreTax'],
    ['hsa', `HSA contributions (${code} add-back)`, 'hsaContributions'],
    ['box16', `Box 16 — ${code} taxable wages`, 'taxableWages'],
    ['box17', `Box 17 — ${code} income tax withheld`, 'stateWithheld'],
    ['sdi', `${code} SDI withheld`, 'sdiWithheld'],
  ]
  return rows.map(([key, label, field]): LedgerLineRow => ({
    kind: 'line',
    key,
    label,
    cells: [money(stub[field])],
    ...(writable && field !== 'taxableWages' ? {
      edit: {
        cells: [plainNumber(stub[field])],
        onCommit: ({ cells: [value] }) => nonNegative(value) === undefined ? null : mutations.updateTaxPayStub({ input: { id: stub.id, [field]: value } }),
      },
    } : {}),
  }))
}

const DIVIDEND_HINT = 'Fund and institution, gross and qualified amounts'

function amountField(key: string, label: string, column?: string, optional = false): InlineField {
  return { key, label, kind: 'amount', column, placeholder: '0.00', optional }
}

function dividendForm({ ownerId, year, mutations }: TaxSourceContext): InlineFormSpec {
  return {
    fields: [
      { key: 'fund', label: 'Fund', kind: 'text', placeholder: 'Fund' },
      { key: 'institution', label: 'Institution', kind: 'text', placeholder: 'Institution', optional: true },
      amountField('gross', 'Gross (1a)', 'Gross (1a)'),
      amountField('qualified', 'Qualified (1b)', 'Qualified (1b)'),
      amountField('foreignTaxPaid', 'Foreign tax paid (Box 7)', undefined, true),
    ],
    hint: DIVIDEND_HINT,
    onSubmit: ({ text, amount }) => mutations.createTaxDividend({ input: { ownerId, year, fund: text.fund, institution: text.institution || undefined, gross: amount.gross, qualified: amount.qualified, foreignTaxPaid: amount.foreignTaxPaid } }),
  }
}

function dividendLabel(dividend: TaxDividend) {
  return dividend.institution ? `${dividend.fund} · ${dividend.institution}` : dividend.fund
}

function usGovernmentFraction({ gross, usGovernment }: Pick<TaxDividend, 'gross' | 'usGovernment'>) {
  return gross > 0 ? usGovernment / gross : 0
}

export function dividendCells(dividend: Pick<TaxDividend, 'gross' | 'qualified' | 'nonQualified' | 'usGovernment'>) {
  return [money(dividend.gross), money(dividend.qualified), money(dividend.nonQualified), { value: percent(usGovernmentFraction(dividend), 0) }]
}

/** The US govt cell is a percent of gross, so the stored amount follows a gross edit unless the percent was edited too. */
export function dividendUpdate(dividend: Pick<TaxDividend, 'gross' | 'usGovernment'>, [grossCell, qualifiedCell, , percentCell]: Array<number | undefined>): Omit<UpdateTaxDividendInput, 'id'> | null {
  const gross = nonNegative(grossCell)
  const qualified = nonNegative(qualifiedCell)
  const usGovernmentPercent = nonNegative(percentCell, 100)
  const fraction = usGovernmentPercent === undefined ? usGovernmentFraction(dividend) : usGovernmentPercent / 100
  const usGovernment = roundCents((gross ?? dividend.gross) * fraction)
  const input = {
    ...(gross === undefined ? {} : { gross }),
    ...(qualified === undefined ? {} : { qualified }),
    ...(usGovernment === dividend.usGovernment ? {} : { usGovernment }),
  }
  return Object.keys(input).length > 0 ? input : null
}

export function dividendRows(dividends: TaxDividend[], ctx: TaxSourceContext): LedgerRow[] {
  const { mutations, writable } = ctx
  const lines: LedgerLineRow[] = dividends.map((dividend) => ({
    kind: 'line',
    key: dividend.id,
    label: dividendLabel(dividend),
    cells: dividendCells(dividend),
    indent: true,
    owner: dividend.owner.name,
    ...(writable ? {
      onRemove: () => mutations.deleteTaxDividend({ input: { id: dividend.id } }),
      edit: {
        cells: [plainNumber(dividend.gross), plainNumber(dividend.qualified), null, plainNumber(usGovernmentFraction(dividend) * 100)],
        onCommit: ({ cells }) => {
          const input = dividendUpdate(dividend, cells)
          return input ? mutations.updateTaxDividend({ input: { id: dividend.id, ...input } }) : null
        },
      },
    } : {}),
  }))
  const totals = dividends.reduce((sum, dividend) => ({
    gross: sum.gross + dividend.gross,
    qualified: sum.qualified + dividend.qualified,
    nonQualified: sum.nonQualified + dividend.nonQualified,
    usGovernment: sum.usGovernment + dividend.usGovernment,
  }), { gross: 0, qualified: 0, nonQualified: 0, usGovernment: 0 })
  return [
    ...lines,
    ...(writable ? [{ kind: 'add' as const, key: 'add-dividend', label: 'Add dividend', form: dividendForm(ctx) }] : []),
    { kind: 'line', key: 'total', label: 'Total', total: true, cells: [money(totals.gross), money(totals.qualified), money(totals.nonQualified), money(totals.usGovernment)] },
  ]
}

function itemForm({ ownerId, year, mutations }: TaxSourceContext, group: TaxItemGroup): InlineFormSpec {
  return {
    fields: [
      { key: 'name', label: 'Description', kind: 'text', placeholder: 'Description' },
      amountField('amount', 'Amount', 'Amount'),
    ],
    hint: 'Negative for a loss',
    onSubmit: ({ text, amount }) => mutations.createTaxItem({ input: { ownerId, year, group, name: text.name, amount: amount.amount } }),
  }
}

function itemLine(item: TaxItem, { mutations, writable }: TaxSourceContext): LedgerLineRow {
  return {
    kind: 'line',
    key: item.id,
    label: item.name,
    cells: [money(item.amount)],
    indent: true,
    owner: item.owner.name,
    ...(writable ? {
      onRemove: () => mutations.deleteTaxItem({ input: { id: item.id } }),
      edit: {
        label: item.name,
        cells: [plainNumber(item.amount)],
        onCommit: ({ label, cells: [amount] }) => label === undefined && amount === undefined ? null : mutations.updateTaxItem({ input: { id: item.id, name: label, amount } }),
      },
    } : {}),
  }
}

export function itemGroupRows(groups: TaxItemGroup[], items: TaxItem[], ctx: TaxSourceContext): LedgerRow[] {
  const labels = itemGroupLabels(ctx.code)
  return groups.map((group) => {
    const children = items.filter((item) => item.group === group)
    return {
      kind: 'group',
      key: group,
      label: labels[group],
      total: money(children.reduce((sum, item) => sum + item.amount, 0)),
      children: children.map((item) => itemLine(item, ctx)),
      ...(ctx.writable ? { add: itemForm(ctx, group) } : {}),
    }
  })
}
