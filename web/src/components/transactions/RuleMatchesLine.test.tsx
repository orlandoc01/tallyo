import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { usePermissions } from '../../hooks/usePermissions'
import { accounts, categories, categoryGroups, rules, tags } from '../../mocks/fixtures'
import { stubRuleMatchPreview } from '../../mocks/ruleMatchStub'
import { server } from '../../mocks/server'
import { captureQuery, deferred } from '../../test/msw'
import { allowAllPermissionResult } from '../../test/permissions'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import { addRuleRow, retype } from '../../test/ruleForm'
import type { RuleMatchInput } from '../../types/graphql'
import { EMPTY_PART_OPTIONS } from '../../utils/ruleSplit'
import { CreateRuleModal } from './CreateRuleModal'
import { EditRuleModal } from './EditRuleModal'
import { ruleBecomesText } from './ruleBecomes'
import { RULE_SPLIT_UNSPLIT_NOTE } from './ruleSplitCopy'

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

const [categoryRule, percentRule] = rules
const MATCHES_LINE = /recent transactions? match|Add a condition to see what matches/

function renderCreate(merchantPrefix?: string) {
  render(<CreateRuleModal accounts={accounts} categoryGroups={categoryGroups} filter={{ merchantPrefix }} onClose={vi.fn()} />, { wrapper: GraphqlTestProvider })
  return screen.getByRole('dialog')
}

function matchesButton(dialog: HTMLElement) {
  return within(dialog).getByRole('button', { name: MATCHES_LINE })
}

function matchesDot(dialog: HTMLElement) {
  return within(dialog).getByText(MATCHES_LINE).previousElementSibling
}

function holdPreview() {
  const gate = { current: deferred() }
  server.use(graphql.link('/query').query('RuleMatchPreview', async ({ variables }) => {
    await gate.current.wait()
    return HttpResponse.json({ data: { ruleMatchPreview: stubRuleMatchPreview(variables.input as RuleMatchInput) } })
  }))
  return gate
}

function settle() {
  return new Promise((resolve) => setTimeout(resolve, 50))
}

