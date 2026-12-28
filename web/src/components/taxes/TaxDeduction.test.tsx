import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { owners } from '../../mocks/fixtures'
import { sampleEstimate } from '../../mocks/taxFixtures'
import { fakeTaxContext, heldMutation } from '../../test/taxContext'
import type { DeductionMethod, FederalTaxComputation, ItemizedDeductionCategory, TaxDeductionGroup, TaxEstimate } from '../../types/graphql'
import { TaxLedger } from './TaxLedger'
import { deductionRow, type DeductionSource } from './taxDeductionRows'
import { LEDGER_TEMPLATES } from './taxLedgerRows'

function sourceOf(estimate: TaxEstimate): DeductionSource {
  return { federal: estimate.computation!.federal, rates: estimate.rates!.federal, deductions: estimate.deductions }
}

function estimateWith(federal: Partial<FederalTaxComputation> = {}) {
  const estimate = sampleEstimate()
  Object.assign(estimate.computation!.federal, federal)
  return estimate
}

function withCategory(estimate: TaxEstimate, group: TaxDeductionGroup, changes: Partial<ItemizedDeductionCategory>) {
  const { itemized } = estimate.computation!.federal
  itemized.categories = itemized.categories.map((category) => category.group === group ? { ...category, ...changes } : category)
  return estimate
}

function itemized(method: DeductionMethod = 'ITEMIZED') {
  return estimateWith({ deductionMethod: method, deduction: method === 'ITEMIZED' ? 31649.5 : 16100 })
}

function renderDeduction(estimate = itemized(), ctx = fakeTaxContext(), masked = false) {
  const ledger = (current: TaxEstimate) => <TaxLedger columns={['Amount']} editing={{ dataVersion: current, scope: 'federal', onError: ctx.onEditError }} gridTemplate={LEDGER_TEMPLATES.single} labelColumn="Line" masked={masked} rows={[deductionRow(sourceOf(current), ctx)]} />
  const { rerender } = render(ledger(estimate))
  return Object.assign(ctx, { refetched: (current: TaxEstimate) => rerender(ledger(current)) })
}

function method(name: 'Standard' | 'Itemized') {
  return within(screen.getByRole('radiogroup', { name: 'Deduction method' })).getByRole('radio', { name })
}

