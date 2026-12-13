import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { Route, Routes } from 'react-router'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { categories, rules } from '../mocks/fixtures'
import { server } from '../mocks/server'
import { absoluteRoutePath, SETTINGS_RULE_PATHS } from '../routes'
import { mockQuery } from '../test/msw'
import { allowAllPermissionResult } from '../test/permissions'
import { MobileHeaderActionsHost, renderWithProviders } from '../test/renderWithProviders'
import { addRuleRow } from '../test/ruleForm'
import { usePermissions } from '../hooks/usePermissions'
import { RulesPage } from './RulesPage'

vi.mock('../hooks/usePermissions', async () => (await import('../test/permissions')).allowAllPermissions())

let initialRoute = '/settings/rules'

type RuleInput = Record<string, unknown> & {
  changes: { categoryId?: string; isHidden?: boolean; merchantName?: string; tagIds?: string[] }
}

type RuleMutationVariables = { input: RuleInput }

function renderRulesPage(withActionsHost = false, router: 'browser' | 'memory' = 'memory') {
  return renderWithProviders(
    <Routes>
      {SETTINGS_RULE_PATHS.map((path) => <Route element={<RulesPage />} key={path} path={absoluteRoutePath(path)} />)}
    </Routes>,
    {
      auth: { scopes: [], masterPasswordStatus: 'DISABLED' },
      initialEntries: [initialRoute],
      probes: withActionsHost ? <MobileHeaderActionsHost /> : null,
      router,
      withGraphql: true,
      withMobileHeader: true,
    },
  )
}

async function renderAndWait() {
  renderRulesPage()
  await screen.findAllByText(/target/i)
}

async function openRuleEditor() {
  const user = userEvent.setup()
  await renderAndWait()
  await user.click(screen.getByRole('button', { name: /target/i }))
  return { dialog: screen.getByRole('dialog'), user }
}

function captureUpdateRule(retroactivelyUpdated = 0) {
  let captured: RuleMutationVariables | undefined
  server.use(
    graphql.link('/query').mutation<Record<string, unknown>, RuleMutationVariables>('UpdateRule', ({ variables }) => {
      captured = variables
      const input = variables.input
      const changes = input.changes
      return HttpResponse.json({ data: { updateRule: {
        __typename: 'UpdateRulePayload',
        retroactivelyUpdated,
        rule: {
          ...rules[0],
          id: input.id,
          merchantPattern: input.merchantPattern ?? null,
          originalPattern: input.originalPattern ?? null,
          merchantName: changes.merchantName ?? null,
          category: categories.find((item) => item.id === changes.categoryId) ?? categories[0],
          shouldHide: changes.isHidden ?? null,
          amountMin: input.amountMin ?? null,
          amountMax: input.amountMax ?? null,
          priority: input.priority ?? 0,
        },
      } } })
    }),
  )
  return () => captured
}

