import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent, { type UserEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { accounts, categories, categoryGroups, rules } from '../../mocks/fixtures'
import { captureMutation } from '../../test/msw'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import { addRuleRow, pickCategory, retype } from '../../test/ruleForm'
import { CreateRuleModal } from './CreateRuleModal'
import { EditRuleModal } from './EditRuleModal'

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

const [, percentRule, fixedRule] = rules
const FOOTNOTE = 'A split rule splits transactions as they sync, once they have posted. It does not change existing transactions; split those by hand.'
const UNSPLIT_NOTE = /fewer than two parts are above zero/

function optionsDot(dialog: HTMLElement, name: string) {
  const button = within(dialog).getByRole('button', { name })
  return within(button.parentElement as HTMLElement).queryByTestId('options-dot')
}

function templateStatus(dialog: HTMLElement) {
  return within(dialog).getAllByRole('status').at(-1) as HTMLElement
}

function previewStatus(dialog: HTMLElement) {
  return within(dialog).getAllByRole('status')[0]
}

async function fillPercentSplit(user: UserEvent, dialog: HTMLElement, firstCategory: [string, RegExp]) {
  await user.click(within(dialog).getByRole('button', { name: 'Split across categories' }))
  await user.click(within(dialog).getByRole('button', { name: 'Add part' }))
  await pickCategory(user, dialog, 'Category for part 1', ...firstCategory)
  await pickCategory(user, dialog, 'Category for the rest', 'util', /utilities/i)
  await user.type(within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' }), '45')
}

describe('split rule form (desktop)', () => {
  it('creates a split rule and never sends applyRetroactively', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    const createRule = captureMutation<Record<string, unknown>>('CreateRule', { createRule: { __typename: 'CreateRulePayload', rule: percentRule } })
    render(<CreateRuleModal accounts={accounts} categoryGroups={categoryGroups} filter={{ merchantPrefix: 'Whole Foods' }} onClose={onClose} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await user.click(within(dialog).getByRole('switch', { name: 'Apply retroactively' }))
    expect(within(dialog).queryByRole('radiogroup', { name: 'How this rule categorizes' })).not.toBeInTheDocument()
    expect(templateStatus(dialog)).toHaveTextContent('Choose at least one change.')
    await user.click(within(dialog).getByRole('button', { name: 'Split across categories' }))

    expect(within(dialog).queryByText(/^A percent is a share of the transaction's amount/)).not.toBeInTheDocument()
    expect(within(dialog).queryByText(/^The amount range tests the transaction's full amount\./)).not.toBeInTheDocument()
    await addRuleRow(user, dialog, 'Add condition', 'Amount')
    expect(within(dialog).getByText(/^The amount range tests the transaction's full amount\./)).toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: 'Remove amount condition' }))
    expect(within(dialog).queryByText(/^Merchant name, tags and hide set here apply to every part\./)).not.toBeInTheDocument()
    await addRuleRow(user, dialog, 'Add change', 'Add tags')
    expect(within(dialog).getByText(/^Merchant name, tags and hide set here apply to every part\./)).toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: 'Remove tags' }))
    expect(within(dialog).queryByRole('switch', { name: 'Apply retroactively' })).not.toBeInTheDocument()
    expect(within(dialog).getByText(FOOTNOTE)).toBeInTheDocument()
    expect(templateStatus(dialog)).toHaveTextContent('A split needs at least two parts. Add one above the rest.')
    expect(within(dialog).getByRole('button', { name: 'Submit rule' })).toBeDisabled()
    expect(previewStatus(dialog)).toHaveTextContent(UNSPLIT_NOTE)

    await user.click(within(dialog).getByRole('button', { name: 'Add part' }))
    expect(templateStatus(dialog)).toHaveTextContent('Choose a category for each part.')
    expect(within(dialog).getAllByText('No category yet')).toHaveLength(2)
    await pickCategory(user, dialog, 'Category for part 1', 'groc', /groceries/i)
    await pickCategory(user, dialog, 'Category for the rest', 'util', /utilities/i)
    expect(templateStatus(dialog)).toHaveTextContent('Every part needs a value other than zero.')

    await user.type(within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' }), '45')
    expect(templateStatus(dialog)).toBeEmptyDOMElement()
    const pattern = within(dialog).getByLabelText('Merchant pattern')
    await user.clear(pattern)
    expect(templateStatus(dialog)).toHaveTextContent('Add a merchant or original name pattern.')
    expect(within(dialog).getByRole('button', { name: 'Submit rule' })).toBeDisabled()
    await user.type(pattern, 'Whole Foods')
    expect(within(dialog).getByRole('button', { name: 'Submit rule' })).toBeEnabled()
    expect(within(dialog).getByText('$45.00')).toBeInTheDocument()
    expect(previewStatus(dialog)).toBeEmptyDOMElement()
    expect(within(dialog).getByText('$55.00')).toBeInTheDocument()
    expect(within(dialog).queryByText(UNSPLIT_NOTE)).not.toBeInTheDocument()

    const sample = within(dialog).getByRole('textbox', { name: 'Sample amount' })
    await retype(user, sample, '$1,250.00')
    expect(within(dialog).getByText('$562.50')).toBeInTheDocument()
    expect(within(dialog).getByText('$687.50')).toBeInTheDocument()
    expect(within(dialog).getByText('$1,250.00')).toBeInTheDocument()
    await retype(user, sample, 'about 40')
    expect(within(dialog).queryByText(/\$\d/)).not.toBeInTheDocument()
    expect(previewStatus(dialog)).toBeEmptyDOMElement()
    await retype(user, sample, '12.30')
    expect(within(dialog).getByText('$5.54')).toBeInTheDocument()
    expect(within(dialog).getByText('$6.76')).toBeInTheDocument()
    expect(within(dialog).getByText('$12.30')).toBeInTheDocument()

    await user.click(within(dialog).getByRole('button', { name: 'Submit rule' }))
    await waitFor(() => expect(createRule.input).toEqual({
      merchantPattern: 'Whole Foods',
      changes: {},
      split: [{ allocation: 'PERCENT', percent: 45, categoryId: '1' }, { allocation: 'REMAINDER', categoryId: '6' }],
    }))
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('saves a new split rule through the stub', async () => {
    const user = userEvent.setup()
    const onCreated = vi.fn()
    render(<CreateRuleModal accounts={accounts} categoryGroups={categoryGroups} filter={{ merchantPrefix: 'Whole Foods' }} onClose={vi.fn()} onCreated={onCreated} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await user.click(within(dialog).getByRole('switch', { name: 'Apply retroactively' }))
    await fillPercentSplit(user, dialog, ['groc', /groceries/i])
    await user.click(within(dialog).getByRole('button', { name: 'Submit rule' }))

    await waitFor(() => expect(onCreated).toHaveBeenCalledOnce())
    expect(rules.at(-1)).toMatchObject({
      id: '8',
      merchantPattern: 'Whole Foods',
      category: null,
      split: [{ allocation: 'PERCENT', percent: 45, category: { id: '1' } }, { allocation: 'REMAINDER', category: { id: '6' } }],
    })
  })

  it('shows the stub\'s rejection and keeps the form open', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    const unknownCategory = { ...categories[0], id: 'gone', name: 'Archived' }
    const groups = [{ ...categoryGroups[0], categories: [...categoryGroups[0].categories, unknownCategory] }, ...categoryGroups.slice(1)]
    render(<CreateRuleModal accounts={accounts} categoryGroups={groups} filter={{ merchantPrefix: 'Whole Foods' }} onClose={onClose} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await fillPercentSplit(user, dialog, ['arch', /archived/i])
    await user.click(within(dialog).getByRole('button', { name: 'Submit rule' }))

    expect(await within(dialog).findByText(/category not found/)).toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()
    expect(rules).toHaveLength(3)
  })

  it('keeps the category side when switching to Split and back', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation<Record<string, unknown>>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: rules[0] } })
    render(<EditRuleModal onClose={vi.fn()} rule={rules[0]} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await user.click(within(dialog).getByRole('switch', { name: 'Apply retroactively' }))
    await user.click(within(dialog).getByRole('button', { name: 'Split across categories' }))
    await user.click(within(dialog).getByRole('button', { name: 'Add part' }))
    await user.type(within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' }), '25')
    await user.click(within(dialog).getByRole('button', { name: 'Use one category' }))

    expect(await within(dialog).findByRole('button', { name: /^Category .*Groceries/ })).toBeInTheDocument()
    expect(within(dialog).getByRole('switch', { name: 'Apply retroactively' })).toBeChecked()
    expect(within(dialog).queryByText(FOOTNOTE)).not.toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: 'Split across categories' }))
    expect(within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' })).toHaveValue(25)

    await user.click(within(dialog).getByRole('button', { name: 'Use one category' }))
    await user.click(within(dialog).getByRole('button', { name: 'Save changes' }))
    await waitFor(() => expect(updateRule.input).toMatchObject({ applyRetroactively: true, changes: { categoryId: '1' } }))
    expect(updateRule.input).not.toHaveProperty('split')
  })

  it('sends no applyRetroactively when a category rule with the toggle on is saved as a split', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation<Record<string, unknown>>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: percentRule } })
    render(<EditRuleModal onClose={vi.fn()} rule={rules[0]} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')
    await within(dialog).findByRole('button', { name: /^Category .*Groceries/ })

    await user.click(within(dialog).getByRole('switch', { name: 'Apply retroactively' }))
    await fillPercentSplit(user, dialog, ['groc', /groceries/i])
    await user.click(within(dialog).getByRole('button', { name: 'Save changes' }))

    await waitFor(() => expect(updateRule.input).toMatchObject({ id: '7', changes: {}, split: [{ percent: 45 }, { allocation: 'REMAINDER' }] }))
    expect(updateRule.input).not.toHaveProperty('applyRetroactively')
  })

  it('turns a split rule into a category rule that follows the Apply retroactively toggle', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation<Record<string, unknown>>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: rules[0] } })
    render(<EditRuleModal onClose={vi.fn()} rule={fixedRule} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await user.click(within(dialog).getByRole('button', { name: 'Use one category' }))
    expect(templateStatus(dialog)).toHaveTextContent('Choose at least one change.')
    expect(within(dialog).getByRole('button', { name: 'Save changes' })).toBeDisabled()
    await pickCategory(user, dialog, 'Category', 'groc', /groceries/i)
    await user.click(within(dialog).getByRole('switch', { name: 'Apply retroactively' }))
    await user.click(within(dialog).getByRole('button', { name: 'Save changes' }))

    await waitFor(() => expect(updateRule.input).toEqual({
      id: '6',
      applyRetroactively: true,
      merchantPattern: 'Employer Direct Deposit',
      amountMin: -1900,
      amountMax: -1700,
      priority: 0,
      changes: { categoryId: '1' },
    }))
  })

  it('still sends the recurring action alongside a split', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation<Record<string, unknown>>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: percentRule } })
    render(<EditRuleModal onClose={vi.fn()} rule={{ ...percentRule, shouldBeRecurring: true }} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await user.click(within(dialog).getByRole('button', { name: 'Save changes' }))

    await waitFor(() => expect(updateRule.input).toEqual({
      id: '5',
      merchantPattern: 'Whole Foods',
      priority: 5,
      changes: { isRecurring: true },
      split: [{ allocation: 'PERCENT', percent: 60, categoryId: '1' }, { allocation: 'REMAINDER', categoryId: '5' }],
    }))
  })

  it('loads a fixed-amount template, marks lines with options and opens one options panel at a time', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation<Record<string, unknown>>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: fixedRule } })
    render(<EditRuleModal onClose={vi.fn()} rule={fixedRule} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    expect(within(dialog).getByRole('button', { name: 'Use one category' })).toBeInTheDocument()
    expect(within(dialog).getByRole('spinbutton', { name: 'Amount for part 1' })).toHaveValue(-2400)
    expect(within(dialog).getByRole('spinbutton', { name: 'Amount for part 2' })).toHaveValue(650)
    expect(within(dialog).getByText('Rest of the amount')).toBeInTheDocument()
    expect(within(dialog).queryByRole('button', { name: 'Remove the rest' })).not.toBeInTheDocument()
    expect(optionsDot(dialog, 'More options for part 1')).not.toBeInTheDocument()
    expect(optionsDot(dialog, 'More options for the rest')).toBeInTheDocument()

    const sample = within(dialog).getByRole('textbox', { name: 'Sample amount' })
    await retype(user, sample, '-1800')
    expect(within(dialog).getByText('-$2,400.00')).toBeInTheDocument()
    expect(within(dialog).getByText('-$50.00')).toBeInTheDocument()
    expect(within(dialog).getByText('-$1,800.00')).toBeInTheDocument()
    await retype(user, sample, '-1750')
    expect(within(dialog).getByText('$0.00')).toHaveClass('text-warning')
    expect(within(dialog).queryByText(UNSPLIT_NOTE)).not.toBeInTheDocument()

    await user.click(within(dialog).getByRole('button', { name: 'More options for the rest' }))
    const restOptions = within(dialog).getByRole('group', { name: 'Options for the rest' })
    expect(within(restOptions).getByRole('textbox', { name: 'Note for the rest' })).toHaveValue('Savings')
    expect(within(restOptions).getByRole('textbox', { name: 'Merchant name for the rest' })).toHaveAttribute('placeholder', 'Same as the rule')
    expect(await within(restOptions).findByRole('checkbox', { name: 'Work' })).toBeChecked()
    expect(within(restOptions).getByRole('switch', { name: 'Hide the rest' })).toBeChecked()

    await user.click(within(dialog).getByRole('button', { name: 'More options for part 1' }))
    expect(within(dialog).queryByRole('group', { name: 'Options for the rest' })).not.toBeInTheDocument()
    const partOptions = within(dialog).getByRole('group', { name: 'Options for part 1' })
    expect(within(partOptions).getByText('Only the rule\'s tags')).toBeInTheDocument()
    await user.type(within(partOptions).getByRole('textbox', { name: 'Merchant name for part 1' }), 'Employer')
    await user.click(within(partOptions).getByRole('checkbox', { name: 'Travel' }))
    expect(within(partOptions).queryByText('Only the rule\'s tags')).not.toBeInTheDocument()
    expect(optionsDot(dialog, 'More options for part 1')).toBeInTheDocument()

    await user.click(within(dialog).getByRole('button', { name: 'Remove part 2' }))
    expect(within(dialog).getByRole('button', { name: 'Add part' })).toHaveFocus()
    await user.click(within(dialog).getByRole('button', { name: 'Save changes' }))
    await waitFor(() => expect(updateRule.input).toMatchObject({
      id: '6',
      changes: {},
      split: [
        { allocation: 'FIXED', amount: -2400, categoryId: '3', merchantName: 'Employer', tagIds: ['tag-2'] },
        { allocation: 'REMAINDER', categoryId: '4', notes: 'Savings', tagIds: ['tag-1'], isHidden: true },
      ],
    }))
    expect(updateRule.input).not.toHaveProperty('applyRetroactively')
  })

  it('rounds a third decimal on Enter as on Save, and a half-typed sample never blocks', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation<{ split: Array<{ percent?: number }> }>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: percentRule } })
    render(<EditRuleModal onClose={vi.fn()} rule={percentRule} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')
    const percent = within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' })

    await retype(user, within(dialog).getByRole('textbox', { name: 'Sample amount' }), '-')
    await retype(user, percent, '12.345')
    expect(within(dialog).getByText('12.35%')).toBeInTheDocument()
    await user.keyboard('{Enter}')
    await waitFor(() => expect(updateRule.input?.split[0].percent).toBe(12.35))

    await retype(user, percent, '1.005')
    expect(within(dialog).getByText('1%')).toBeInTheDocument()
    await user.keyboard('{Enter}')
    await waitFor(() => expect(updateRule.input?.split[0].percent).toBe(1))

    await retype(user, percent, '0.285')
    await user.click(within(dialog).getByRole('button', { name: 'Save changes' }))
    await waitFor(() => expect(updateRule.input?.split[0].percent).toBe(0.28))
    expect(updateRule.calls).toBe(3)
  })

  it('does not submit on Enter while the template has a message', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: percentRule } })
    render(<EditRuleModal onClose={vi.fn()} rule={percentRule} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await retype(user, within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' }), '100')
    await user.keyboard('{Enter}')
    await retype(user, within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' }), '40')
    await user.keyboard('{Enter}')

    await waitFor(() => expect(updateRule.calls).toBe(1))
    expect(updateRule.input).toMatchObject({ split: [{ percent: 40 }, { allocation: 'REMAINDER' }] })
  })

  it('blocks saving while percents reach 100 and keeps the value when a line changes type', async () => {
    const user = userEvent.setup()
    render(<EditRuleModal onClose={vi.fn()} rule={percentRule} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')
    const percent = within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' })
    expect(percent).toHaveValue(60)
    expect(within(dialog).getByText('60%')).toBeInTheDocument()

    await retype(user, percent, '100')
    expect(templateStatus(dialog)).toHaveTextContent('Percent parts must total less than 100, so the rest gets something.')
    expect(within(dialog).getByRole('button', { name: 'Save changes' })).toBeDisabled()
    expect(within(dialog).getByText(UNSPLIT_NOTE)).toBeInTheDocument()

    const amountType = within(dialog).getByRole('radiogroup', { name: 'Amount type' })
    expect(within(amountType).getByRole('radio', { name: 'Percent of the amount' })).toBeChecked()
    await user.click(within(amountType).getByRole('radio', { name: 'Fixed amount' }))
    expect(within(dialog).getByRole('spinbutton', { name: 'Amount for part 1' })).toHaveValue(100)
    expect(within(dialog).getByText('fixed')).toBeInTheDocument()
    expect(templateStatus(dialog)).toBeEmptyDOMElement()
  })
})