describe('deductionRow', () => {
  it('orders derived lines, items and limit lines by category, each with its chip', () => {
    const row = deductionRow(sourceOf(itemized()), fakeTaxContext())
    expect(row.children.map(({ key, label, chip, note, muted, cells }) => [key, chip, label, note, cells[0]?.value, muted])).toEqual([
      ['derived-withheld', 'SALT', 'CA income tax withheld', 'from pay stubs', '$12,000.00', undefined],
      ['derived-sdi', 'SALT', 'CA SDI', 'from pay stubs', '$2,340.00', undefined],
      ['tax-deduction-1', 'SALT', 'County property tax', undefined, '$6,000.00', undefined],
      ['tax-deduction-2', 'Mortgage', 'Home loan interest', undefined, '$11,000.00', undefined],
      ['tax-deduction-3', 'Charity', 'Food bank', undefined, '$1,200.00', undefined],
      ['limit-CHARITABLE_GIFT', 'Charity', 'Less 0.5% of AGI', undefined, '-$890.50', true],
    ])
    expect(row.children.filter((line) => line.edit).map((line) => line.key)).toEqual(['tax-deduction-1', 'tax-deduction-2', 'tax-deduction-3'])
    expect(row.value).toBe('-$31,649.50')
  })

  it('shows each derived line only when its amount is above zero', () => {
    const none = itemized()
    Object.assign(none.computation!.federal.itemized, { stateWithheld: 0, stateDisabilityInsurance: 0 })
    expect(deductionRow(sourceOf(none), fakeTaxContext()).children.map((line) => line.key)).toEqual(['tax-deduction-1', 'tax-deduction-2', 'tax-deduction-3', 'limit-CHARITABLE_GIFT'])
    const estimated = itemized()
    Object.assign(estimated.computation!.federal.itemized, { stateDisabilityInsurance: 0, stateEstimatedPayments: 750 })
    expect(deductionRow(sourceOf(estimated), fakeTaxContext()).children.slice(0, 2).map(({ key, label, note, chip, edit }) => [key, label, note, chip, edit])).toEqual([
      ['derived-withheld', 'CA income tax withheld', 'from pay stubs', 'SALT', undefined],
      ['derived-estimated', 'CA estimated payments', 'from estimated payments', 'SALT', undefined],
    ])
  })

  it('groups lines by category in enum order whatever order they were entered in', () => {
    const estimate = itemized()
    estimate.deductions = [...estimate.deductions].reverse()
    estimate.deductions.push({ ...estimate.deductions[0], id: 'tax-deduction-8', group: 'OTHER', name: 'Safe deposit box', amount: 60 }, { ...estimate.deductions[0], id: 'tax-deduction-9', group: 'STATE_LOCAL_TAX', name: 'Vehicle fee', amount: 310 })
    expect(deductionRow(sourceOf(estimate), fakeTaxContext()).children.filter((line) => line.edit).map((line) => [line.chip, line.label])).toEqual([
      ['SALT', 'County property tax'], ['SALT', 'Vehicle fee'], ['Mortgage', 'Home loan interest'], ['Charity', 'Food bank'], ['Other', 'Safe deposit box'],
    ])
  })

  it('builds a limit line for each negative adjustment from the returned cap and rates', () => {
    const estimate = withCategory(withCategory(withCategory(itemized(), 'STATE_LOCAL_TAX', { limitAdjustment: -340 }), 'MEDICAL_EXPENSE', { limitAdjustment: -125 }), 'CHARITABLE_GIFT', { limitAdjustment: 0 })
    estimate.computation!.federal.itemized.saltCap = 25000
    const limits = deductionRow(sourceOf(estimate), fakeTaxContext()).children.filter((line) => line.muted)
    expect(limits.map((line) => [line.chip, line.label, line.cells[0]?.value])).toEqual([
      ['SALT', 'Above the $25,000 cap', '-$340.00'],
      ['Medical', 'Less 7.5% of AGI', '-$125.00'],
    ])
  })

  it.each([
    ['STANDARD', 21000, { text: 'Itemizing would deduct $4,900 more', tone: 'neutral' }],
    ['STANDARD', 16100.6, { text: 'Itemizing would deduct $1 more', tone: 'neutral' }],
    ['STANDARD', 16100.4, undefined],
    ['STANDARD', 16100, undefined],
    ['STANDARD', 15600, undefined],
    ['ITEMIZED', 21000, { text: '$4,900 more than standard', tone: 'muted' }],
    ['ITEMIZED', 16100, { text: '$0 more than standard', tone: 'muted' }],
    ['ITEMIZED', 16099.6, { text: '$0 more than standard', tone: 'muted' }],
    ['ITEMIZED', 16099.4, { text: 'Standard is $1 higher', tone: 'warning' }],
    ['ITEMIZED', 15600, { text: 'Standard is $500 higher', tone: 'warning' }],
  ] as const)('hints for %s with an itemized total of %d by the whole-dollar difference', (deductionMethod, total, hint) => {
    const estimate = estimateWith({ deductionMethod })
    estimate.computation!.federal.itemized.total = total
    expect(deductionRow(sourceOf(estimate), fakeTaxContext()).hint).toEqual(hint)
  })

  it('reports an unknown category instead of adding a line', async () => {
    const ctx = fakeTaxContext()
    const { add } = deductionRow(sourceOf(itemized()), ctx)
    expect(await add!.onSubmit({ text: { group: 'GIFTS', name: '' }, amount: { amount: 5 } })).toEqual({ error: { message: 'Unknown category GIFTS' } })
    expect(ctx.mutations.createTaxDeduction).not.toHaveBeenCalled()
  })

  it.each([['STANDARD', 'Standard deduction'], ['ITEMIZED', 'Itemized deductions']] as const)('labels a read-only %s row and leaves out the switch, hint, edits and add row', (deductionMethod, label) => {
    const row = deductionRow(sourceOf(estimateWith({ deductionMethod })), fakeTaxContext(false))
    expect(row).toMatchObject({ label, method: deductionMethod })
    expect(row.hint ?? row.onMethodChange ?? row.add).toBeUndefined()
    expect(row.children.some((line) => line.edit || line.onRemove)).toBe(false)
  })
})