describe('RulesPage', () => {
  afterEach(() => {
    vi.useRealTimers()
    window.history.replaceState({}, '', '/')
    initialRoute = '/settings/rules'
    vi.mocked(usePermissions).mockReturnValue(allowAllPermissionResult)
  })

  it('renders existing rules', async () => {
    await renderAndWait()

    expect(screen.getAllByText('Target')).not.toHaveLength(0)
    expect(screen.getByText(/Priority 10/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Filters$/i })).toBeInTheDocument()
  })

  it('summarizes split rules in their rows', async () => {
    await renderAndWait()

    expect(screen.getByText('Split: 60% 🍏 Groceries, rest 🛍️ Shopping · Priority 5')).toBeInTheDocument()
    expect(screen.getByText('Split: -$2,400.00 🛰️ Interest, $650.00 💡 Utilities, rest ↔️ Transfer · Priority 0')).toBeInTheDocument()
  })

  it('saves a changed percent on a split rule and updates its summary', async () => {
    const user = userEvent.setup()
    await renderAndWait()
    await user.click(screen.getByRole('button', { name: /whole foods/i }))
    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByRole('button', { name: 'Use one category' })).toBeInTheDocument()
    expect(within(dialog).queryByLabelText(/apply retroactively/i)).not.toBeInTheDocument()

    const percent = within(dialog).getByRole('spinbutton', { name: 'Percent for part 1' })
    await user.clear(percent)
    await user.type(percent, '75')
    await user.click(within(dialog).getByRole('button', { name: /save changes/i }))

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    expect(await screen.findByText('Split: 75% 🍏 Groceries, rest 🛍️ Shopping · Priority 5')).toBeInTheDocument()
    expect(screen.queryByText(/Split: 60%/)).not.toBeInTheDocument()
  })

  it('shows the server error when a split rule is rejected', async () => {
    const user = userEvent.setup()
    await renderAndWait()
    await user.click(screen.getByRole('button', { name: /whole foods/i }))
    const dialog = screen.getByRole('dialog')
    server.use(graphql.link('/query').mutation('UpdateRule', () => HttpResponse.json({ errors: [{ message: 'split rules are not supported yet' }] })))

    await user.click(within(dialog).getByRole('button', { name: /save changes/i }))

    expect(await within(dialog).findByText(/split rules are not supported yet/)).toBeInTheDocument()
  })

  it('shows empty state when no rules exist', async () => {
    mockQuery('Rules', { rules: { __typename: 'RuleList', items: [] } })

    renderRulesPage()
    await screen.findByText('No rules yet')

    expect(screen.getByText('No rules yet')).toBeInTheDocument()
  })

  it('makes rows clickable for writers', async () => {
    await renderAndWait()

    expect(screen.getByRole('button', { name: /target/i })).toBeInTheDocument()
  })

  it('does not make rows clickable for readers', async () => {
    vi.mocked(usePermissions).mockReturnValue({
      canRead: () => true,
      canWrite: () => false,
      hasScope: () => false,
    })

    await renderAndWait()

    expect(screen.queryByRole('button', { name: /target/i })).not.toBeInTheDocument()
  })

  it('sends selected rule filters to the query', async () => {
    const user = userEvent.setup()
    let latestVariables: { input?: Record<string, unknown> } | undefined

    server.use(
      graphql.link('/query').query<Record<string, unknown>, { input?: Record<string, unknown> }>('Rules', ({ variables }) => {
        latestVariables = variables
        return HttpResponse.json({ data: { rules: { __typename: 'RuleList', items: rules } } })
      }),
    )

    await renderAndWait()

    await user.click(screen.getByRole('button', { name: /^Filters$/i }))
    await user.click(screen.getByRole('button', { name: /^Patterns/i }))
    await user.type(screen.getByLabelText(/Merchant pattern/i), 'Tar')
    await user.click(screen.getByRole('button', { name: /^Account/i }))
    await user.click(screen.getByLabelText('Checking (...9625)'))
    await user.click(screen.getByRole('button', { name: /^Amount/i }))
    await user.type(screen.getByLabelText(/Amount min/i), '10')
    await user.type(screen.getByLabelText(/Amount max/i), '100')

    await waitFor(() => expect(latestVariables?.input).toMatchObject({
      merchantPattern: 'Tar',
      accountIds: ['acct-1'],
      amountMin: 10,
      amountMax: 100,
    }))
  })

  it('shows filtered empty state and clears rule filters', async () => {
    const user = userEvent.setup()
    await renderAndWait()

    await user.click(screen.getByRole('button', { name: /^Filters$/i }))
    await user.click(screen.getByRole('button', { name: /^Patterns/i }))
    await user.type(screen.getByLabelText(/Merchant pattern/i), 'Amazon')
    await user.click(screen.getByRole('button', { name: /^Amount/i }))
    await user.type(screen.getByLabelText(/Amount min/i), '1')

    expect(await screen.findByText('No matching rules')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Filters, 2 active/i })).toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: /Clear filters/i }))

    await screen.findAllByText(/target/i)
    expect(screen.getByRole('button', { name: /^Filters$/i })).toBeInTheDocument()
  })

  it('opens edit modal when rule row is clicked', async () => {
    const { dialog } = await openRuleEditor()
    expect(within(dialog).getByRole('heading', { name: 'Edit rule' })).toBeInTheDocument()
  })

  it('opens edit modal when the route includes a rule ID', async () => {
    initialRoute = `/settings/rules/${rules[0].id}`

    renderRulesPage()

    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByRole('heading', { name: 'Edit rule' })).toBeInTheDocument()
    expect(within(dialog).getByLabelText(/merchant pattern/i)).toHaveValue(rules[0].merchantPattern ?? '')
  })

  it('prefills edit modal with existing rule values', async () => {
    const { dialog } = await openRuleEditor()
    expect(within(dialog).getByLabelText(/merchant pattern/i)).toHaveValue(rules[0].merchantPattern ?? '')
    expect(within(dialog).getByLabelText(/original name pattern/i)).toHaveValue(rules[0].originalPattern ?? '')
    expect(within(dialog).getByLabelText(/priority/i)).toHaveValue(rules[0].priority)
    expect(within(dialog).getByRole('heading', { name: 'When a transaction matches' })).toBeInTheDocument()
    expect(within(dialog).getByRole('heading', { name: 'Then make these changes' })).toBeInTheDocument()
    await waitFor(() => expect(within(dialog).getByRole('button', { name: 'Accounts' })).toHaveTextContent('Checking (...9625)'))
    expect(within(dialog).queryByLabelText(/amount min/i)).not.toBeInTheDocument()
    expect(within(dialog).queryByRole('switch', { name: /hide matching transactions/i })).not.toBeInTheDocument()
  })

  it('submits the update mutation with changed values', async () => {
    const updateRule = captureUpdateRule(3)
    const { dialog, user } = await openRuleEditor()
    const merchantInput = within(dialog).getByLabelText(/merchant pattern/i)
    await user.clear(merchantInput)
    await user.type(merchantInput, 'Walmart')

    await user.click(within(dialog).getByLabelText(/apply retroactively/i))
    await addRuleRow(user, dialog, 'Add change', 'Hide')
    expect(within(dialog).getByRole('switch', { name: /hide matching transactions/i })).toBeChecked()
    await user.click(within(dialog).getByRole('button', { name: /save changes/i }))

    await waitFor(() =>
      expect(updateRule()?.input).toMatchObject({
        id: rules[0].id,
        merchantPattern: 'Walmart',
        applyRetroactively: true,
        changes: { isHidden: true },
      }),
    )
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
  })

  it('requires confirmation before deleting a rule', async () => {
    const { dialog, user } = await openRuleEditor()
    await user.click(within(dialog).getByRole('button', { name: /delete rule/i }))

    expect(within(dialog).getByRole('button', { name: /confirm delete/i })).toBeInTheDocument()
  })

  it('deletes the rule after confirmation and closes the modal', async () => {
    const { dialog, user } = await openRuleEditor()
    await user.click(within(dialog).getByRole('button', { name: /delete rule/i }))
    await user.click(within(dialog).getByRole('button', { name: /confirm delete/i }))

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
  })

  it('cancels delete when Cancel is clicked after first delete click', async () => {
    const { dialog, user } = await openRuleEditor()
    await user.click(within(dialog).getByRole('button', { name: /delete rule/i }))
    expect(within(dialog).getByRole('button', { name: /confirm delete/i })).toBeInTheDocument()

    await user.click(within(dialog).getByRole('button', { name: /^cancel$/i }))
    expect(within(dialog).getByRole('button', { name: /delete rule/i })).toBeInTheDocument()
  })

  it('closes the modal when Close button is clicked', async () => {
    const { dialog, user } = await openRuleEditor()
    expect(dialog).toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: /close/i }))

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
  })

  it('updates multiple fields including amount min/max, original pattern, and priority', async () => {
    const updateRule = captureUpdateRule()
    const { dialog, user } = await openRuleEditor()

    await user.clear(within(dialog).getByLabelText(/original name pattern/i))
    await user.type(within(dialog).getByLabelText(/original name pattern/i), 'WALMART')
    await addRuleRow(user, dialog, 'Add condition', 'Amount')
    await user.clear(within(dialog).getByLabelText(/amount min/i))
    await user.type(within(dialog).getByLabelText(/amount min/i), '10')
    await user.clear(within(dialog).getByLabelText(/amount max/i))
    await user.type(within(dialog).getByLabelText(/amount max/i), '100')
    await user.clear(within(dialog).getByLabelText(/priority/i))
    await user.type(within(dialog).getByLabelText(/priority/i), '5')

    await user.click(within(dialog).getByRole('button', { name: /save changes/i }))

    await waitFor(() =>
      expect(updateRule()?.input).toMatchObject({
        originalPattern: 'WALMART',
        amountMin: 10,
        amountMax: 100,
        priority: 5,
      }),
    )
  })

  it('updates the selected category through the shared picker', async () => {
    const updateRule = captureUpdateRule()
    const { dialog, user } = await openRuleEditor()
    expect(rules[0].category).toBeTruthy()
    await user.click(within(dialog).getByRole('button', { name: new RegExp(`category .*${rules[0].category?.name}`, 'i') }))
    await user.type(screen.getByPlaceholderText(/search categories/i), 'rest')
    await user.click(screen.getByRole('button', { name: /restaurants/i }))
    await user.click(within(dialog).getByRole('button', { name: /save changes/i }))

    await waitFor(() =>
      expect(updateRule()?.input).toMatchObject({
        changes: { categoryId: '2' },
      }),
    )
  })

  it('opens Accounts and Tags as dropdowns that Escape closes without closing the dialog', async () => {
    const updateRule = captureUpdateRule()
    const { dialog, user } = await openRuleEditor()
    expect(within(dialog).queryByRole('checkbox')).not.toBeInTheDocument()

    await user.click(within(dialog).getByRole('button', { name: 'Accounts' }))
    expect(within(dialog).getByRole('checkbox', { name: 'Checking (...9625)' })).toBeChecked()
    await user.click(within(dialog).getByRole('checkbox', { name: 'Gold Card (...1005)' }))
    expect(within(dialog).getByRole('button', { name: 'Accounts' })).toHaveTextContent('Checking (...9625), Gold Card (...1005)')
    await user.click(within(dialog).getByRole('checkbox', { name: 'Select all accounts' }))
    expect(within(dialog).getByRole('button', { name: 'Accounts' })).toHaveTextContent(/^\d+ accounts$/)
    await user.click(within(dialog).getByRole('checkbox', { name: 'Select all accounts' }))
    expect(within(dialog).getByRole('button', { name: 'Accounts' })).toHaveTextContent('Any account')
    await user.keyboard('{Escape}')
    expect(within(dialog).queryByRole('checkbox')).not.toBeInTheDocument()

    await addRuleRow(user, dialog, 'Add change', 'Add tags')
    expect(within(dialog).getByRole('button', { name: 'Tags' })).toHaveTextContent('Choose tags')
    await user.click(within(dialog).getByRole('button', { name: 'Tags' }))
    await user.click(await within(dialog).findByRole('checkbox', { name: 'Work' }))
    await user.click(within(dialog).getByRole('checkbox', { name: 'Travel' }))
    expect(within(dialog).getByRole('button', { name: 'Tags' })).toHaveTextContent('Work, Travel')
    await user.keyboard('{Escape}')
    expect(screen.getByRole('dialog')).toBe(dialog)

    await user.click(within(dialog).getByRole('button', { name: /save changes/i }))
    await waitFor(() => expect(updateRule()?.input).toMatchObject({ changes: { categoryId: '1', tagIds: ['tag-1', 'tag-2'] } }))
    expect(updateRule()?.input).not.toHaveProperty('accountIds')
  })

  it('opens create rule modal when Add is clicked', async () => {
    const user = userEvent.setup()
    await renderAndWait()

    await user.click(screen.getByRole('button', { name: /^add rule$/i }))

    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByRole('heading', { name: 'Create rule' })).toBeInTheDocument()
    expect(within(dialog).getByLabelText('Merchant pattern')).toHaveValue('')
    expect(within(dialog).getByRole('button', { name: /^Category/ })).toBeInTheDocument()
    expect(within(dialog).queryByLabelText('Original name pattern')).not.toBeInTheDocument()
    expect(within(dialog).queryByLabelText('Merchant name')).not.toBeInTheDocument()
    expect(within(dialog).queryByLabelText('Priority')).not.toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: /close/i }))
  })

  it('creates a hide-only rule', async () => {
    const user = userEvent.setup()
    let createRule: RuleMutationVariables | undefined

    server.use(
      graphql.link('/query').mutation<Record<string, unknown>, RuleMutationVariables>('CreateRule', ({ variables }) => {
        createRule = variables
        const input = variables.input
        const changes = input.changes
        return HttpResponse.json({
          data: {
            createRule: {
              __typename: 'CreateRulePayload',
              retroactivelyUpdated: 0,
              rule: {
                __typename: 'Rule',
                id: 'hide-rule',
                merchantPattern: input.merchantPattern ?? null,
                originalPattern: input.originalPattern ?? null,
                merchantName: changes.merchantName ?? null,
                category: null,
                tags: [],
                shouldHide: changes.isHidden ?? null,
                shouldBeRecurring: null,
                accounts: [],
                amountMin: null,
                amountMax: null,
                priority: 0,
                createdAt: '2026-05-01T00:00:00Z',
              },
            },
          },
        })
      }),
    )

    await renderAndWait()
    await user.click(screen.getByRole('button', { name: /^add rule$/i }))

    const dialog = screen.getByRole('dialog')
    await user.type(within(dialog).getByLabelText(/merchant pattern/i), 'Venmo')
    await addRuleRow(user, dialog, 'Add change', 'Hide')
    await user.click(within(dialog).getByRole('button', { name: /submit rule/i }))

    await waitFor(() =>
      expect(createRule?.input).toMatchObject({
        merchantPattern: 'Venmo',
        changes: { isHidden: true },
        applyRetroactively: false,
      }),
    )
    expect(createRule?.input).not.toHaveProperty('categoryId')
    expect(createRule?.input).not.toHaveProperty('tagId')
  })

  it('creates a rule that renames matching merchants', async () => {
    const user = userEvent.setup()
    let createRule: RuleMutationVariables | undefined

    server.use(
      graphql.link('/query').mutation<Record<string, unknown>, RuleMutationVariables>('CreateRule', ({ variables }) => {
        createRule = variables
        return HttpResponse.json({ data: { createRule: {
          __typename: 'CreateRulePayload',
          retroactivelyUpdated: 0,
          rule: {
            ...rules[0],
            id: 'rename-rule',
            merchantPattern: variables.input.merchantPattern ?? null,
            merchantName: variables.input.changes.merchantName ?? null,
          },
        } } })
      }),
    )

    await renderAndWait()
    await user.click(screen.getByRole('button', { name: /^add rule$/i }))

    const dialog = screen.getByRole('dialog')
    await user.type(within(dialog).getByLabelText(/merchant pattern/i), 'Coffee')
    await addRuleRow(user, dialog, 'Add change', 'Rename merchant')
    await user.type(within(dialog).getByLabelText(/^merchant name$/i), 'Coffee Shop')
    await user.click(within(dialog).getByRole('button', { name: /submit rule/i }))

    await waitFor(() => expect(createRule?.input).toMatchObject({ merchantPattern: 'Coffee', changes: { merchantName: 'Coffee Shop' } }))
  })

  it('opens create rule modal from the compact mobile header action', async () => {
    const user = userEvent.setup()
    renderRulesPage(true)
    await screen.findAllByText(/target/i)

    const createButton = within(screen.getByTestId('mobile-header-actions')).getByRole('button', { name: /create rule/i })

    await user.click(createButton)

    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByRole('heading', { name: 'Create rule' })).toBeInTheDocument()
  })

  it('filters rules immediately while pushing one global search session', async () => {
    window.history.pushState({}, '', '/settings/rules')
    const user = userEvent.setup()
    renderRulesPage(false, 'browser')
    await screen.findAllByText(/target/i)
    const historyLengthBeforeSearch = window.history.length

    const searchInput = screen.getByRole('textbox', { name: /search rules/i })
    await user.type(searchInput, 'zzz-no-match')

    expect(await screen.findByText('No matching rules')).toBeInTheDocument()
    await waitFor(() => {
      expect(window.location.search).toBe('?q=zzz-no-match')
    })
    expect(window.history.length).toBe(historyLengthBeforeSearch + 1)
  })

  it('initializes rule search from q', async () => {
    window.history.pushState({}, '', '/settings/rules?q=Target')

    renderRulesPage(false, 'browser')

    const searchInput = await screen.findByRole('textbox', { name: /search rules/i })
    expect(searchInput).toHaveValue('Target')
  })

  it('opens rule filters from the compact mobile header action', async () => {
    const user = userEvent.setup()
    renderRulesPage(true)
    await screen.findAllByText(/target/i)

    const actions = screen.getByTestId('mobile-header-actions')
    await user.click(within(actions).getByRole('button', { name: /open rule filters/i }))

    const sheet = screen.getByRole('dialog', { name: 'Filters' })
    await user.click(within(sheet).getByRole('button', { name: /^Patterns/i }))
    expect(within(sheet).getByLabelText(/Merchant pattern/i)).toBeInTheDocument()
  })

  it('applies account and amount filters from the mobile sheet', async () => {
    const user = userEvent.setup()
    let latestVariables: { input?: Record<string, unknown> } | undefined
    server.use(
      graphql.link('/query').query<Record<string, unknown>, { input?: Record<string, unknown> }>('Rules', ({ variables }) => {
        latestVariables = variables
        return HttpResponse.json({ data: { rules: { __typename: 'RuleList', items: rules } } })
      }),
    )
    renderRulesPage(true)
    await screen.findAllByText(/target/i)

    await user.click(within(screen.getByTestId('mobile-header-actions')).getByRole('button', { name: /open rule filters/i }))
    const sheet = screen.getByRole('dialog', { name: 'Filters' })
    await user.click(within(sheet).getByRole('button', { name: /^Account/i }))
    await user.click(within(sheet).getByLabelText('Checking (...9625)'))
    await user.click(within(sheet).getByRole('button', { name: /^Amount/i }))
    await user.type(within(sheet).getByLabelText(/Amount min/i), '25')

    await waitFor(() => expect(latestVariables?.input).toMatchObject({ accountIds: ['acct-1'], amountMin: 25 }))
    expect(within(screen.getByTestId('mobile-header-actions')).getByRole('button', { name: /open rule filters, 2 active/i })).toBeInTheDocument()
  })
})
