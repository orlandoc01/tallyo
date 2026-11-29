import { act, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { TaxMutations } from '../../hooks/useTaxMutations'
import { sampleEstimate } from '../../mocks/taxFixtures'
import type { TaxDividend, TaxItem } from '../../types/graphql'
import { TaxLedger } from './TaxLedger'
import { TaxesSourcesTab } from './TaxesSourcesTab'
import { LEDGER_TEMPLATES } from './taxLedgerRows'
import { dividendCells, dividendRows, dividendUpdate, itemGroupRows, type TaxSourceContext } from './taxSourceRows'

const MUTATION_NAMES = ['setTaxProfile', 'createTaxPayStub', 'updateTaxPayStub', 'deleteTaxPayStub', 'createTaxDividend', 'updateTaxDividend', 'deleteTaxDividend', 'createTaxItem', 'updateTaxItem', 'deleteTaxItem'] as const
type FakeMutations = Record<(typeof MUTATION_NAMES)[number], ReturnType<typeof vi.fn>>

function fakeContext(writable = true): TaxSourceContext & { mutations: FakeMutations; errors: Record<string, string>; onEditError: ReturnType<typeof vi.fn<TaxSourceContext['onEditError']>> } {
  const mutations = Object.fromEntries(MUTATION_NAMES.map((name) => [name, vi.fn(async () => ({}))])) as FakeMutations
  const errors: Record<string, string> = {}
  const onEditError = vi.fn((source: string, message: string | null) => {
    if (message === null) delete errors[source]
    else errors[source] = message
  })
  return { ownerId: 'owner-1', year: 2026, code: 'CA', writable, errors, onEditError, mutations: mutations as unknown as TaxMutations & FakeMutations }
}

type FakeContext = ReturnType<typeof fakeContext>

function renderItems(ctx = fakeContext(), masked = false) {
  const ledger = (items: TaxItem[]) => <TaxLedger columns={['Amount']} editing={{ dataVersion: items, scope: 'items', onError: ctx.onEditError }} gridTemplate={LEDGER_TEMPLATES.single} labelColumn="Line item" masked={masked} rows={itemGroupRows(['INTEREST', 'OTHER_WAGES'], items, ctx)} title="Other income" />
  const { rerender } = render(ledger(sampleEstimate().items))
  return Object.assign(ctx, { refetched: (items: TaxItem[]) => rerender(ledger(items)) })
}

function renderDividends(ctx = fakeContext()) {
  const ledger = (dividends: TaxDividend[]) => <TaxLedger columns={['Gross (1a)', 'Qualified (1b)', 'Non-qualified', 'US govt']} editing={{ dataVersion: dividends, scope: 'dividends', onError: ctx.onEditError }} gridTemplate={LEDGER_TEMPLATES.dividends} labelColumn="Fund" rows={dividendRows(dividends, ctx)} title="Dividends" />
  const { rerender } = render(ledger(sampleEstimate().dividends))
  return Object.assign(ctx, { refetched: (dividends: TaxDividend[]) => rerender(ledger(dividends)) })
}

function itemsWith(changes: Partial<TaxItem>) {
  return sampleEstimate().items.map((item) => item.id === 'tax-item-1' ? { ...item, ...changes } : item)
}

function heldMutation(mock: FakeContext['mutations'][keyof FakeContext['mutations']]) {
  let settle!: (result: { error?: { message: string } }) => void
  mock.mockReturnValueOnce(new Promise((resolve) => { settle = resolve }))
  return (result: { error?: { message: string } } = {}) => act(async () => { settle(result) })
}

describe('TaxLedger', () => {
  it('toggles a group and hides its children and add row', async () => {
    const user = userEvent.setup()
    renderItems()
    expect(screen.getByRole('button', { name: 'Edit Exchange' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Interest' }))
    expect(screen.queryByRole('button', { name: 'Edit Exchange' })).not.toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: 'Add line item' })).toHaveLength(1)
    await user.click(screen.getByRole('button', { name: 'Interest' }))
    expect(screen.getByRole('button', { name: 'Edit Exchange' })).toBeInTheDocument()
  })

  it('commits an add row on Enter with the group and parsed amount', async () => {
    const user = userEvent.setup()
    const ctx = renderItems()
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[1])
    expect(screen.getByLabelText('Description')).toHaveFocus()
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await user.type(screen.getByLabelText('Description'), 'Bonus')
    await user.type(screen.getByLabelText('Amount'), '1,250.50{Enter}')
    await waitFor(() => expect(ctx.mutations.createTaxItem).toHaveBeenCalledWith({ input: { ownerId: 'owner-1', year: 2026, group: 'OTHER_WAGES', name: 'Bonus', amount: 1250.5 } }))
    await waitFor(() => expect(screen.queryByLabelText('Description')).not.toBeInTheDocument())
  })

  it('cancels an add row with the button or Escape without calling the mutation', async () => {
    const user = userEvent.setup()
    const ctx = renderItems()
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[0])
    await user.type(screen.getByLabelText('Description'), 'Ally')
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByLabelText('Description')).not.toBeInTheDocument()
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[0])
    await user.keyboard('{Escape}')
    expect(screen.queryByLabelText('Description')).not.toBeInTheDocument()
    expect(ctx.mutations.createTaxItem).not.toHaveBeenCalled()
  })

  it('removes a manual line and surfaces a failed removal', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.deleteTaxItem.mockResolvedValueOnce({ error: { message: 'item is locked' } })
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    expect(await screen.findByText('item is locked')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    await waitFor(() => expect(ctx.mutations.deleteTaxItem).toHaveBeenCalledTimes(2))
    expect(ctx.mutations.deleteTaxItem).toHaveBeenLastCalledWith({ input: { id: 'tax-item-1' } })
  })

  it('edits an item row in place from its amount cell, discards on Escape and commits only the changed field on Enter', async () => {
    const user = userEvent.setup()
    const ctx = renderItems()
    await user.click(screen.getAllByText('$100.00')[1])
    expect(screen.getByLabelText('Line item')).toHaveValue('Exchange')
    expect(screen.getByLabelText('Line item')).toHaveFocus()
    expect(screen.getByLabelText('Amount')).toHaveValue('100')
    expect(screen.queryByRole('button', { name: 'Save' })).not.toBeInTheDocument()
    await user.type(screen.getByLabelText('Amount'), '5{Escape}')
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Edit Exchange' })).toHaveFocus()
    expect(ctx.mutations.updateTaxItem).not.toHaveBeenCalled()

    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '$1,020.50{Enter}')
    expect(ctx.mutations.updateTaxItem.mock.calls).toEqual([[{ input: { id: 'tax-item-1', amount: 1020.5 } }]])
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Edit Exchange' })).toHaveFocus()
  })

  it('locks a saved row until the refetched data arrives, so a stale prefill is never re-sent', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.updateTaxItem)
    const view = renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '200{Enter}')
    const edit = screen.getByRole('button', { name: 'Edit Exchange' })
    expect(edit).toHaveAttribute('aria-disabled', 'true')
    await user.click(edit)
    await user.click(screen.getAllByText('$100.00')[1])
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    await settle()
    await user.click(edit)
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()

    view.refetched(itemsWith({ amount: 200 }))
    expect(screen.getByRole('button', { name: 'Edit Exchange' })).not.toHaveAttribute('aria-disabled')
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    expect(screen.getByLabelText('Amount')).toHaveValue('200')
    await user.clear(screen.getByLabelText('Line item'))
    await user.type(screen.getByLabelText('Line item'), 'Ally{Enter}')
    expect(ctx.mutations.updateTaxItem.mock.calls[1]).toStrictEqual([{ input: { id: 'tax-item-1', name: 'Ally', amount: undefined } }])
  })

  it('follows newer data in untouched fields mid-edit and never sends them', async () => {
    const user = userEvent.setup()
    const ctx = renderItems()
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    ctx.refetched(itemsWith({ amount: 200 }))
    expect(screen.getByLabelText('Amount')).toHaveValue('200')
    await user.clear(screen.getByLabelText('Line item'))
    await user.type(screen.getByLabelText('Line item'), 'Ally{Enter}')
    expect(ctx.mutations.updateTaxItem.mock.calls).toStrictEqual([[{ input: { id: 'tax-item-1', name: 'Ally', amount: undefined } }]])
  })

  it('converts an edited percent with the current gross, not the one the row opened with', async () => {
    const user = userEvent.setup()
    const ctx = renderDividends()
    await user.click(screen.getByRole('button', { name: 'Edit Treasury Index · Bank One' }))
    ctx.refetched(sampleEstimate().dividends.map((dividend) => dividend.id === 'tax-div-1' ? { ...dividend, gross: 4000, usGovernment: 4000 } : dividend))
    await user.clear(screen.getByLabelText('US govt'))
    await user.type(screen.getByLabelText('US govt'), '50{Enter}')
    expect(ctx.mutations.updateTaxDividend.mock.calls).toEqual([[{ input: { id: 'tax-div-1', usGovernment: 2000 } }]])
  })

  it('edits a second row and removes a line while an earlier commit is still pending', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.updateTaxDividend)
    renderDividends(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Total Market Index · Broker Two' }))
    await user.clear(screen.getByLabelText('Gross (1a)'))
    await user.type(screen.getByLabelText('Gross (1a)'), '7250{Enter}')
    await user.click(screen.getByRole('button', { name: 'Edit Short Treasury · Bank Three' }))
    await user.clear(screen.getByLabelText('Gross (1a)'))
    await user.type(screen.getByLabelText('Gross (1a)'), '1500')
    await user.click(screen.getByRole('button', { name: 'Remove Treasury Index · Bank One' }))
    expect(ctx.mutations.updateTaxDividend).toHaveBeenCalledTimes(2)
    expect(ctx.mutations.updateTaxDividend).toHaveBeenLastCalledWith({ input: { id: 'tax-div-5', gross: 1500, usGovernment: 1500 } })
    expect(ctx.mutations.deleteTaxDividend).toHaveBeenCalledWith({ input: { id: 'tax-div-1' } })
    await settle()
  })

  it('reopens a row with its draft when the commit fails and clears the alert on the next edit', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.updateTaxItem)
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '250')
    await user.click(screen.getByRole('heading', { name: 'Other income' }))
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    await settle({ error: { message: 'amount is locked' } })
    expect(ctx.onEditError).toHaveBeenLastCalledWith('items/tax-item-1', 'Exchange: amount is locked')
    expect(screen.getByLabelText('Amount')).toHaveValue('250')
    expect(screen.getByLabelText('Line item')).toHaveValue('Exchange')
    await user.keyboard('{Escape}')
    expect(ctx.onEditError).toHaveBeenLastCalledWith('items/tax-item-1', 'Exchange: amount is locked')
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    expect(ctx.onEditError).toHaveBeenLastCalledWith('items/tax-item-1', null)
    expect(screen.getByLabelText('Amount')).toHaveValue('100')
  })

  it('drops a failed draft and its error when the row is removed, so a reused id starts clean', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.updateTaxItem)
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '250')
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[1])
    await settle({ error: { message: 'amount is locked' } })
    expect(screen.queryByLabelText('Line item')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    await waitFor(() => expect(ctx.onEditError).toHaveBeenLastCalledWith('items/tax-item-1', null))
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    expect(screen.getByLabelText('Amount')).toHaveValue('100')
  })

  it('keeps the failed draft and alert when the removal itself fails', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.updateTaxItem)
    ctx.mutations.deleteTaxItem.mockResolvedValueOnce({ error: { message: 'item is locked' } })
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '250')
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[1])
    await settle({ error: { message: 'amount is locked' } })
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    expect(await screen.findByText('item is locked')).toBeInTheDocument()
    expect(ctx.errors).toEqual({ 'items/tax-item-1': 'Exchange: amount is locked' })
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    expect(screen.getByLabelText('Amount')).toHaveValue('250')
  })

  it('clears a row\'s alert as soon as its retry starts', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.updateTaxItem.mockResolvedValueOnce({ error: { message: 'amount is locked' } })
    const settleRetry = heldMutation(ctx.mutations.updateTaxItem)
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '250{Enter}')
    await waitFor(() => expect(ctx.errors).toEqual({ 'items/tax-item-1': 'Exchange: amount is locked' }))
    await user.type(await screen.findByLabelText('Amount'), '{Enter}')
    expect(ctx.errors).toEqual({})
    await settleRetry()
    expect(ctx.errors).toEqual({})
    expect(ctx.mutations.updateTaxItem).toHaveBeenCalledTimes(2)
  })

  it('leaves no draft or alert when a save fails after its row was removed', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.updateTaxItem)
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '250{Enter}')
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    await waitFor(() => expect(ctx.mutations.deleteTaxItem).toHaveBeenCalledOnce())
    await settle({ error: { message: 'amount is locked' } })
    expect(ctx.errors).toEqual({})
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    expect(screen.getByLabelText('Amount')).toHaveValue('100')
  })

  it('does not carry ledger state between the capital gains and estimated payments sub-tabs', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.deleteTaxItem.mockResolvedValueOnce({ error: { message: 'item is locked' } })
    const tab = (sub: 'capital-gains' | 'estimated-payments') => <TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub={sub} />
    const { rerender } = render(tab('capital-gains'))
    await user.click(screen.getAllByRole('button', { name: 'Remove Exchange' })[0])
    expect(await screen.findByRole('alert')).toHaveTextContent('item is locked')
    rerender(tab('estimated-payments'))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('reports a rejected save like a failed one', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.updateTaxItem.mockImplementationOnce(() => Promise.reject(new Error('network down')))
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '250{Enter}')
    await waitFor(() => expect(ctx.onEditError).toHaveBeenLastCalledWith('items/tax-item-1', 'Exchange: network down'))
    expect(await screen.findByLabelText('Amount')).toHaveValue('250')
  })

  it('shows live values in untouched cells when a row unlocked by an earlier refetch is reopened', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settleFirst = heldMutation(ctx.mutations.updateTaxDividend)
    const settleSecond = heldMutation(ctx.mutations.updateTaxDividend)
    const view = renderDividends(ctx)
    const withGross = (changes: Record<string, number>) => sampleEstimate().dividends.map((dividend) => dividend.id in changes ? { ...dividend, gross: changes[dividend.id] } : dividend)
    await user.click(screen.getByRole('button', { name: 'Edit Total Market Index · Broker Two' }))
    await user.clear(screen.getByLabelText('Gross (1a)'))
    await user.type(screen.getByLabelText('Gross (1a)'), '7250{Enter}')
    await user.click(screen.getByRole('button', { name: 'Edit International Index · Broker Two' }))
    await user.clear(screen.getByLabelText('Gross (1a)'))
    await user.type(screen.getByLabelText('Gross (1a)'), '4500{Enter}')
    await settleFirst()
    await settleSecond()
    view.refetched(withGross({ 'tax-div-3': 7250 }))
    await user.click(screen.getByRole('button', { name: 'Edit International Index · Broker Two' }))
    expect(screen.getByLabelText('Gross (1a)')).toHaveValue('4000')
    await user.clear(screen.getByLabelText('Qualified (1b)'))
    await user.type(screen.getByLabelText('Qualified (1b)'), '2500')
    view.refetched(withGross({ 'tax-div-3': 7250, 'tax-div-4': 4500 }))
    expect(screen.getByLabelText('Gross (1a)')).toHaveValue('4500')
    expect(screen.getByLabelText('Qualified (1b)')).toHaveValue('2500')
    await user.keyboard('{Enter}')
    expect(ctx.mutations.updateTaxDividend).toHaveBeenLastCalledWith({ input: { id: 'tax-div-4', qualified: 2500 } })
  })

  it('does not enter edit mode while amounts are masked, but still removes', async () => {
    const user = userEvent.setup()
    const ctx = renderItems(fakeContext(), true)
    expect(screen.queryByRole('button', { name: 'Edit Exchange' })).not.toBeInTheDocument()
    await user.click(screen.getByText('Exchange'))
    await user.click(screen.getAllByText('$•••.••')[1])
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    await waitFor(() => expect(ctx.mutations.deleteTaxItem).toHaveBeenCalledWith({ input: { id: 'tax-item-1' } }))
  })

  it('commits when focus leaves the row but not when it moves between the row inputs', async () => {
    const user = userEvent.setup()
    const ctx = renderItems()
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Line item'))
    await user.type(screen.getByLabelText('Line item'), 'Ally')
    await user.tab()
    expect(screen.getByLabelText('Amount')).toHaveFocus()
    expect(ctx.mutations.updateTaxItem).not.toHaveBeenCalled()
    await user.click(screen.getByRole('heading', { name: 'Other income' }))
    expect(ctx.mutations.updateTaxItem.mock.calls).toEqual([[{ input: { id: 'tax-item-1', name: 'Ally' } }]])
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()
  })

  it('keeps the previous value for a blank or non-numeric field and sends nothing', async () => {
    const user = userEvent.setup()
    const ctx = renderItems()
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    await user.clear(screen.getByLabelText('Line item'))
    await user.clear(screen.getByLabelText('Amount'))
    await user.click(screen.getByRole('heading', { name: 'Other income' }))
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Edit Exchange' }))
    expect(screen.getByLabelText('Amount')).toHaveValue('100')
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), 'abc{Enter}')
    expect(ctx.mutations.updateTaxItem).not.toHaveBeenCalled()
    expect(screen.getByText('Exchange')).toBeInTheDocument()
  })

  it('keeps one row in edit mode at a time and surfaces a failed commit', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.updateTaxDividend.mockResolvedValueOnce({ error: { message: 'qualified must not exceed gross' } })
    renderDividends(ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Total Market Index · Broker Two' }))
    await user.clear(screen.getByLabelText('Qualified (1b)'))
    await user.type(screen.getByLabelText('Qualified (1b)'), '9000')
    await user.click(screen.getByRole('button', { name: 'Edit Short Treasury · Bank Three' }))
    expect(screen.getAllByLabelText('Gross (1a)')).toHaveLength(1)
    expect(screen.getByLabelText('Gross (1a)')).toHaveValue('1000')
    expect(ctx.mutations.updateTaxDividend).toHaveBeenCalledWith({ input: { id: 'tax-div-3', qualified: 9000 } })
    await waitFor(() => expect(ctx.onEditError).toHaveBeenLastCalledWith('dividends/tax-div-3', 'Total Market Index · Broker Two: qualified must not exceed gross'))
    expect(screen.getByLabelText('Gross (1a)')).toHaveValue('1000')
  })

  it('adds dividends from separate fund and institution fields', async () => {
    const user = userEvent.setup()
    const ctx = renderDividends()
    expect(screen.getAllByText('100%')).toHaveLength(3)
    await user.click(screen.getByRole('button', { name: 'Add dividend' }))
    await user.type(screen.getByLabelText('Fund'), 'Bond Index')
    await user.type(screen.getByLabelText('Gross (1a)'), '100')
    await user.type(screen.getByLabelText('Qualified (1b)'), '40{Enter}')
    await waitFor(() => expect(ctx.mutations.createTaxDividend).toHaveBeenCalledWith({ input: { ownerId: 'owner-1', year: 2026, fund: 'Bond Index', institution: undefined, gross: 100, qualified: 40 } }))
    await user.click(await screen.findByRole('button', { name: 'Add dividend' }))
    await user.type(screen.getByLabelText('Fund'), 'World Index')
    await user.type(screen.getByLabelText('Gross (1a)'), '100')
    await user.type(screen.getByLabelText('Qualified (1b)'), '40')
    await user.type(screen.getByLabelText('Foreign tax paid (Box 7)'), 'x')
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await user.clear(screen.getByLabelText('Foreign tax paid (Box 7)'))
    await user.type(screen.getByLabelText('Foreign tax paid (Box 7)'), '5{Enter}')
    await waitFor(() => expect(ctx.mutations.createTaxDividend).toHaveBeenLastCalledWith({ input: { ownerId: 'owner-1', year: 2026, fund: 'World Index', institution: undefined, gross: 100, qualified: 40, foreignTaxPaid: 5 } }))
  })

  it('edits a dividend in place, converting the US govt percent to an amount, and removes without entering edit mode', async () => {
    const user = userEvent.setup()
    const ctx = renderDividends()
    await user.click(screen.getByRole('button', { name: 'Edit International Index · Broker Two' }))
    expect(screen.getByLabelText('Gross (1a)')).toHaveValue('4000')
    expect(screen.getByLabelText('Gross (1a)')).toHaveFocus()
    expect(screen.getByLabelText('Qualified (1b)')).toHaveValue('2400')
    expect(screen.getByLabelText('US govt')).toHaveValue('0')
    expect(screen.getAllByRole('textbox')).toHaveLength(3)
    expect(screen.getByText('$1,600.00')).toBeInTheDocument()
    expect(screen.getByText('International Index · Broker Two').tagName).toBe('SPAN')
    await user.clear(screen.getByLabelText('US govt'))
    await user.type(screen.getByLabelText('US govt'), '25%{Enter}')
    expect(ctx.mutations.updateTaxDividend.mock.calls).toEqual([[{ input: { id: 'tax-div-4', usGovernment: 1000 } }]])

    await user.click(screen.getByText('Treasury Index · Bank One'))
    await user.clear(screen.getByLabelText('Gross (1a)'))
    await user.type(screen.getByLabelText('Gross (1a)'), '4000{Enter}')
    expect(ctx.mutations.updateTaxDividend).toHaveBeenLastCalledWith({ input: { id: 'tax-div-1', gross: 4000, usGovernment: 4000 } })

    await user.click(screen.getByRole('button', { name: 'Remove Short Treasury · Bank Three' }))
    await waitFor(() => expect(ctx.mutations.deleteTaxDividend).toHaveBeenCalledWith({ input: { id: 'tax-div-5' } }))
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
  })

  it('marks every dividend and item line with its owner dot', () => {
    renderDividends()
    renderItems()
    expect(screen.getAllByRole('img', { name: 'alex' })).toHaveLength(6)
    expect(screen.getAllByTitle('alex')[0]).toHaveTextContent('A')
  })

  it('hides every add, edit and remove control when not writable', () => {
    renderDividends(fakeContext(false))
    renderItems(fakeContext(false))
    expect(screen.queryByRole('button', { name: /^Add/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Remove/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Edit Exchange' })).not.toBeInTheDocument()
    expect(screen.getByText('Exchange')).toBeInTheDocument()
  })

  it('shows a mutation error inline and keeps the form open', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.createTaxItem.mockResolvedValue({ error: { message: 'set up a tax profile first' } })
    renderItems(ctx)
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[0])
    await user.type(screen.getByLabelText('Description'), 'Ally')
    await user.type(screen.getByLabelText('Amount'), '5{Enter}')
    expect(await screen.findByText('set up a tax profile first')).toBeInTheDocument()
    expect(screen.getByLabelText('Description')).toBeInTheDocument()
  })
})

