import clsx from 'clsx'
import { useId, useState } from 'react'
import type { TaxComputation, TaxProfile, TaxRates } from '../../types/graphql'
import { Caret } from '../common/Caret'
import { Card } from '../common/FormControls'
import { OwnerDot } from '../common/OwnerDot'
import { outsideButtons } from '../common/rowClick'
import { escapeCancels } from './escapeCancels'
import { FILING_STATUS_LABELS, maskMoneyText, percent, wholeDollars } from './taxFormat'

interface TreeNode {
  id: string
  label: string
  value: string
  note?: string
  partner?: string
  onEdit?: () => void
  children?: TreeNode[]
  bold?: boolean
  total?: boolean
}

function tax(amount: number) {
  return wholeDollars(-amount)
}

type SummaryProfile = Pick<TaxProfile, 'filingStatus' | 'residentState' | 'partner'>

function summaryTreeNodes(computation: TaxComputation, rates: TaxRates, profile: SummaryProfile, onEditFilingStatus?: () => void): TreeNode[] {
  const { income, federal, payroll, state, totals } = computation
  const { federal: federalRates } = rates
  const code = profile.residentState
  return [
    { id: 'state', label: 'Resident State', value: code },
    { id: 'status', label: 'Filing Status', value: FILING_STATUS_LABELS[profile.filingStatus], partner: profile.partner?.name, onEdit: onEditFilingStatus },
    {
      id: 'agi', label: 'Adjusted Gross Income', value: wholeDollars(income.federalAgi), note: `Federal · ${code} ${wholeDollars(income.stateAgi)}`, bold: true,
      children: [
        { id: 'wages', label: 'Wages (Box 1)', value: wholeDollars(income.taxableWages), note: `${wholeDollars(income.medicareWages)} gross − ${wholeDollars(income.k401Deferrals)} 401(k)` },
        { id: 'interest', label: 'Interest', value: wholeDollars(income.interest), note: 'From Sources' },
        { id: 'qualified', label: 'Qualified dividends', value: wholeDollars(income.qualifiedDividends), note: `${wholeDollars(income.grossDividends)} gross dividends` },
        { id: 'non-qualified', label: 'Non-qualified dividends', value: wholeDollars(income.nonQualifiedDividends), note: `${wholeDollars(income.usGovernmentDividends)} US govt obligations, ${code}-exempt` },
        { id: 'cap-loss', label: 'Capital loss deduction', value: wholeDollars(income.capitalLossDeduction), note: income.netCapitalGain < 0 ? `${wholeDollars(income.netCapitalGain)} net loss, capped at ${wholeDollars(federalRates.capitalLossDeductionCap)}` : undefined },
      ],
    },
    {
      id: 'federal', label: 'Federal Taxes Regular', value: tax(federal.totalIncomeTax), note: `${percent(federal.effectiveRate, 1)} effective`, bold: true,
      children: [
        { id: 'income-tax', label: 'Income Tax', value: tax(federal.ordinaryIncomeTax), note: `${wholeDollars(federal.ordinaryTaxableIncome)} ordinary taxable · ${percent(federal.marginalRate)} marginal` },
        { id: 'preferential-tax', label: 'Qualified Dividend & LTCG Tax', value: tax(federal.preferentialTax), note: `${wholeDollars(federal.preferentialTaxableIncome)} stacked on ordinary · ${percent(federal.preferentialMarginalRate)}` },
        { id: 'ftc', label: 'Foreign Tax Credit', value: wholeDollars(federal.foreignTaxCredit), note: `${wholeDollars(income.foreignTaxPaid)} paid · ${wholeDollars(federal.foreignTaxCreditLimit)} limit` },
        { id: 'niit', label: 'Net Investment Income Tax', value: tax(federal.netInvestmentIncomeTax), note: `${percent(federalRates.netInvestmentIncomeRate)} above ${wholeDollars(federalRates.netInvestmentIncomeThreshold)} MAGI` },
      ],
    },
    {
      id: 'fica', label: 'FICA Taxes', value: tax(payroll.totalLiability), bold: true,
      children: [
        { id: 'social-security', label: 'Social Security', value: tax(payroll.socialSecurityTax), note: `${percent(federalRates.socialSecurityRate)} to ${wholeDollars(federalRates.socialSecurityWageBase)} per person` },
        { id: 'medicare', label: 'Medicare', value: tax(payroll.medicareTax), note: `${percent(federalRates.medicareRate)} of ${wholeDollars(payroll.medicareWages)}` },
        { id: 'additional-medicare', label: 'Medicare Additional Tax', value: tax(payroll.additionalMedicareTax), note: `${percent(federalRates.additionalMedicareRate)} above ${wholeDollars(federalRates.additionalMedicareThreshold)}` },
      ],
    },
    {
      id: 'state-local', label: 'State and Local Taxes', value: tax(state.incomeTax + state.sdiWithheld), bold: true,
      children: [
        { id: 'state-income-tax', label: `${code} Income Tax`, value: tax(state.incomeTax), note: `${wholeDollars(state.taxableIncome)} taxable · ${percent(state.marginalRate)} marginal · ${wholeDollars(state.exemptionCredit)} exemption credit` },
        { id: 'sdi', label: `${code} SDI`, value: tax(state.sdiWithheld), note: 'Levied on gross wages' },
      ],
    },
    { id: 'total', label: 'Total Taxes', value: tax(totals.totalTaxes), note: `${percent(totals.effectiveRateOfGrossIncome, 1)} of gross income`, bold: true, total: true },
  ]
}