describe('rule matches line', () => {
  afterEach(() => {
    vi.mocked(usePermissions).mockReturnValue(allowAllPermissionResult)
  })

  it('asks for a condition while there is no name pattern, without querying', async () => {
    const preview = captureQuery('RuleMatchPreview', {})
    const dialog = renderCreate()

    expect(within(dialog).getByText('Add a condition to see what matches')).toBeInTheDocument()
    expect(within(dialog).queryByRole('button', { name: MATCHES_LINE })).not.toBeInTheDocument()
    expect(matchesDot(dialog)).toHaveClass('bg-border-strong')
    expect(within(dialog).queryByText('Show')).not.toBeInTheDocument()
    await within(dialog).findByRole('button', { name: /^Category/ })
    expect(preview.calls).toBe(0)
  })

  it('shows nothing until the first response, then the count, and follows the conditions', async () => {
    const user = userEvent.setup()
    const gate = deferred()
    server.use(graphql.link('/query').query('RuleMatchPreview', async ({ variables }) => {
      await gate.wait()
      return HttpResponse.json({ data: { ruleMatchPreview: stubRuleMatchPreview(variables.input as RuleMatchInput) } })
    }))
    const dialog = renderCreate('Target')
    expect(within(dialog).queryByText(MATCHES_LINE)).not.toBeInTheDocument()

    gate.resolve()
    expect(await within(dialog).findByText('2 recent transactions match')).toBeInTheDocument()
    expect(matchesDot(dialog)).toHaveClass('bg-accent')

    const pattern = within(dialog).getByLabelText('Merchant pattern')
    await retype(user, pattern, 'pizza hut')
    expect(await within(dialog).findByText('1 recent transaction matches')).toBeInTheDocument()

    await retype(user, pattern, 'no such merchant')
    expect(await within(dialog).findByText('No recent transactions match')).toBeInTheDocument()
    expect(matchesDot(dialog)).toHaveClass('bg-[var(--tint-amber-text)]')
    expect(within(dialog).queryByRole('button', { name: MATCHES_LINE })).not.toBeInTheDocument()

    await retype(user, pattern, 'chipotle')
    expect(await within(dialog).findByText('3 recent transactions match')).toBeInTheDocument()
    await addRuleRow(user, dialog, 'Add condition', 'Amount')
    await user.type(within(dialog).getByLabelText('Amount min'), '65')
    expect(await within(dialog).findByText('2 recent transactions match')).toBeInTheDocument()

    await user.clear(pattern)
    expect(await within(dialog).findByText('Add a condition to see what matches')).toBeInTheDocument()
  })

  it('opens to the newest four with what each becomes, and closes again', async () => {
    const user = userEvent.setup()
    const dialog = renderCreate('e')
    expect(await within(dialog).findByText('11 recent transactions match')).toBeInTheDocument()
    expect(within(dialog).queryByRole('listitem')).not.toBeInTheDocument()

    await user.click(matchesButton(dialog))
    expect(matchesButton(dialog)).toHaveAttribute('aria-expanded', 'true')
    const rows = within(dialog).getAllByRole('listitem')
    expect(rows).toHaveLength(5)
    expect(rows[0]).toHaveTextContent('Jul 10, 2026')
    expect(rows[0]).toHaveTextContent('Chipotle')
    expect(rows[0]).toHaveTextContent('$18.20')
    expect(rows[3]).toHaveTextContent('Employer Direct Deposit')
    expect(rows[3]).toHaveTextContent('+$3,100.00')
    expect(rows[4]).toHaveTextContent('and 7 more')
    expect(rows[0]).not.toHaveTextContent('·')

    await user.click(within(dialog).getByRole('button', { name: /^Category/ }))
    await user.type(screen.getByPlaceholderText(/search categories/i), 'groc')
    await user.click(screen.getByRole('button', { name: /groceries/i }))
    await addRuleRow(user, dialog, 'Add change', 'Hide')
    expect(within(dialog).getAllByRole('listitem')[0]).toHaveTextContent('🍏 Groceries · Hidden')

    await user.click(matchesButton(dialog))
    expect(matchesButton(dialog)).toHaveTextContent('Show')
    expect(within(dialog).queryByRole('listitem')).not.toBeInTheDocument()
  })

  it('shows each part of a split with the amounts of the Preview card', async () => {
    const user = userEvent.setup()
    render(<EditRuleModal onClose={vi.fn()} rule={percentRule} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')
    expect(await within(dialog).findByText('1 recent transaction matches')).toBeInTheDocument()

    await user.click(matchesButton(dialog))
    expect(within(matchesButton(dialog).nextElementSibling as HTMLElement).getByRole('listitem')).toHaveTextContent('🍏 Groceries $42.00 · 🛍️ Shopping $28.00')
    expect(within(dialog).queryByText(/^and \d+ more$/)).not.toBeInTheDocument()
  })

  it('keeps the previous result while a changed condition is in flight', async () => {
    const user = userEvent.setup()
    const gate = holdPreview()
    const dialog = renderCreate('chipotle')
    gate.current.resolve()
    expect(await within(dialog).findByText('3 recent transactions match')).toBeInTheDocument()

    gate.current = deferred()
    await addRuleRow(user, dialog, 'Add condition', 'Amount')
    await user.type(within(dialog).getByLabelText('Amount min'), '65')
    await settle()
    expect(within(dialog).getByText('3 recent transactions match')).toBeInTheDocument()
    gate.current.resolve()
    expect(await within(dialog).findByText('2 recent transactions match')).toBeInTheDocument()
  })

  it('keeps the paused copy after the patterns are emptied, until the new pattern is answered', async () => {
    const user = userEvent.setup()
    const gate = holdPreview()
    const dialog = renderCreate()
    const pattern = within(dialog).getByLabelText('Merchant pattern')

    await user.type(pattern, 'Target')
    await settle()
    expect(within(dialog).getByText('Add a condition to see what matches')).toBeInTheDocument()
    gate.current.resolve()
    expect(await within(dialog).findByText('2 recent transactions match')).toBeInTheDocument()
    await user.click(matchesButton(dialog))
    expect(within(dialog).getAllByRole('listitem')).toHaveLength(2)

    gate.current = deferred()
    await user.clear(pattern)
    await user.type(pattern, 'chip')
    await settle()
    expect(within(dialog).getByText('Add a condition to see what matches')).toBeInTheDocument()
    expect(within(dialog).queryByRole('listitem')).not.toBeInTheDocument()
    gate.current.resolve()
    expect(await within(dialog).findByText('3 recent transactions match')).toBeInTheDocument()
  })

  it('drops the paused copy when the first request errors', async () => {
    const user = userEvent.setup()
    const gate = deferred()
    server.use(graphql.link('/query').query('RuleMatchPreview', async () => {
      await gate.wait()
      return HttpResponse.json({ errors: [{ message: 'ruleMatchPreview is not implemented yet' }] })
    }))
    const dialog = renderCreate()

    await user.type(within(dialog).getByLabelText('Merchant pattern'), 'Target')
    await settle()
    expect(within(dialog).getByText('Add a condition to see what matches')).toBeInTheDocument()
    gate.resolve()
    await waitFor(() => expect(within(dialog).queryByText(MATCHES_LINE)).not.toBeInTheDocument())
  })

  it('shows no line when the query errors, and recovers when a later one succeeds', async () => {
    const user = userEvent.setup()
    let answered = 0
    server.use(graphql.link('/query').query('RuleMatchPreview', ({ variables }) => {
      const input = variables.input as RuleMatchInput
      answered += 1
      if (input.merchantPattern === 'Target') return HttpResponse.json({ errors: [{ message: 'ruleMatchPreview is not implemented yet' }] })
      return HttpResponse.json({ data: { ruleMatchPreview: stubRuleMatchPreview(input) } })
    }))
    const dialog = renderCreate('Target')
    const pattern = within(dialog).getByLabelText('Merchant pattern')
    await waitFor(() => expect(answered).toBe(1))
    await settle()
    expect(within(dialog).queryByText(MATCHES_LINE)).not.toBeInTheDocument()

    await user.type(pattern, 's')
    expect(await within(dialog).findByText('No recent transactions match')).toBeInTheDocument()
    await user.type(pattern, '{Backspace}')
    await waitFor(() => expect(within(dialog).queryByText(MATCHES_LINE)).not.toBeInTheDocument())
    expect(within(dialog).queryByText(/not implemented/)).not.toBeInTheDocument()
  })

  it('shows no line and sends no query without read:transactions', async () => {
    vi.mocked(usePermissions).mockReturnValue({ ...allowAllPermissionResult, canRead: (resource) => resource !== 'transactions' })
    const preview = captureQuery('RuleMatchPreview', {})
    render(<EditRuleModal onClose={vi.fn()} rule={categoryRule} />, { wrapper: GraphqlTestProvider })
    const dialog = screen.getByRole('dialog')

    await within(dialog).findByRole('button', { name: /^Category .*Groceries/ })
    expect(within(dialog).queryByText(MATCHES_LINE)).not.toBeInTheDocument()
    expect(preview.calls).toBe(0)
  })
})

describe('ruleBecomesText', () => {
  const categoryFields = { mode: 'category' as const, splitLines: [], restLine: EMPTY_PART_OPTIONS, categoryId: '', merchantName: '', tagIds: [], recurring: 'unchanged' as const, shouldHide: false }

  it('lists the changes that are set, in order', () => {
    expect(ruleBecomesText(categoryFields, categories, tags, 70)).toBe('')
    expect(ruleBecomesText({ ...categoryFields, categoryId: '2', merchantName: ' Chipotle Grill ', tagIds: ['tag-2', 'tag-1'], recurring: 'yes', shouldHide: true }, categories, tags, 70))
      .toBe('🍽️ Restaurants & Bars · Renamed Chipotle Grill · Tags: Work, Travel · Recurring · Hidden')
    expect(ruleBecomesText({ ...categoryFields, recurring: 'no' }, categories, tags, 70)).toBe('Not recurring')
  })

  it('names each split part by its merchant name or category, with its share of the amount', () => {
    const splitFields = {
      ...categoryFields,
      mode: 'split' as const,
      categoryId: '2',
      splitLines: [
        { ...EMPTY_PART_OPTIONS, key: 'a', allocation: 'FIXED' as const, value: '-2400', categoryId: '3', merchantName: ' Paycheck ' },
        { ...EMPTY_PART_OPTIONS, key: 'b', allocation: 'PERCENT' as const, value: '10', categoryId: '' },
      ],
      restLine: { ...EMPTY_PART_OPTIONS, categoryId: '4' },
    }
    expect(ruleBecomesText(splitFields, categories, tags, -3100)).toBe('🛰️ Paycheck +$2,400.00 · • No category +$310.00 · ↔️ Transfer +$390.00')
    expect(ruleBecomesText({ ...splitFields, splitLines: [splitFields.splitLines[1]] }, categories, tags, 0.01)).toBe(RULE_SPLIT_UNSPLIT_NOTE)
  })
})
