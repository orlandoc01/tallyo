import type { TaxBracket, TaxRates } from '../../types/graphql'
import { TaxLedger } from './TaxLedger'
import { FILING_STATUS_LABELS } from './taxFormat'
import { bracketRows, federalConstantRows, LEDGER_TEMPLATES, stateConstantRows, TAX_CARD_GRID } from './taxLedgerRows'
import type { RateSub } from './taxTabs'

function BracketLedger({ brackets, subtitle, title }: { brackets: TaxBracket[]; subtitle: string; title: string }) {
  return <TaxLedger columns={['To', 'Rate', 'Cumulative']} gridTemplate={LEDGER_TEMPLATES.brackets} labelColumn="From" rows={bracketRows(brackets)} subtitle={subtitle} title={title} />
}

export function TaxesRatesTab({ rates, sub }: { rates: TaxRates; sub: RateSub }) {
  const filingLabel = FILING_STATUS_LABELS[rates.filingStatus]
  return (
    <div className={TAX_CARD_GRID}>
      {sub === 'federal' ? (
        <>
          <TaxLedger columns={['Value']} gridTemplate={LEDGER_TEMPLATES.constants} labelColumn="Constant" rows={federalConstantRows(rates)} title="Constants" />
          <BracketLedger brackets={rates.federal.incomeBrackets} subtitle={filingLabel} title="Income tax brackets" />
          <BracketLedger brackets={rates.federal.preferentialBrackets} subtitle={filingLabel} title="LTCG / qualified dividend brackets" />
        </>
      ) : (
        <>
          <TaxLedger columns={['Value']} gridTemplate={LEDGER_TEMPLATES.constants} labelColumn="Constant" rows={stateConstantRows(rates)} title="Constants" />
          <BracketLedger brackets={rates.state.incomeBrackets} subtitle={rates.state.note ? `${filingLabel} · ${rates.state.note}` : filingLabel} title="Income tax brackets" />
        </>
      )}
    </div>
  )
}
