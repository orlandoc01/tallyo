import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { accounts, categoryGroups, rules } from '../../mocks/fixtures'
import { graphql, HttpResponse } from 'msw'
import { server } from '../../mocks/server'
import { captureMutation, deferred } from '../../test/msw'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import { CreateRuleModal } from './CreateRuleModal'
import { EditRuleModal } from './EditRuleModal'

vi.mock('../../hooks/useIsMobile', () => ({ useIsMobile: () => true }))
vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

function footerStatus(sheet: HTMLElement) {
  return within(sheet).getAllByRole('status').at(-1) as HTMLElement
}

describe('RuleSheet', () => {
  it('creates a rule from the Filters and Changes tabs', async () => {
    const user = userEvent.setup()
    const onCreated = vi.fn()
    const onClose = vi.fn()
    const createRule = captureMutation<Record<string, unknown>>('CreateRule', { createRule: { __typename: 'CreateRulePayload', rule: rules[0] } })
    render(<CreateRuleModal accounts={accounts} categoryGroups={categoryGroups} filter={{ merchantPrefix: 'Target' }} onClose={onClose} onCreated={onCreated} />, { wrapper: GraphqlTestProvider })

    const sheet = screen.getByRole('dialog', { name: 'Create rule' })
    expect(within(sheet).queryByRole('button', { name: 'Close filters' })).not.toBeInTheDocument()
    expect(within(sheet).getByRole('button', { name: /^merchant pattern/i })).toHaveTextContent('Target')
    expect(within(sheet).queryByRole('button', { name: /^priority/i })).not.toBeInTheDocument()
    expect(within(sheet).getByRole('button', { name: 'Submit rule' })).toBeDisabled()

    await user.click(within(sheet).getByRole('button', { name: /^accounts/i }))
    await user.click(within(sheet).getByRole('checkbox', { name: /^checking/i }))
    expect(within(sheet).getByRole('button', { name: /^accounts/i })).toHaveTextContent('1 selected')

    await user.click(within(sheet).getByRole('tab', { name: 'Changes' }))
    expect(within(sheet).queryByRole('button', { name: /^merchant pattern/i })).not.toBeInTheDocument()
    await user.click(within(sheet).getByRole('button', { name: /^category/i }))
    await user.click(within(sheet).getByRole('radio', { name: 'Groceries' }))
    await user.click(within(sheet).getByRole('button', { name: /^tags/i }))
    await user.click(await within(sheet).findByRole('checkbox', { name: 'Travel' }))
    await user.click(within(sheet).getByRole('switch', { name: 'Apply retroactively' }))
    await user.click(within(sheet).getByRole('button', { name: 'Submit rule' }))

    await waitFor(() => expect(createRule.input).toEqual({
      applyRetroactively: true,
      merchantPattern: 'Target',
      accountIds: [accounts[0].id],
      changes: { categoryId: '1', tagIds: ['tag-2'] },
    }))
    expect(onCreated).toHaveBeenCalledOnce()
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('edits a rule with priority and deletes it after a second tap', async () => {
    const user = userEvent.setup()
    const onUpdated = vi.fn()
    const onDeleted = vi.fn()
    const onClose = vi.fn()
    const updateRule = captureMutation<Record<string, unknown>>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: rules[0] } })
    const deleteRule = captureMutation('DeleteRule', { deleteRule: { __typename: 'DeleteRulePayload', success: true } })
    render(<EditRuleModal onClose={onClose} onDeleted={onDeleted} onUpdated={onUpdated} rule={rules[0]} />, { wrapper: GraphqlTestProvider })

    const sheet = screen.getByRole('dialog', { name: 'Edit rule' })
    expect(within(sheet).getByRole('button', { name: /^priority/i })).toHaveTextContent('10')
    await user.click(within(sheet).getByRole('button', { name: /^priority/i }))
    const priority = within(sheet).getByRole('spinbutton', { name: 'Priority' })
    await user.clear(priority)
    await user.type(priority, '5')
    await user.click(within(sheet).getByRole('button', { name: 'Save changes' }))
    await waitFor(() => expect(updateRule.input).toMatchObject({ id: '7', priority: 5, applyRetroactively: false, changes: { categoryId: '1' } }))
    expect(onUpdated).toHaveBeenCalledOnce()

    await user.click(within(sheet).getByRole('button', { name: 'Delete rule' }))
    expect(deleteRule.called).toBe(false)
    await user.click(within(sheet).getByRole('button', { name: 'Tap again to confirm' }))
    await waitFor(() => expect(deleteRule.variables).toEqual({ id: '7' }))
    expect(onDeleted).toHaveBeenCalledOnce()
  })

  it('edits a split rule: no Apply retroactively, the footnote, and a message that blocks saving', async () => {
    const user = userEvent.setup()
    const updateRule = captureMutation<Record<string, unknown>>('UpdateRule', { updateRule: { __typename: 'UpdateRulePayload', rule: rules[1] } })
    render(<EditRuleModal onClose={vi.fn()} rule={rules[1]} />, { wrapper: GraphqlTestProvider })
    const sheet = screen.getByRole('dialog', { name: 'Edit rule' })

    expect(within(sheet).getByText(/^The amount range tests the transaction's full amount\./)).toBeInTheDocument()
    await user.click(within(sheet).getByRole('tab', { name: 'Changes' }))
    expect(within(sheet).getByRole('radio', { name: 'Split' })).toBeChecked()
    expect(within(sheet).getByText('A split rule divides each matching transaction into parts as it syncs.')).toBeInTheDocument()
    expect(within(sheet).getByText('Part 1')).toBeInTheDocument()
    expect(within(sheet).getByText('Rest of the amount')).toBeInTheDocument()
    expect(within(sheet).queryByRole('switch', { name: 'Apply retroactively' })).not.toBeInTheDocument()
    expect(within(sheet).getByText(/^A split rule splits transactions as they sync, once they have posted\./)).toBeInTheDocument()
    expect(within(sheet).getByText(/^Merchant name, tags and hide set here apply to every part\./)).toBeInTheDocument()
    expect(within(sheet).queryByRole('button', { name: 'Remove the rest' })).not.toBeInTheDocument()

    const percent = within(sheet).getByRole('spinbutton', { name: 'Percent for part 1' })
    await user.clear(percent)
    await user.type(percent, '100')
    expect(footerStatus(sheet)).toHaveTextContent('Percent parts must total less than 100, so the rest gets something.')
    expect(within(sheet).getByRole('button', { name: 'Save changes' })).toBeDisabled()
    await user.clear(percent)
    await user.type(percent, '45.5')
    expect(footerStatus(sheet)).toBeEmptyDOMElement()

    await user.click(within(sheet).getByRole('button', { name: /^Category for the rest/ }))
    await user.click(await within(sheet).findByRole('radio', { name: 'Utilities' }))
    expect(within(sheet).queryByRole('radio', { name: 'Utilities' })).not.toBeInTheDocument()

    const options = within(sheet).getByRole('button', { name: 'More options for part 1' })
    expect(options).toHaveTextContent('Options')
    expect(within(options.parentElement!).queryByTestId('options-dot')).not.toBeInTheDocument()
    await user.click(options)
    const panel = within(sheet).getByRole('group', { name: 'Options for part 1' })
    expect(within(panel).getByRole('button', { name: /^Tags/ })).toHaveTextContent('Only the rule\'s tags')
    await user.type(within(panel).getByPlaceholderText('Merchant name (same as the rule)'), 'Whole Foods')
    await user.type(within(panel).getByPlaceholderText('Note (optional)'), 'weekly')
    await user.click(within(panel).getByRole('button', { name: /^Tags/ }))
    await user.click(await within(panel).findByRole('checkbox', { name: 'Travel' }))
    expect(within(panel).getByRole('button', { name: /^Tags/ })).toHaveTextContent('Travel')
    await user.click(within(panel).getByRole('switch', { name: 'Hide part 1' }))
    expect(within(options.parentElement!).getByTestId('options-dot')).toBeInTheDocument()

    await user.click(within(sheet).getByRole('button', { name: 'Add part' }))
    expect(footerStatus(sheet)).toHaveTextContent('Choose a category for each part.')
    await user.click(within(sheet).getByRole('button', { name: 'Remove part 2' }))
    expect(within(sheet).getByRole('button', { name: 'Add part' })).toHaveFocus()

    await user.click(within(sheet).getByRole('button', { name: 'Save changes' }))
    await waitFor(() => expect(updateRule.input).toEqual({
      id: '5',
      merchantPattern: 'Whole Foods',
      priority: 5,
      changes: {},
      split: [
        { allocation: 'PERCENT', percent: 45.5, categoryId: '1', merchantName: 'Whole Foods', notes: 'weekly', tagIds: ['tag-2'], isHidden: true },
        { allocation: 'REMAINDER', categoryId: '6' },
      ],
    }))
  })

  it('creates a split rule from the sheet without sending applyRetroactively', async () => {
    const user = userEvent.setup()
    const createRule = captureMutation<Record<string, unknown>>('CreateRule', { createRule: { __typename: 'CreateRulePayload', rule: rules[2] } })
    render(<CreateRuleModal accounts={accounts} categoryGroups={categoryGroups} filter={{ merchantPrefix: 'Employer Direct Deposit' }} onClose={vi.fn()} />, { wrapper: GraphqlTestProvider })
    const sheet = screen.getByRole('dialog', { name: 'Create rule' })

    expect(within(sheet).queryByText(/^The amount range tests/)).not.toBeInTheDocument()
    await user.click(within(sheet).getByRole('tab', { name: 'Changes' }))
    await user.click(within(sheet).getByRole('switch', { name: 'Apply retroactively' }))
    await user.click(within(sheet).getByRole('radio', { name: 'Split' }))
    expect(footerStatus(sheet)).toHaveTextContent('A split needs at least two parts. Add one above the rest.')
    expect(within(sheet).queryByTestId('options-dot')).not.toBeInTheDocument()

    await user.click(within(sheet).getByRole('button', { name: 'Add part' }))
    await user.click(within(sheet).getByRole('radio', { name: 'Fixed amount' }))
    await user.type(within(sheet).getByRole('spinbutton', { name: 'Amount for part 1' }), '-2400')
    await user.click(within(sheet).getByRole('button', { name: /^Category for part 1/ }))
    await user.click(within(sheet).getByRole('radio', { name: 'Interest' }))
    await user.click(within(sheet).getByRole('button', { name: /^Category for the rest/ }))
    await user.click(within(sheet).getByRole('radio', { name: 'Transfer' }))

    const sample = within(sheet).getByRole('textbox', { name: 'Sample amount' })
    await user.clear(sample)
    await user.type(sample, '-1800')
    expect(within(sheet).getByText('-$2,400.00')).toBeInTheDocument()
    expect(within(sheet).getByText('$600.00')).toBeInTheDocument()

    await user.click(within(sheet).getByRole('radio', { name: 'Set category' }))
    expect(within(sheet).getByRole('switch', { name: 'Apply retroactively' })).toBeChecked()
    await user.click(within(sheet).getByRole('radio', { name: 'Split' }))
    await user.click(within(sheet).getByRole('button', { name: 'Submit rule' }))
    await waitFor(() => expect(createRule.input).toEqual({
      merchantPattern: 'Employer Direct Deposit',
      changes: {},
      split: [{ allocation: 'FIXED', amount: -2400, categoryId: '3' }, { allocation: 'REMAINDER', categoryId: '4' }],
    }))
  })

  it('locks Save changes while a delete is in flight', async () => {
    const user = userEvent.setup()
    const deleteRule = deferred()
    server.use(graphql.link('/query').mutation('DeleteRule', async () => {
      await deleteRule.wait()
      return HttpResponse.json({ data: { deleteRule: { __typename: 'DeleteRulePayload', success: true } } })
    }))
    const onDeleted = vi.fn()
    render(<EditRuleModal onClose={vi.fn()} onDeleted={onDeleted} rule={rules[0]} />, { wrapper: GraphqlTestProvider })

    await user.click(screen.getByRole('button', { name: 'Delete rule' }))
    await user.click(screen.getByRole('button', { name: 'Tap again to confirm' }))
    expect(screen.getByRole('button', { name: 'Deleting…' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Save changes' })).toBeDisabled()
    deleteRule.resolve()
    await waitFor(() => expect(onDeleted).toHaveBeenCalledOnce())
  })
})