describe('row helpers', () => {
  it('shows 0% US govt for a zero-gross dividend', () => {
    expect(dividendCells({ gross: 0, qualified: 0, nonQualified: 0, usGovernment: 0 })[3].value).toBe('0%')
    expect(dividendCells({ gross: 200, qualified: 0, nonQualified: 200, usGovernment: 50 })[3].value).toBe('25%')
  })

  it('converts dividend cell edits to Money amounts', () => {
    const dividend = { gross: 200, usGovernment: 50 }
    expect(dividendUpdate(dividend, [undefined, undefined, undefined, undefined])).toBeNull()
    expect(dividendUpdate(dividend, [undefined, 120, undefined, undefined])).toEqual({ qualified: 120 })
    expect(dividendUpdate(dividend, [undefined, undefined, undefined, 33.33])).toEqual({ usGovernment: 66.66 })
    expect(dividendUpdate(dividend, [400, undefined, undefined, undefined])).toEqual({ gross: 400, usGovernment: 100 })
    expect(dividendUpdate(dividend, [400, 10, undefined, 50])).toEqual({ gross: 400, qualified: 10, usGovernment: 200 })
    expect(dividendUpdate(dividend, [-1, -1, undefined, 101])).toBeNull()
    expect(dividendUpdate({ gross: 0, usGovernment: 0 }, [100, undefined, undefined, undefined])).toEqual({ gross: 100 })
  })
})

