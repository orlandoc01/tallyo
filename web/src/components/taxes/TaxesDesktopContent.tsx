import { useCallback, useState } from 'react'
import type { TaxEstimate } from '../../types/graphql'
import type { TaxMutations } from '../../hooks/useTaxMutations'
import { FormError } from '../common/FormControls'
import { PillTabs } from '../common/PillTabs'
import { RemoveButton } from '../common/RemoveButton'
import { TaxLedger } from './TaxLedger'
import { TaxSummaryTree } from './TaxSummaryTree'
import { TaxesEmptyState } from './TaxesEmptyState'
import { TaxesRatesTab } from './TaxesRatesTab'
import { TaxesSourcesTab } from './TaxesSourcesTab'
import { deductionRow } from './taxDeductionRows'
import { federalRows, incomeRows, LEDGER_TEMPLATES, payrollRows, settlementRows, stateRows, type TaxRowContext } from './taxLedgerRows'
import type { TaxSourceContext } from './taxSourceRows'
import { without } from './useLedgerEdits'
import { RATE_SUBS, SOURCE_SUBS, SOURCE_SUB_LABELS, taxPath, type TaxRoute } from './taxTabs'

function subTabs(route: TaxRoute, code: string, search: string) {
  switch (route.tab) {
    case 'state':
      return <PillTabs ariaLabel="States" tabs={[{ value: 'state', label: code, to: taxPath('state', undefined, search) }]} value="state" variant="outlined" />
    case 'sources':
      return <PillTabs ariaLabel="Sources" tabs={SOURCE_SUBS.map((value) => ({ value, label: SOURCE_SUB_LABELS[value], to: taxPath('sources', value, search) }))} value={route.sub} variant="outlined" />
    case 'rates':
      return <PillTabs ariaLabel="Rate sets" tabs={RATE_SUBS.map((value) => ({ value, label: value === 'federal' ? 'Federal' : code, to: taxPath('rates', value, search) }))} value={route.sub} variant="outlined" />
    default:
      return null
  }
}

interface TaxesDesktopContentProps {
  currentYear: number
  estimate: TaxEstimate
  masked: boolean
  mutations: TaxMutations
  onEditFilingStatus?: () => void
  onEditProfile?: () => void
  route: TaxRoute
  search: string
  writable: boolean
}

export function TaxesDesktopContent(props: TaxesDesktopContentProps) {
  const [editErrors, setEditErrors] = useState<Record<string, string>>({})
  const setEditError = useCallback((source: string, message: string | null) => {
    setEditErrors((current) => message === null ? without(current, source) : { ...current, [source]: message })
  }, [])
  return (
    <>
      {Object.entries(editErrors).map(([source, message]) => (
        <FormError className="flex items-center justify-between gap-3" key={source} role="alert">
          <span>{message}</span>
          <RemoveButton label="Dismiss" onClick={() => setEditError(source, null)} />
        </FormError>
      ))}
      <TabContent {...props} onEditError={setEditError} />
    </>
  )
}

function TabContent({ currentYear, estimate, masked, mutations, onEditError, onEditFilingStatus, onEditProfile, route, search, writable }: TaxesDesktopContentProps & { onEditError: (source: string, message: string | null) => void }) {
  const { profile } = estimate
  const code = profile.residentState
  const pills = subTabs(route, code, search)

  const sourceCtx: TaxSourceContext = { ownerId: profile.owner.id, year: profile.year, code, mutations, writable, onEditError }

  if (route.tab === 'sources') {
    return <>{pills}<TaxesSourcesTab ctx={sourceCtx} estimate={estimate} masked={masked} sub={route.sub} /></>
  }
  if (!estimate.hasSourceData || !estimate.computation || !estimate.rates) {
    return <>{pills}<TaxesEmptyState currentYear={currentYear} onEditFilingStatus={onEditFilingStatus} onEditProfile={onEditProfile} owner={profile.owner.name} search={search} variant="no-sources" writable={writable} year={profile.year} /></>
  }
  const ctx: TaxRowContext = { computation: estimate.computation, rates: estimate.rates, code }
  switch (route.tab) {
    case 'summary':
      return (
        <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,440px),1fr))] items-start gap-3">
          <TaxSummaryTree computation={estimate.computation} masked={masked} onEditFilingStatus={onEditFilingStatus} profile={profile} rates={estimate.rates} />
          <TaxLedger columns={['Liability', 'Paid', 'Owed / (refund)']} gridTemplate={LEDGER_TEMPLATES.settlement} labelColumn="Tax" masked={masked} rows={settlementRows(ctx)} subtitle="Year to date" title="Settlement" />
        </div>
      )
    case 'income':
      return <TaxLedger columns={['Federal', code]} gridTemplate={LEDGER_TEMPLATES.income} labelColumn="Line" masked={masked} rows={incomeRows(ctx)} />
    case 'federal':
      return (
        <>
          <TaxLedger columns={['Amount']} editing={{ dataVersion: estimate, scope: 'federal', onError: onEditError }} gridTemplate={LEDGER_TEMPLATES.single} labelColumn="Line" masked={masked} rows={federalRows(ctx, deductionRow({ federal: estimate.computation.federal, rates: estimate.rates.federal, deductions: estimate.deductions }, sourceCtx))} />
          <TaxLedger columns={['Liability', 'Withheld', 'Owed / (excess)']} gridTemplate={LEDGER_TEMPLATES.payroll} labelColumn="Line" masked={masked} rows={payrollRows(ctx)} title="Federal payroll tax" />
        </>
      )
    case 'state':
      return <>{pills}<TaxLedger columns={['Amount']} gridTemplate={LEDGER_TEMPLATES.single} labelColumn="Line" masked={masked} rows={stateRows(ctx)} /></>
    case 'rates':
      return <>{pills}<TaxesRatesTab rates={estimate.rates} sub={route.sub} /></>
  }
}
