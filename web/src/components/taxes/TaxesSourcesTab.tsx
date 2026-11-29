import { useState } from 'react'
import type { TaxEstimate, TaxItemGroup } from '../../types/graphql'
import { Button } from '../common/Button'
import { TaxLedger } from './TaxLedger'
import { TaxPayStubForm } from './TaxPayStubForm'
import { LEDGER_TEMPLATES, TAX_CARD_GRID } from './taxLedgerRows'
import { dividendRows, itemGroupRows, payStubRows, type TaxSourceContext } from './taxSourceRows'
import type { SourceSub } from './taxTabs'

function PayStubsTab({ estimate, ctx, masked }: { estimate: TaxEstimate; ctx: TaxSourceContext; masked: boolean }) {
  const [adding, setAdding] = useState(false)
  const { ownerId, year, code, mutations, writable, onEditError } = ctx
  const addControl = adding
    ? <TaxPayStubForm code={code} onDone={() => setAdding(false)} onSubmit={(values) => mutations.createTaxPayStub({ input: { ownerId, year, ...values } })} />
    : (
      <Button className="col-span-full w-full" onClick={() => setAdding(true)} size="lg" variant="dashed-accent">
        <span aria-hidden className="text-lg leading-none">+</span>Add pay stub
      </Button>
    )
  return (
    <div className={TAX_CARD_GRID}>
      {writable ? addControl : null}
      {estimate.payStubs.map((stub) => (
        <TaxLedger
          columns={['Amount']}
          editing={{ dataVersion: stub, scope: stub.id, label: stub.employer, onError: onEditError }}
          gridTemplate={LEDGER_TEMPLATES.payStub}
          key={stub.id}
          labelColumn="Line item"
          masked={masked}
          onRemove={writable ? () => mutations.deleteTaxPayStub({ input: { id: stub.id } }) : undefined}
          owner={stub.owner.name}
          rows={payStubRows(stub, ctx)}
          subtitle="Manual"
          title={stub.employer}
        />
      ))}
    </div>
  )
}

export function TaxesSourcesTab({ ctx, estimate, masked, sub }: { ctx: TaxSourceContext; estimate: TaxEstimate; masked: boolean; sub: SourceSub }) {
  const itemLedger = (groups: TaxItemGroup[], title?: string) => (
    <TaxLedger columns={['Amount']} editing={{ dataVersion: estimate.items, scope: 'items', onError: ctx.onEditError }} gridTemplate={LEDGER_TEMPLATES.single} key={sub} labelColumn="Line item" masked={masked} rows={itemGroupRows(groups, estimate.items, ctx)} title={title} />
  )
  switch (sub) {
    case 'pay-stubs':
      return <PayStubsTab ctx={ctx} estimate={estimate} masked={masked} />
    case 'other-income':
      return (
        <>
          <TaxLedger columns={['Gross (1a)', 'Qualified (1b)', 'Non-qualified', 'US govt']} editing={{ dataVersion: estimate.dividends, scope: 'dividends', onError: ctx.onEditError }} gridTemplate={LEDGER_TEMPLATES.dividends} labelColumn="Fund" masked={masked} rows={dividendRows(estimate.dividends, ctx)} title="Dividends" />
          {itemLedger(['INTEREST', 'OTHER_WAGES'], 'Other income')}
        </>
      )
    case 'capital-gains':
      return itemLedger(['SHORT_TERM_CAPITAL_GAIN', 'LONG_TERM_CAPITAL_GAIN'])
    case 'estimated-payments':
      return itemLedger(['FEDERAL_ESTIMATED_PAYMENT', 'STATE_ESTIMATED_PAYMENT'])
  }
}