describe('pay stub cards', () => {
  it('edits one box per row, sends Box 3 only when it is edited, and removes a card from its title bar', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    render(<TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub="pay-stubs" />)
    expect(screen.getAllByText('Manual')).toHaveLength(2)
    expect(screen.getAllByText('Box 16 — CA taxable wages')).toHaveLength(2)
    expect(screen.getAllByTitle('alex')).toHaveLength(2)
    expect(screen.getByRole('heading', { name: 'alex Globex' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Edit Globex' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Edit Box 1 —/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Edit Box 16/ })).not.toBeInTheDocument()

    await user.click(screen.getAllByRole('button', { name: 'Edit Box 5 — Medicare wages' })[1])
    expect(screen.getByLabelText('Amount')).toHaveValue('60000')
    expect(screen.getByLabelText('Amount')).toHaveFocus()
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '61000.25{Enter}')
    expect(ctx.mutations.updateTaxPayStub.mock.calls[0]).toStrictEqual([{ input: { id: 'tax-stub-2', medicareWages: 61000.25 } }])

    await user.click(screen.getAllByText('$60,000.00')[0])
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '50500{Enter}')
    expect(ctx.mutations.updateTaxPayStub.mock.calls[1]).toStrictEqual([{ input: { id: 'tax-stub-2', socialSecurityWages: 50500 } }])

    await user.click(screen.getAllByRole('button', { name: 'Edit CA SDI withheld' })[0])
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '-5{Enter}')
    expect(ctx.mutations.updateTaxPayStub).toHaveBeenCalledTimes(2)

    await user.click(screen.getByRole('button', { name: 'Remove Acme Corp' }))
    await waitFor(() => expect(ctx.mutations.deleteTaxPayStub).toHaveBeenCalledWith({ input: { id: 'tax-stub-1' } }))
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
  })

  it('adds a pay stub with only the three required amounts', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    render(<TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub="pay-stubs" />)
    await user.click(screen.getByRole('button', { name: 'Add pay stub' }))
    expect(screen.getByLabelText('Employer')).toHaveFocus()
    expect(screen.getByText('SS and Medicare tax are computed from wages')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await user.type(screen.getByLabelText('Employer'), 'Initech')
    await user.type(screen.getByLabelText('Medicare wages (Box 5)'), '1000')
    await user.type(screen.getByLabelText('Federal withheld (Box 2)'), '100')
    await user.type(screen.getByLabelText('CA withheld (Box 17)'), '-5')
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await user.clear(screen.getByLabelText('CA withheld (Box 17)'))
    await user.type(screen.getByLabelText('CA withheld (Box 17)'), '50')
    await user.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() => expect(ctx.mutations.createTaxPayStub).toHaveBeenCalledWith({ input: { ownerId: 'owner-1', year: 2026, employer: 'Initech', medicareWages: 1000, federalWithheld: 100, stateWithheld: 50 } }))
    await waitFor(() => expect(screen.queryByLabelText('Employer')).not.toBeInTheDocument())
  })

  it('renders read-only cards without the add button, title button or remove', () => {
    render(<TaxesSourcesTab ctx={fakeContext(false)} estimate={sampleEstimate()} masked sub="pay-stubs" />)
    expect(screen.queryByRole('button', { name: 'Add pay stub' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Edit/ })).not.toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'alex Globex' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Remove/ })).not.toBeInTheDocument()
    expect(screen.queryByText('$60,000.00')).not.toBeInTheDocument()
    expect(screen.getAllByText('$••,•••.••').length).toBeGreaterThan(0)
  })
})