function InfoTip({ label, note, open, onToggle }: { label: string; note: string; open: boolean; onToggle: (open: boolean) => void }) {
  const tipId = useId()
  return (
    <span className="relative flex shrink-0">
      <button
        aria-describedby={open ? tipId : undefined}
        aria-label={`About ${label}`}
        className="inline-flex h-4 w-4 items-center justify-center rounded-full border border-border-emph text-[10px] font-semibold text-text-muted hover:border-text-muted hover:text-text-1"
        onBlur={() => onToggle(false)}
        onFocus={() => onToggle(true)}
        onKeyDown={escapeCancels(() => onToggle(false))}
        onMouseEnter={() => onToggle(true)}
        onMouseLeave={() => onToggle(false)}
        type="button"
      >
        i
      </button>
      {open ? <span className="absolute bottom-6 left-1/2 z-20 w-max max-w-[280px] -translate-x-1/2 rounded-md border border-border-strong bg-raised px-2.5 py-2 text-xs font-normal leading-4 text-text-2 shadow-dropdown" id={tipId} role="tooltip">{note}</span> : null}
    </span>
  )
}

export function TaxSummaryTree({ computation, masked = false, onEditFilingStatus, profile, rates, variant = 'desktop' }: {
  computation: TaxComputation
  masked?: boolean
  onEditFilingStatus?: () => void
  profile: SummaryProfile
  rates: TaxRates
  variant?: 'desktop' | 'mobile'
}) {
  const desktop = variant === 'desktop'
  const [toggled, setToggled] = useState<Record<string, boolean>>({})
  const [tip, setTip] = useState<string | null>(null)
  const isOpen = (id: string) => desktop !== Boolean(toggled[id])
  const toggle = (id: string) => setToggled((current) => ({ ...current, [id]: !current[id] }))

  function renderNode(node: TreeNode, depth: number, first: boolean): React.ReactNode[] {
    const { children } = node
    const group = children !== undefined
    const open = group && isOpen(node.id)
    const activate = group ? () => toggle(node.id) : node.onEdit
    const label = (
      <>
        {group ? <Caret open={open} /> : <span aria-hidden className="w-2.5 shrink-0" />}
        <span className="truncate">{node.label}</span>
      </>
    )
    const row = (
      <div
        className={clsx(
          'grid items-center gap-3 text-sm hover:bg-raised',
          desktop ? 'min-h-11 grid-cols-[minmax(160px,1fr)_minmax(90px,180px)] px-4' : 'min-h-12 grid-cols-[minmax(0,1fr)_auto] px-3.5',
          node.onEdit && 'cursor-pointer',
          !(first && !desktop) && 'border-t',
          node.total ? 'border-border-strong' : 'border-border',
          depth > 0 && 'bg-surface-alt',
          node.bold && 'font-semibold',
        )}
        key={node.id}
        onClick={activate ? outsideButtons((row) => {
          // The filing status editor returns focus to whatever opened it.
          if (node.onEdit) row.querySelector('button')?.focus()
          activate()
        }) : undefined}
      >
        <div className="flex min-w-0 items-center gap-2" style={{ paddingLeft: depth * (desktop ? 24 : 18) }}>
          {activate ? (
            <button aria-expanded={group ? open : undefined} aria-haspopup={group ? undefined : 'dialog'} className="flex min-w-0 items-center gap-2 text-left" onClick={activate} type="button">{label}</button>
          ) : label}
          {desktop && node.note ? <InfoTip label={node.label} note={maskMoneyText(node.note, masked)} open={tip === node.id} onToggle={(next) => setTip(next ? node.id : null)} /> : null}
        </div>
        <span className="flex items-center justify-end gap-2 text-right tabular-nums">
          {node.partner ? <OwnerDot name={node.partner} size={18} title={`Filing with ${node.partner}`} /> : null}
          {maskMoneyText(node.value, masked)}
        </span>
      </div>
    )
    return [row, ...(open && children ? children.flatMap((child) => renderNode(child, depth + 1, false)) : [])]
  }

  const nodes = summaryTreeNodes(computation, rates, profile, onEditFilingStatus)
  return (
    <Card>
      {desktop ? (
        <div className="grid grid-cols-[minmax(160px,1fr)_minmax(90px,180px)] gap-3 px-4 pb-2.5 pt-3.5 text-xs text-text-muted">
          <span>Line</span>
          <span className="text-right">Amount</span>
        </div>
      ) : null}
      {nodes.flatMap((node, index) => renderNode(node, 0, index === 0))}
    </Card>
  )
}