describe('TaxLedger deduction row', () => {
  it('hides the lines and the caret on Standard and shows the comparison hint', () => {
    renderDeduction(itemized('STANDARD'))
    expect(screen.getByText('Deduction')).toBeInTheDocument()
    expect(method('Standard')).toBeChecked()
    expect(screen.getByText('Itemizing would deduct $15,550 more')).toHaveClass('text-text-2')
    expect(screen.getByText('-$16,100.00')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Itemized line items' })).not.toBeInTheDocument()
    expect(screen.queryByText('Food bank')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Add line item' })).not.toBeInTheDocument()
  })

  it('saves the method once, shows the pending choice disabled, and follows the refetched estimate', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const settle = heldMutation(ctx.mutations.setTaxDeductionMethod)
    const view = renderDeduction(itemized('STANDARD'), ctx)
    await user.click(method('Standard'))
    expect(ctx.mutations.setTaxDeductionMethod).not.toHaveBeenCalled()
    await user.click(method('Itemized'))
    expect(ctx.mutations.setTaxDeductionMethod.mock.calls).toEqual([[{ input: { ownerId: 'owner-1', year: 2026, method: 'ITEMIZED' } }]])
    expect(method('Itemized')).toBeChecked()
    expect(method('Itemized')).toHaveAttribute('aria-disabled', 'true')
    expect(method('Standard')).toHaveAttribute('aria-disabled', 'true')
    expect(screen.getByText('-$16,100.00')).toBeInTheDocument()
    expect(screen.queryByText('Food bank')).not.toBeInTheDocument()
    await user.click(method('Standard'))
    await settle()
    expect(method('Itemized')).toBeChecked()
    expect(method('Standard')).toHaveAttribute('aria-disabled', 'true')
    await user.click(method('Standard'))
    expect(ctx.mutations.setTaxDeductionMethod).toHaveBeenCalledTimes(1)

    view.refetched(itemized())
    expect(method('Itemized')).toBeChecked()
    expect(method('Standard')).not.toHaveAttribute('aria-disabled')
    expect(screen.getByText('-$31,649.50')).toBeInTheDocument()
    expect(screen.getByText('$15,550 more than standard')).toHaveClass('text-text-muted')
    expect(screen.getByText('Food bank')).toBeInTheDocument()
  })

  it('returns to the server method and reports the failure', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const settle = heldMutation(ctx.mutations.setTaxDeductionMethod)
    renderDeduction(itemized('STANDARD'), ctx)
    await user.click(method('Itemized'))
    expect(method('Itemized')).toBeChecked()
    await settle({ error: { message: 'profile is locked' } })
    expect(method('Standard')).toBeChecked()
    expect(method('Itemized')).not.toHaveAttribute('aria-disabled')
    expect(ctx.errors).toEqual({ 'federal/deduction': 'Deduction method: profile is locked' })
    await user.click(method('Itemized'))
    expect(ctx.errors).toEqual({})
  })

  it('keeps keyboard focus on the switch through a save, its refetch and a failed save', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const settle = heldMutation(ctx.mutations.setTaxDeductionMethod)
    const view = renderDeduction(itemized('STANDARD'), ctx)
    method('Itemized').focus()
    await user.keyboard('{Enter}')
    expect(method('Itemized')).toHaveFocus()
    expect(method('Itemized')).toBeEnabled()
    expect(method('Itemized').closest('[aria-busy]')).toHaveAttribute('aria-busy', 'true')
    await user.keyboard('{Enter}')
    await user.tab({ shift: true })
    await user.keyboard(' ')
    expect(ctx.mutations.setTaxDeductionMethod).toHaveBeenCalledTimes(1)
    await user.tab()
    await settle()
    view.refetched(itemized())
    expect(method('Itemized')).toHaveFocus()
    expect(method('Itemized').closest('[aria-busy]')).toBeNull()

    const fail = heldMutation(ctx.mutations.setTaxDeductionMethod)
    await user.tab({ shift: true })
    await user.keyboard(' ')
    expect(ctx.mutations.setTaxDeductionMethod).toHaveBeenLastCalledWith({ input: { ownerId: 'owner-1', year: 2026, method: 'STANDARD' } })
    await fail({ error: { message: 'profile is locked' } })
    expect(method('Standard')).toHaveFocus()
    expect(method('Itemized')).toBeChecked()
  })

  it('reopens collapsed lines and drops an open add draft when the method changes', async () => {
    const user = userEvent.setup()
    const view = renderDeduction()
    await user.click(screen.getByRole('button', { name: 'Add line item' }))
    await user.type(screen.getByLabelText('Description'), 'Vehicle fee')
    await user.click(screen.getByRole('button', { name: 'Itemized line items' }))
    expect(screen.getByRole('button', { name: 'Itemized line items' })).toHaveAttribute('aria-expanded', 'false')
    await user.click(method('Standard'))
    view.refetched(itemized('STANDARD'))
    await user.click(method('Itemized'))
    view.refetched(itemized())
    expect(screen.getByRole('button', { name: 'Itemized line items' })).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByText('Food bank')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Add line item' })).toBeInTheDocument()
    expect(screen.queryByLabelText('Description')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Add line item' }))
    expect(screen.getByLabelText('Description')).toHaveValue('')
  })

  it('shows each line under its own owner on a joint estimate and adds new lines for the selected owner', async () => {
    const user = userEvent.setup()
    const estimate = itemized()
    estimate.deductions.push({ ...estimate.deductions[0], id: 'tax-deduction-9', owner: owners[1], group: 'CHARITABLE_GIFT', name: 'Animal shelter', amount: 300 })
    const ctx = renderDeduction(estimate)
    const ownerOf = (line: string) => within(screen.getByRole('button', { name: `Edit ${line}` }).parentElement!).getByRole('img')
    expect(ownerOf('Food bank')).toHaveAccessibleName('alex')
    expect(ownerOf('Animal shelter')).toHaveAccessibleName('sam')
    expect(within(screen.getByText('CA SDI').parentElement!).queryByRole('img')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Add line item' }))
    await user.type(screen.getByLabelText('Amount'), '45{Enter}')
    await waitFor(() => expect(ctx.mutations.createTaxDeduction).toHaveBeenCalledWith({ input: { ownerId: 'owner-1', year: 2026, group: 'STATE_LOCAL_TAX', name: 'Property and other state and local taxes', amount: 45 } }))
  })

  it('keeps collapsed lines hidden while a change to Standard is saved, and after it fails', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const settle = heldMutation(ctx.mutations.setTaxDeductionMethod)
    renderDeduction(itemized(), ctx)
    await user.click(screen.getByRole('button', { name: 'Add line item' }))
    await user.type(screen.getByLabelText('Description'), 'Vehicle fee')
    await user.click(screen.getByRole('button', { name: 'Itemized line items' }))
    await user.click(method('Standard'))
    expect(method('Standard')).toBeChecked()
    expect(screen.queryByText('Food bank')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Add line item' })).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Description')).not.toBeInTheDocument()
    await settle({ error: { message: 'profile is locked' } })
    expect(method('Itemized')).toBeChecked()
    expect(screen.getByRole('button', { name: 'Itemized line items' })).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText('Food bank')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Itemized line items' }))
    expect(screen.getByRole('button', { name: 'Add line item' })).toBeInTheDocument()
  })

  it('leaves the lines inert while a method change is being saved', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const settle = heldMutation(ctx.mutations.setTaxDeductionMethod)
    const view = renderDeduction(itemized(), ctx)
    await user.click(method('Standard'))
    expect(screen.getByText('Food bank')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^(Edit|Remove|Add) / })).not.toBeInTheDocument()
    await user.click(screen.getByText('Food bank'))
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    await settle()
    await user.click(screen.getByText('Food bank'))
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    view.refetched(itemized('STANDARD'))
    expect(screen.queryByText('Food bank')).not.toBeInTheDocument()
  })

  it('stays locked through a refetch that still carries the old method after the save settled', async () => {
    const user = userEvent.setup()
    const view = renderDeduction()
    await user.click(method('Standard'))
    view.refetched(itemized())
    expect(method('Standard')).toBeChecked()
    expect(method('Itemized')).toHaveAttribute('aria-disabled', 'true')
    expect(screen.getByText('Food bank')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^(Edit|Remove|Add) / })).not.toBeInTheDocument()
    view.refetched(itemized('STANDARD'))
    expect(method('Itemized')).not.toHaveAttribute('aria-disabled')
    expect(screen.queryByText('Food bank')).not.toBeInTheDocument()
    await user.click(method('Itemized'))
    view.refetched(itemized())
    expect(screen.getByRole('button', { name: 'Edit Food bank' })).toBeInTheDocument()
  })

  it('does not reopen a line whose save failed while the lines were hidden', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const failUpdate = heldMutation(ctx.mutations.updateTaxDeduction)
    const view = renderDeduction(itemized(), ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '1350{Enter}')
    await user.click(method('Standard'))
    view.refetched(itemized('STANDARD'))
    method('Standard').blur()
    expect(document.body).toHaveFocus()
    await failUpdate({ error: { message: 'line is locked' } })
    expect(ctx.errors).toEqual({ 'federal/tax-deduction-3': 'Food bank: line is locked' })
    method('Itemized').focus()
    await user.keyboard('{Enter}')
    view.refetched(itemized())
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    expect(method('Itemized')).toHaveFocus()
    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    expect(screen.getByLabelText('Amount')).toHaveValue('1350')
  })

  it('opens no line by itself and keeps focus on the switch after Itemized, Standard, Itemized', async () => {
    const user = userEvent.setup()
    const view = renderDeduction()
    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    await user.type(screen.getByLabelText('Amount'), '5')
    method('Standard').focus()
    await user.keyboard('{Enter}')
    view.refetched(itemized('STANDARD'))
    await user.tab()
    await user.keyboard('{Enter}')
    view.refetched(itemized())
    expect(screen.getByRole('button', { name: 'Edit Food bank' })).toBeInTheDocument()
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    expect(method('Itemized')).toHaveFocus()
  })

  it('ignores a refetch that still carries the old method while the change is being saved', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const settle = heldMutation(ctx.mutations.setTaxDeductionMethod)
    const view = renderDeduction(itemized('STANDARD'), ctx)
    await user.click(method('Itemized'))
    view.refetched(itemized('STANDARD'))
    expect(method('Itemized')).toBeChecked()
    expect(method('Standard')).toHaveAttribute('aria-disabled', 'true')
    await settle()
    expect(method('Itemized')).toBeChecked()
    expect(method('Standard')).toHaveAttribute('aria-disabled', 'true')
    view.refetched(itemized())
    expect(method('Standard')).not.toHaveAttribute('aria-disabled')
    expect(screen.getByText('Food bank')).toBeInTheDocument()
  })

  it('reopens the edit row with the chosen category when moving a line fails', async () => {
    const user = userEvent.setup()
    const ctx = fakeTaxContext()
    const settle = heldMutation(ctx.mutations.updateTaxDeduction)
    renderDeduction(itemized(), ctx)
    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    await user.selectOptions(screen.getByLabelText('Category'), 'Medical and dental')
    await user.keyboard('{Enter}')
    expect(screen.queryByLabelText('Category')).not.toBeInTheDocument()
    await settle({ error: { message: 'line is locked' } })
    expect(screen.getByLabelText('Category')).toHaveValue('MEDICAL_EXPENSE')
    expect(ctx.errors).toEqual({ 'federal/tax-deduction-3': 'Food bank: line is locked' })
    await user.keyboard('{Enter}')
    expect(ctx.mutations.updateTaxDeduction.mock.calls[1]).toStrictEqual([{ input: { id: 'tax-deduction-3', group: 'MEDICAL_EXPENSE', name: undefined, amount: undefined } }])
  })

  it('collapses and reopens the lines from the caret', async () => {
    const user = userEvent.setup()
    renderDeduction()
    const caret = screen.getByRole('button', { name: 'Itemized line items' })
    expect(caret).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByText('CA income tax withheld')).toBeInTheDocument()
    expect(screen.getByText('Less 0.5% of AGI')).toHaveClass('text-text-muted')
    expect(screen.queryByRole('button', { name: 'Edit CA SDI' })).not.toBeInTheDocument()
    await user.click(caret)
    expect(caret).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText('CA income tax withheld')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Add line item' })).not.toBeInTheDocument()
    await user.click(caret)
    expect(screen.getByText('Food bank')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Add line item' })).toBeInTheDocument()
  })

  it('commits only the changed fields on blur', async () => {
    const user = userEvent.setup()
    const ctx = renderDeduction()
    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    expect(screen.getByLabelText('Line')).toHaveFocus()
    expect(screen.getByLabelText('Category')).toHaveValue('CHARITABLE_GIFT')
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '1,350')
    await user.click(screen.getByText('Deduction'))
    expect(ctx.mutations.updateTaxDeduction.mock.calls).toStrictEqual([[{ input: { id: 'tax-deduction-3', group: undefined, name: undefined, amount: 1350 } }]])
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()
  })

  it('moves a line with a category-only change', async () => {
    const user = userEvent.setup()
    const ctx = renderDeduction()
    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    await user.selectOptions(screen.getByLabelText('Category'), 'Other deductions')
    expect(ctx.mutations.updateTaxDeduction).not.toHaveBeenCalled()
    await user.click(screen.getByText('Deduction'))
    expect(ctx.mutations.updateTaxDeduction.mock.calls).toStrictEqual([[{ input: { id: 'tax-deduction-3', group: 'OTHER', name: undefined, amount: undefined } }]])
  })

  it('keeps the old amount when the new one is negative, and discards on Escape', async () => {
    const user = userEvent.setup()
    const ctx = renderDeduction()
    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '-40{Enter}')
    expect(screen.queryByLabelText('Amount')).not.toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Edit Food bank' }))
    await user.type(screen.getByLabelText('Line'), ' drive')
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '-40{Enter}')
    expect(ctx.mutations.updateTaxDeduction.mock.calls).toStrictEqual([[{ input: { id: 'tax-deduction-3', group: undefined, name: 'Food bank drive', amount: undefined } }]])

    await user.click(screen.getByRole('button', { name: 'Edit Home loan interest' }))
    await user.type(screen.getByLabelText('Amount'), '9{Escape}')
    expect(screen.getByRole('button', { name: 'Edit Home loan interest' })).toHaveFocus()
    expect(ctx.mutations.updateTaxDeduction).toHaveBeenCalledTimes(1)
  })

  it('commits on Enter and returns focus to the edit button', async () => {
    const user = userEvent.setup()
    const ctx = renderDeduction()
    await user.click(screen.getByText('$11,000.00'))
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '11250{Enter}')
    expect(ctx.mutations.updateTaxDeduction).toHaveBeenCalledWith({ input: { id: 'tax-deduction-2', amount: 11250 } })
    expect(screen.getByRole('button', { name: 'Edit Home loan interest' })).toHaveFocus()
  })

  it('removes a line', async () => {
    const user = userEvent.setup()
    const ctx = renderDeduction()
    await user.click(screen.getByRole('button', { name: 'Remove County property tax' }))
    await waitFor(() => expect(ctx.mutations.deleteTaxDeduction).toHaveBeenCalledWith({ input: { id: 'tax-deduction-1' } }))
    expect(screen.queryByRole('button', { name: 'Remove CA SDI' })).not.toBeInTheDocument()
  })

  it('adds a line for the selected owner, with the category name when the description is blank', async () => {
    const user = userEvent.setup()
    const ctx = renderDeduction()
    await user.click(screen.getByRole('button', { name: 'Add line item' }))
    expect(screen.getByLabelText('Category')).toHaveValue('STATE_LOCAL_TAX')
    expect(screen.getByText('Enter the amount paid. Caps and floors are applied for you.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await user.type(screen.getByLabelText('Amount'), '-5')
    expect(screen.getByRole('button', { name: 'Add' })).toBeDisabled()
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '0')
    expect(screen.getByRole('button', { name: 'Add' })).toBeEnabled()
    await user.selectOptions(screen.getByLabelText('Category'), 'Medical and dental')
    await user.type(screen.getByLabelText('Amount'), '{Enter}')
    await waitFor(() => expect(ctx.mutations.createTaxDeduction).toHaveBeenCalledWith({ input: { ownerId: 'owner-1', year: 2026, group: 'MEDICAL_EXPENSE', name: 'Medical and dental', amount: 0 } }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Add line item' })).toHaveFocus())

    await user.click(screen.getByRole('button', { name: 'Add line item' }))
    await user.type(screen.getByLabelText('Description'), 'Vehicle fee')
    await user.type(screen.getByLabelText('Amount'), '310{Enter}')
    await waitFor(() => expect(ctx.mutations.createTaxDeduction).toHaveBeenLastCalledWith({ input: { ownerId: 'owner-1', year: 2026, group: 'STATE_LOCAL_TAX', name: 'Vehicle fee', amount: 310 } }))
  })

  it('keeps the switch, remove and add but no edit rows, and hides the hint and cap amounts, while amounts are masked', async () => {
    const user = userEvent.setup()
    const estimate = withCategory(itemized(), 'STATE_LOCAL_TAX', { limitAdjustment: -340 })
    estimate.computation!.federal.itemized.saltCap = 25000
    const ctx = renderDeduction(estimate, fakeTaxContext(), true)
    expect(screen.getByText('$••,••• more than standard')).toBeInTheDocument()
    expect(screen.queryByText('$15,550 more than standard')).not.toBeInTheDocument()
    expect(screen.getByText('Above the $••,••• cap')).toBeInTheDocument()
    expect(screen.queryByText(/25,000/)).not.toBeInTheDocument()
    expect(screen.getByText('Less 0.5% of AGI')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Remove Food bank' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Add line item' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Edit / })).not.toBeInTheDocument()
    await user.click(screen.getByText('Food bank'))
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    await user.click(method('Standard'))
    expect(ctx.mutations.setTaxDeductionMethod).toHaveBeenCalledTimes(1)
  })

  it('shows a read-only session the lines without a switch, hint, edit, remove or add', () => {
    renderDeduction(itemized(), fakeTaxContext(false))
    expect(screen.getByText('Itemized deductions')).toBeInTheDocument()
    expect(screen.queryByRole('radiogroup')).not.toBeInTheDocument()
    expect(screen.queryByText(/more than standard/)).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Itemized line items' })).toBeInTheDocument()
    expect(screen.getByText('Food bank')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^(Edit|Remove|Add) / })).not.toBeInTheDocument()
  })
})