describe('pending mutations and focus', () => {
  it('guards the remove button while a removal is pending', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    let release!: () => void
    ctx.mutations.deleteTaxItem.mockReturnValueOnce(new Promise<object>((resolve) => { release = () => resolve({}) }))
    renderItems(ctx)
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    await user.click(screen.getByRole('button', { name: 'Remove Exchange' }))
    expect(ctx.mutations.deleteTaxItem).toHaveBeenCalledTimes(1)
    release()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Remove Exchange' })).toBeEnabled())
  })

  it('leaves focus in another form when a save fails, and restores the draft when the row is reopened', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.updateTaxPayStub)
    render(<TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub="pay-stubs" />)
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 2 — Federal income tax withheld' })[0])
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '24500')
    await user.click(screen.getByRole('button', { name: 'Add pay stub' }))
    await user.type(screen.getByLabelText('Employer'), 'Ini')
    await settle({ error: { message: 'stub is locked' } })
    await user.keyboard('tech')
    expect(screen.getByLabelText('Employer')).toHaveValue('Initech')
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()
    expect(ctx.onEditError).toHaveBeenLastCalledWith('tax-stub-1/box2', 'Acme Corp · Box 2 — Federal income tax withheld: stub is locked')
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 2 — Federal income tax withheld' })[0])
    expect(screen.getByLabelText('Amount')).toHaveValue('24500')
  })

  it('clears a pay stub\'s alerts when the card is removed, even after the draft was discarded', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.updateTaxPayStub.mockResolvedValueOnce({ error: { message: 'stub is locked' } })
    render(<TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub="pay-stubs" />)
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 2 — Federal income tax withheld' })[0])
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '24500{Enter}')
    await waitFor(() => expect(ctx.errors).toEqual({ 'tax-stub-1/box2': 'Acme Corp · Box 2 — Federal income tax withheld: stub is locked' }))
    await user.type(await screen.findByLabelText('Amount'), '{Escape}')
    expect(ctx.errors).not.toEqual({})
    await user.click(screen.getByRole('button', { name: 'Remove Acme Corp' }))
    await waitFor(() => expect(ctx.errors).toEqual({}))
  })

  it('does not re-commit a row being edited in another ledger when a save fails', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settleFirst = heldMutation(ctx.mutations.updateTaxPayStub)
    const settleSecond = heldMutation(ctx.mutations.updateTaxPayStub)
    render(<TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub="pay-stubs" />)
    const [acme, globex] = screen.getAllByRole('button', { name: 'Edit Box 2 — Federal income tax withheld' })
    await user.click(acme)
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '24500')
    await user.click(globex)
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '9500')
    await settleFirst({ error: { message: 'stub is locked' } })
    expect(screen.getAllByLabelText('Amount')).toHaveLength(1)
    expect(screen.getByLabelText('Amount')).toHaveValue('9500')
    expect(ctx.mutations.updateTaxPayStub).toHaveBeenCalledTimes(1)
    await user.click(screen.getByRole('button', { name: 'Add pay stub' }))
    await settleSecond({ error: { message: 'stub is locked' } })
    expect(ctx.mutations.updateTaxPayStub).toHaveBeenCalledTimes(2)
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()
  })

  it('shows Adding… and sends one mutation on a double submit of the pay stub form', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    const settle = heldMutation(ctx.mutations.createTaxPayStub)
    render(<TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub="pay-stubs" />)
    await user.click(screen.getByRole('button', { name: 'Add pay stub' }))
    await user.type(screen.getByLabelText('Employer'), 'Initech')
    await user.type(screen.getByLabelText('Medicare wages (Box 5)'), '10')
    await user.type(screen.getByLabelText('Federal withheld (Box 2)'), '1')
    await user.type(screen.getByLabelText('CA withheld (Box 17)'), '1{Enter}{Enter}')
    expect(await screen.findByRole('button', { name: 'Adding…' })).toBeDisabled()
    expect(ctx.mutations.createTaxPayStub).toHaveBeenCalledTimes(1)
    await settle()
    await waitFor(() => expect(screen.queryByLabelText('Employer')).not.toBeInTheDocument())
  })

  it('shows a server error on the pay stub form and keeps it open', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    ctx.mutations.createTaxPayStub.mockResolvedValueOnce({ error: { message: 'no federal rate table' } })
    render(<TaxesSourcesTab ctx={ctx} estimate={sampleEstimate()} masked={false} sub="pay-stubs" />)
    await user.click(screen.getByRole('button', { name: 'Add pay stub' }))
    await user.type(screen.getByLabelText('Employer'), 'Initech')
    await user.type(screen.getByLabelText('Medicare wages (Box 5)'), '10')
    await user.type(screen.getByLabelText('Federal withheld (Box 2)'), '1')
    await user.type(screen.getByLabelText('CA withheld (Box 17)'), '1{Enter}')
    expect(await screen.findByText('no federal rate table')).toBeInTheDocument()
    expect(screen.getByLabelText('Employer')).toBeInTheDocument()
  })

  it('exposes one tab stop per editable row', () => {
    renderItems()
    const row = screen.getByRole('button', { name: 'Edit Exchange' }).closest('div')!.parentElement!
    expect(row.querySelectorAll('button:not([aria-label^="Remove"])')).toHaveLength(1)
  })

  it('keeps an open form and its draft while the group is collapsed, and restores focus on close', async () => {
    const user = userEvent.setup()
    renderItems()
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[0])
    await user.type(screen.getByLabelText('Description'), 'Ally')
    await user.click(screen.getByRole('button', { name: 'Interest' }))
    expect(screen.getByLabelText('Description')).not.toBeVisible()
    await user.click(screen.getByRole('button', { name: 'Interest' }))
    expect(screen.getByLabelText('Description')).toHaveValue('Ally')
    await user.click(screen.getByLabelText('Description'))
    await user.keyboard('{Escape}')
    expect(screen.getAllByRole('button', { name: 'Add line item' })[0]).toHaveFocus()
  })

  it('shows the busy label and sends one mutation on a double submit', async () => {
    const user = userEvent.setup()
    const ctx = fakeContext()
    let release!: () => void
    ctx.mutations.createTaxItem.mockReturnValueOnce(new Promise<object>((resolve) => { release = () => resolve({}) }))
    renderItems(ctx)
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[0])
    await user.type(screen.getByLabelText('Description'), 'Ally')
    await user.type(screen.getByLabelText('Amount'), '5{Enter}{Enter}')
    expect(await screen.findByRole('button', { name: 'Adding…' })).toBeDisabled()
    expect(ctx.mutations.createTaxItem).toHaveBeenCalledTimes(1)
    release()
    await waitFor(() => expect(screen.queryByLabelText('Description')).not.toBeInTheDocument())
    expect(screen.getAllByRole('button', { name: 'Add line item' })[0]).toHaveFocus()
  })
})
