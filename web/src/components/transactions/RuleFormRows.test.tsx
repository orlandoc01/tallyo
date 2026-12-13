import { cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { accounts, categoryGroups, rules } from '../../mocks/fixtures'
import { captureMutation, mockQuery } from '../../test/msw'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import { addRuleRow, pickCategory } from '../../test/ruleForm'
import type { CreateRuleInput } from '../../types/graphql'
import { CreateRuleModal } from './CreateRuleModal'

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

const [categoryRule] = rules

function renderCreate(onClose = vi.fn(), accountIds?: string[]) {
  render(<CreateRuleModal accounts={accounts} categoryGroups={categoryGroups} filter={{ merchantPrefix: 'Target', accountIds }} onClose={onClose} />, { wrapper: GraphqlTestProvider })
  return screen.getByRole('dialog')
}

describe('rule form rows', () => {
  it('sends the Recurring choice, and nothing once the row is removed', async () => {
    const user = userEvent.setup()
    const createRule = captureMutation('CreateRule', { createRule: { __typename: 'CreateRulePayload', rule: categoryRule } })
    const dialog = renderCreate()
    await pickCategory(user, dialog, 'Category', 'groc', /groceries/i)
    const submit = async () => {
      const calls = createRule.calls
      await user.click(within(dialog).getByRole('button', { name: 'Submit rule' }))
      await waitFor(() => expect(createRule.calls).toBe(calls + 1))
      await within(dialog).findByRole('button', { name: 'Submit rule' })
      return (createRule.input as CreateRuleInput | undefined)?.changes
    }

    await addRuleRow(user, dialog, 'Add change', 'Recurring')
    await user.click(within(dialog).getByRole('radio', { name: 'Yes' }))
    expect(await submit()).toMatchObject({ isRecurring: true })

    await user.click(within(dialog).getByRole('radio', { name: 'No' }))
    expect(await submit()).toMatchObject({ isRecurring: false })

    await user.click(within(dialog).getByRole('button', { name: 'Remove recurring' }))
    expect(await submit()).not.toHaveProperty('isRecurring')
  })

  it('closes an Add menu on Escape, back on its trigger, and leaves the dialog open', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    const dialog = renderCreate(onClose)
    const trigger = within(dialog).getByRole('button', { name: 'Add change' })

    await user.click(trigger)
    await user.tab()
    expect(within(dialog).getByRole('button', { name: /^Rename merchant/ })).toHaveFocus()
    await user.keyboard('{Escape}')

    expect(within(dialog).queryByRole('dialog', { name: 'Add change' })).not.toBeInTheDocument()
    expect(trigger).toHaveFocus()
    expect(onClose).not.toHaveBeenCalled()
  })

  it('focuses the control of an added row and the Add button after a row is removed', async () => {
    const user = userEvent.setup()
    const dialog = renderCreate()

    await addRuleRow(user, dialog, 'Add condition', 'Amount')
    expect(within(dialog).getByLabelText('Amount min')).toHaveFocus()
    await addRuleRow(user, dialog, 'Add change', 'Add tags')
    expect(within(dialog).getByRole('button', { name: 'Tags' })).toHaveFocus()

    await user.click(within(dialog).getByRole('button', { name: 'Remove amount condition' }))
    expect(within(dialog).getByRole('button', { name: 'Add condition' })).toHaveFocus()
    await user.click(within(dialog).getByRole('button', { name: 'Remove tags' }))
    expect(within(dialog).getByRole('button', { name: 'Add change' })).toHaveFocus()
  })

  it('keeps the focus in the Category block when the mode is switched', async () => {
    const user = userEvent.setup()
    const dialog = renderCreate()

    await user.click(within(dialog).getByRole('button', { name: 'Split across categories' }))
    expect(within(dialog).getByRole('button', { name: 'Use one category' })).toHaveFocus()
    await user.click(within(dialog).getByRole('button', { name: 'Use one category' }))
    expect(within(dialog).getByRole('button', { name: 'Split across categories' })).toHaveFocus()
  })

  it('drops an Add button once each of its rows is shown', async () => {
    const user = userEvent.setup()
    const dialog = renderCreate()

    for (const row of ['Original name', 'Amount', 'Accounts']) await addRuleRow(user, dialog, 'Add condition', row)
    expect(within(dialog).queryByRole('button', { name: 'Add condition' })).not.toBeInTheDocument()
    expect(within(dialog).getByRole('button', { name: 'Add change' })).toBeInTheDocument()
  })

  it('says either name is enough only when both patterns are filled', async () => {
    const user = userEvent.setup()
    const dialog = renderCreate()
    const hint = 'Either name matching is enough.'

    await addRuleRow(user, dialog, 'Add condition', 'Original name')
    expect(within(dialog).queryByText(hint)).not.toBeInTheDocument()
    await user.type(within(dialog).getByLabelText('Original name pattern'), 'TARGET')
    expect(within(dialog).getByText(hint)).toBeInTheDocument()
    await user.clear(within(dialog).getByLabelText('Merchant pattern'))
    expect(within(dialog).queryByText(hint)).not.toBeInTheDocument()
  })

  it('counts the selected accounts when one of them is not in the list', () => {
    expect(within(renderCreate(vi.fn(), ['acct-1'])).getByRole('button', { name: 'Accounts' })).toHaveTextContent('Checking')
    cleanup()
    expect(within(renderCreate(vi.fn(), ['acct-gone'])).getByRole('button', { name: 'Accounts' })).toHaveTextContent('1 account')
    cleanup()
    expect(within(renderCreate(vi.fn(), ['acct-1', 'acct-gone'])).getByRole('button', { name: 'Accounts' })).toHaveTextContent('2 accounts')
  })

  it('says so when there are no tags to choose', async () => {
    const user = userEvent.setup()
    mockQuery('Tags', { tags: { __typename: 'TagList', items: [] } })
    const dialog = renderCreate()

    await addRuleRow(user, dialog, 'Add change', 'Add tags')
    await user.click(within(dialog).getByRole('button', { name: 'Tags' }))
    expect(await screen.findByText('No tags yet.')).toBeInTheDocument()
  })
})
