import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { Route, Routes, useNavigate } from 'react-router'
import { TransactionSelectionProvider } from '../components/transactions/TransactionSelectionProvider'
import { useIsMobile } from '../hooks/useIsMobile'
import { graphql, HttpResponse } from 'msw'
import { transactionsConnection } from '../mocks/handlers'
import { server } from '../mocks/server'
import { captureMutation, captureQuery, deferred, mockGraphqlError } from '../test/msw'
import type { TransactionsInput } from '../types/graphql'
import { LocationPathname, LocationSearch, renderWithProviders } from '../test/renderWithProviders'
import { TransactionsPage } from './TransactionsPage'

vi.mock('../hooks/useIsMobile', () => ({ useIsMobile: vi.fn(() => false) }))

afterEach(() => {
  vi.mocked(useIsMobile).mockReturnValue(false)
  window.history.replaceState({}, '', '/')
})

function BackButton() {
  const navigate = useNavigate()
  return <button onClick={() => navigate(-1)} type="button">history-back</button>
}

function holdLookups() {
  const gate = deferred()
  server.use(graphql.link('/query').query('TransactionSplit', async () => {
    await gate.wait()
    return undefined
  }))
  return gate
}

function renderPage(initialEntry = '/transactions', router: 'memory' | 'browser' = 'memory') {
  if (router === 'browser') window.history.pushState({}, '', initialEntry)
  return renderWithProviders(
    <TransactionSelectionProvider>
      <Routes>
        <Route element={<TransactionsPage />} path="/transactions" />
        <Route element={<TransactionsPage />} path="/transactions/:transaction_id" />
      </Routes>
    </TransactionSelectionProvider>,
    { auth: { scopes: ['read:transactions', 'write:transactions'] }, initialEntries: [initialEntry], probes: <><LocationSearch /><LocationPathname /><BackButton /></>, router, withGraphql: true, withMobileHeader: true },
  )
}

function paginateStub(first: number) {
  const requests: Array<string | null> = []
  server.use(graphql.link('/query').query('Transactions', ({ variables }) => {
    const input = variables.input as TransactionsInput
    requests.push(input.after ?? null)
    return HttpResponse.json({ data: { transactions: transactionsConnection({ ...input, first }) } })
  }))
  return requests
}

function desktopDates() {
  return [...document.querySelectorAll('.hidden [data-date-group] span:first-child')].map((node) => Date.parse(node.textContent ?? ''))
}

function expectNewestFirst() {
  const dates = desktopDates()
  expect(dates.length).toBeGreaterThan(1)
  expect(dates).toEqual([...dates].sort((left, right) => right - left))
}

describe('TransactionsPage', () => {
  it('toggles the summary card from the header switch and the mobile button', async () => {
    const user = userEvent.setup()
    renderPage()

    await screen.findAllByText('Target')
    const summary = await screen.findByRole('complementary', { hidden: true, name: 'Transaction summary' })
    expect(summary.parentElement?.parentElement).toHaveClass('grid-rows-[0fr]')

    await user.click(screen.getByRole('switch', { name: 'Summary' }))
    expect(summary.parentElement?.parentElement).toHaveClass('grid-rows-[1fr]')
    expect(within(summary).getByText('Transactions')).toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Toggle summary' }))
    expect(summary.parentElement?.parentElement).toHaveClass('grid-rows-[0fr]')
  })

  it('shows active pills with the match count and removes filters from them', async () => {
    const user = userEvent.setup()
    renderPage('/transactions?category_ids=2&q=Chipotle')

    expect((await screen.findAllByText('3 of 20 transactions'))[0]).toBeInTheDocument()
    expect(screen.getAllByText('🍽️ Restaurants & Bars')).not.toHaveLength(0)
    expect(screen.getAllByText('“Chipotle”')).not.toHaveLength(0)

    await user.click(screen.getAllByRole('button', { name: 'Remove Category filter: 🍽️ Restaurants & Bars' })[0])
    await waitFor(() => expect(screen.queryByText('🍽️ Restaurants & Bars')).not.toBeInTheDocument())

    await user.click(screen.getAllByRole('button', { name: 'Remove Search filter: “Chipotle”' })[0])
    await waitFor(() => expect(screen.queryByText('“Chipotle”')).not.toBeInTheDocument())
    expect(screen.getByRole('textbox', { name: /search transactions/i })).toHaveValue('')
  })

  it('counts hidden transactions in the total once Show hidden is on', async () => {
    renderPage('/transactions?category_ids=1&is_hidden=1')

    expect((await screen.findAllByText('6 of 21 transactions'))[0]).toBeInTheDocument()
  })

  it('filters by merchant from the detail pane link', async () => {
    const user = userEvent.setup()
    renderPage('/transactions/txn-1', 'browser')

    const pane = (await screen.findAllByRole('region', { name: /details for target/i }))[0]
    expect(pane.closest('[role="dialog"]')).toHaveClass('bg-surface')

    await user.click(within(pane).getByRole('button', { name: 'Show transactions for this merchant →' }))

    await waitFor(() => expect(screen.getByTestId('location-search')).toHaveTextContent('merchant_prefix=Target'))
    expect(screen.queryByRole('region', { name: /details for target/i })).not.toBeInTheDocument()
    await waitFor(() => expect(screen.queryAllByText('Cloudflare')).toHaveLength(0))
  })

  it('renders the detail pane in a bottom sheet on mobile', async () => {
    vi.mocked(useIsMobile).mockReturnValue(true)
    renderPage('/transactions/txn-1')

    const pane = (await screen.findAllByRole('region', { name: /details for target/i }))[0]
    expect(pane.closest('[role="dialog"]')).toHaveClass('bg-overlay')
    expect(pane.closest('.max-h-\\[84\\%\\]')).not.toBeNull()
  })

  it('lists the parts in place of the original after a split, without moving the day total', async () => {
    const user = userEvent.setup()
    renderPage('/transactions/txn-06-groceries')

    const pane = (await screen.findAllByRole('region', { name: /details for whole foods/i }))[0]
    const dayTotals = () => [...document.querySelectorAll('[data-date-group]')].map((group) => group.textContent)
    const totalsBefore = dayTotals()
    await user.click(within(pane).getByRole('button', { name: 'Split' }))

    const editor = await screen.findByRole('dialog', { name: 'Split transaction' })
    const amount = within(editor).getByRole('spinbutton', { name: 'Amount for part 1' })
    await user.clear(amount)
    await user.type(amount, '45.5')
    await user.click(within(editor).getByRole('button', { name: 'Add part' }))
    expect(within(editor).getByRole('spinbutton', { name: 'Amount for part 2' })).toHaveValue(24.5)
    await user.click(within(editor).getByRole('button', { name: /Category for part 2/ }))
    await user.click(screen.getByRole('button', { name: /Pharmacy$/ }))
    await user.click(within(editor).getByRole('button', { name: 'Save split' }))

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    expect(screen.getByTestId('location-pathname')).toHaveTextContent('/transactions')
    expect(await screen.findAllByText('$45.50')).toHaveLength(2)
    expect(screen.getAllByText('$24.50')).toHaveLength(2)
    const rows = screen.getAllByRole('button', { name: 'View details for Whole Foods' })
    expect(rows).toHaveLength(4)
    rows.forEach((row) => expect(row).not.toHaveTextContent('$70.00'))
    expect(document.body).not.toHaveTextContent(/part of|Split of/)
    expect(dayTotals()).toEqual(totalsBefore)
  })

  it('opens a sibling outside the filter through the by-id lookup', async () => {
    const user = userEvent.setup()
    renderPage('/transactions/txn-07-split-a?category_ids=1', 'browser')

    const pane = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    screen.getAllByRole('button', { name: "View details for Trader Joe's" }).forEach((row) => expect(row).not.toHaveTextContent('$35.25'))
    await user.click(await within(pane).findByRole('button', { name: /Party supplies/ }))

    await waitFor(() => expect(screen.getByTestId('location-pathname')).toHaveTextContent('/transactions/txn-07-split-b'))
    const sibling = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    expect(await within(sibling).findByRole('button', { current: true })).toHaveTextContent('$35.25')
    expect(screen.getByTestId('location-search')).toHaveTextContent('category_ids=1')
  })

  it('lands on the first part when the link points at a split original', async () => {
    renderPage('/transactions/txn-07-split')

    await waitFor(() => expect(screen.getByTestId('location-pathname')).toHaveTextContent('/transactions/txn-07-split-a'))
    const pane = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    expect(await within(pane).findByRole('button', { current: true })).toHaveTextContent('$61.15')
  })

  it('shows the restored original after an unsplit', async () => {
    const user = userEvent.setup()
    renderPage('/transactions/txn-07-split-a')

    const pane = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    await user.click(within(pane).getByRole('button', { name: 'Unsplit' }))
    await user.click(within(pane).getByRole('button', { name: 'Confirm unsplit' }))

    await waitFor(() => expect(screen.getByTestId('location-pathname')).toHaveTextContent(/\/transactions\/txn-07-split$/))
    const restored = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    expect(await within(restored).findByRole('button', { name: 'Split' })).toBeEnabled()
    expect(within(restored).getByText('$96.40')).toBeInTheDocument()
    expect(within(restored).queryByRole('region', { name: 'Split' })).not.toBeInTheDocument()
  })

  it('bulk deletes around the selected parts and reports what was skipped', async () => {
    const user = userEvent.setup()
    const bulkDelete = captureMutation<{ transactionIds: string[] }>('BulkDeleteTransactions', { bulkDeleteTransactions: { __typename: 'BulkDeleteTransactionsPayload', deletedCount: 1 } })
    renderPage('/transactions?category_ids=5')

    await screen.findAllByText("Trader Joe's")
    await user.click(screen.getByRole('button', { name: 'Edit Multiple' }))
    await user.click(screen.getAllByRole('checkbox', { name: "Select transaction for Trader Joe's" })[0])
    await user.click(screen.getByRole('button', { name: 'Delete' }))
    const single = screen.getByRole('dialog', { name: 'Delete selected transactions' })
    expect(within(single).getByText('Nothing will be deleted. The selected row is a part of a split.')).toBeInTheDocument()
    expect(within(single).getByRole('button', { name: 'Delete' })).toBeDisabled()
    await user.click(within(single).getByRole('button', { name: 'Cancel' }))

    await user.click(screen.getAllByRole('button', { name: 'Remove Category filter: 🛍️ Shopping' })[0])
    await user.click((await screen.findAllByRole('checkbox', { name: 'Select transaction for Whole Foods' }))[0])
    await user.click(screen.getByRole('button', { name: 'Delete' }))
    const dialog = screen.getByRole('dialog', { name: 'Delete selected transactions' })
    expect(within(dialog).getByText('This will delete 1 of the 2 selected transactions. 1 is a part of a split and will be skipped.')).toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: 'Delete' }))

    await waitFor(() => expect(bulkDelete.input).toEqual({ transactionIds: ['txn-06-groceries'] }))
    expect(await screen.findByText('Deleted 1 transaction. Skipped 1 part of a split transaction.')).toHaveAttribute('role', 'status')
    expect(screen.queryByRole('button', { name: 'Edit' })).not.toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Dismiss' }))
    expect(screen.queryByText(/Deleted 1 transaction/)).not.toBeInTheDocument()
  })

  it('learns which ids are parts from select-all and clears the result note on re-entering bulk mode', async () => {
    const user = userEvent.setup()
    const bulkDelete = captureMutation<{ transactionIds: string[] }>('BulkDeleteTransactions', { bulkDeleteTransactions: { __typename: 'BulkDeleteTransactionsPayload', deletedCount: 12 } })
    renderPage()

    await screen.findAllByText('Target')
    await user.click(screen.getByRole('button', { name: 'Edit Multiple' }))
    await user.click(screen.getByRole('checkbox', { name: 'Select all transactions in current filter' }))
    await screen.findByText('20 selected')
    await user.click(screen.getByRole('button', { name: 'Delete' }))
    const dialog = screen.getByRole('dialog', { name: 'Delete selected transactions' })
    expect(within(dialog).getByText('This will delete 12 of the 20 selected transactions. 8 are parts of a split and will be skipped.')).toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: 'Delete' }))

    expect(await screen.findByText('Deleted 12 transactions. Skipped 8 parts of split transactions.')).toBeInTheDocument()
    expect(bulkDelete.input?.transactionIds).toHaveLength(12)
    expect(bulkDelete.input?.transactionIds.some((id) => id.startsWith('txn-07-split-') || id.startsWith('txn-07-income-') || id.startsWith('txn-07-changed-'))).toBe(false)

    await user.click(await screen.findByRole('button', { name: 'Edit Multiple' }))
    expect(screen.queryByText(/Deleted 12 transactions/)).not.toBeInTheDocument()
  })

  it('keeps pages in order after a split save and an unsplit once a second page was loaded', async () => {
    const user = userEvent.setup()
    paginateStub(8)
    renderPage()

    await screen.findAllByRole('button', { name: /^View details for/ })
    await user.click(screen.getByRole('button', { name: 'Load more' }))
    await waitFor(() => expect(screen.getAllByRole('button', { name: /^View details for/ }).length).toBeGreaterThan(16))

    await user.click(screen.getAllByRole('button', { name: "View details for Trader Joe's" })[0])
    await user.click(within((await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]).getByRole('button', { name: 'Edit split' }))
    const editor = await screen.findByRole('dialog', { name: 'Edit split' })
    await within(editor).findByRole('spinbutton', { name: 'Amount for part 1' })
    await user.click(within(editor).getByRole('button', { name: 'Save split' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    await screen.findAllByRole('button', { name: 'View details for Pizza Hut' })
    expectNewestFirst()

    while (screen.queryByRole('button', { name: 'Load more' })) {
      const shown = screen.getAllByRole('button', { name: /^View details for/ }).length
      await user.click(screen.getByRole('button', { name: 'Load more' }))
      await waitFor(() => expect(screen.getAllByRole('button', { name: /^View details for/ }).length).toBeGreaterThan(shown))
    }
    expect(screen.getAllByRole('button', { name: /^View details for/ })).toHaveLength(40)
    expectNewestFirst()

    await user.click(screen.getAllByRole('button', { name: "View details for Trader Joe's" })[0])
    const pane = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    await user.click(within(pane).getByRole('button', { name: 'Unsplit' }))
    await user.click(within(pane).getByRole('button', { name: 'Confirm unsplit' }))
    await waitFor(() => expect(screen.getAllByText('$96.40').length).toBeGreaterThan(1))
    await screen.findAllByRole('button', { name: 'View details for Pizza Hut' })
    expectNewestFirst()
    expect(desktopDates()[0]).toBe(Date.parse('Jul 12, 2026'))
  })

  it('fetches the list once after a split change on a single page', async () => {
    const user = userEvent.setup()
    const requests = paginateStub(50)
    renderPage('/transactions/txn-07-split-a')

    const pane = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    const before = requests.length
    await user.click(within(pane).getByRole('button', { name: 'Unsplit' }))
    await user.click(within(pane).getByRole('button', { name: 'Confirm unsplit' }))

    await waitFor(() => expect(screen.getAllByText('$96.40').length).toBeGreaterThan(1))
    expect(requests.slice(before)).toEqual([null])
  })

  it('saves a mobile draft that hides the row and still opens the editor', async () => {
    vi.mocked(useIsMobile).mockReturnValue(true)
    const user = userEvent.setup()
    renderPage('/transactions/txn-06-groceries')

    const sheet = await screen.findByRole('dialog', { name: 'Details' })
    await user.click(within(sheet).getByRole('switch', { name: 'Hidden' }))
    await user.click(within(sheet).getByRole('button', { name: 'Split' }))

    const editor = await screen.findByRole('dialog', { name: 'Split transaction' })
    expect(within(editor).getByRole('spinbutton', { name: 'Amount for part 1' })).toHaveValue(70)
    await waitFor(() => expect(screen.queryByRole('button', { name: 'View details for Whole Foods' })).not.toBeInTheDocument())
    expect(screen.getByRole('dialog', { name: 'Split transaction' })).toBeInTheDocument()
  })

  it('reports a failed lookup with a way out, and opens nothing for an unknown id', async () => {
    const user = userEvent.setup()
    mockGraphqlError('TransactionSplit', 'lookup failed')
    const { unmount } = renderPage('/transactions/txn-07-split-b?category_ids=1', 'browser')

    const dialog = await screen.findByRole('dialog', { name: 'Transaction details' })
    expect(await within(dialog).findByText(/Failed to load transaction: .*lookup failed/)).toBeInTheDocument()
    expect(within(dialog).getByRole('button', { name: 'Retry' })).toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: 'Close' }))
    await waitFor(() => expect(screen.getByTestId('location-pathname')).toHaveTextContent(/\/transactions$/))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    unmount()

    const lookup = captureQuery('TransactionSplit', { transaction: null })
    renderPage('/transactions/txn-unknown')
    await screen.findAllByText('Target')
    await waitFor(() => expect(lookup.calls).toBe(1))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
  })

  it('shows the edited amounts on a part whose row was changed earlier in the session', async () => {
    const user = userEvent.setup()
    renderPage('/transactions/txn-07-split-b')

    const pane = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    await user.click(within(pane).getByRole('switch', { name: 'Recurring' }))
    await waitFor(() => expect(within(pane).getByRole('switch', { name: 'Recurring' })).toBeEnabled())
    await user.click(within(pane).getByRole('button', { name: 'Edit split' }))
    const editor = await screen.findByRole('dialog', { name: 'Edit split' })
    for (const [name, value] of [['Amount for part 1', '50'], ['Amount for part 2', '46.4']]) {
      const amount = await within(editor).findByRole('spinbutton', { name })
      await user.clear(amount)
      await user.type(amount, value)
    }
    await user.click(within(editor).getByRole('button', { name: 'Save split' }))

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    await waitFor(() => expect(screen.getAllByText('$46.40')).toHaveLength(2))
    expect(screen.queryByText('$35.25')).not.toBeInTheDocument()
    expect([...document.querySelectorAll('.hidden [data-date-group]')].map((group) => group.textContent)).toContain('Jul 6, 2026$96.40')
  })

  it('does not reopen a deleted transaction, or the pre-split original, from a remembered row on Back', async () => {
    const user = userEvent.setup()
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const lookup = captureQuery('TransactionSplit', { transaction: null })
    const { unmount } = renderPage('/transactions')

    await user.click((await screen.findAllByRole('button', { name: 'View details for Whole Foods' }))[0])
    await user.click(within((await screen.findAllByRole('region', { name: /details for whole foods/i }))[0]).getByRole('button', { name: 'Delete transaction' }))
    await waitFor(() => expect(screen.getByTestId('location-pathname')).toHaveTextContent(/\/transactions$/))
    await user.click(screen.getByRole('button', { name: 'history-back' }))
    await waitFor(() => expect(lookup.calls).toBeGreaterThan(0))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    unmount()
    server.resetHandlers()

    renderPage('/transactions')
    await user.click((await screen.findAllByRole('button', { name: 'View details for Whole Foods' }))[0])
    await user.click(within((await screen.findAllByRole('region', { name: /details for whole foods/i }))[0]).getByRole('button', { name: 'Split' }))
    const editor = await screen.findByRole('dialog', { name: 'Split transaction' })
    const amount = within(editor).getByRole('spinbutton', { name: 'Amount for part 1' })
    await user.clear(amount)
    await user.type(amount, '45.5')
    await user.click(within(editor).getByRole('button', { name: 'Add part' }))
    await user.click(within(editor).getByRole('button', { name: /Category for part 2/ }))
    await user.click(screen.getByRole('button', { name: /Pharmacy$/ }))
    await user.click(within(editor).getByRole('button', { name: 'Save split' }))
    await screen.findAllByText('$45.50')
    await waitFor(() => expect(screen.getByTestId('location-pathname')).toHaveTextContent(/\/transactions$/))

    const gate = holdLookups()
    await user.click(screen.getByRole('button', { name: 'history-back' }))
    expect(await screen.findByRole('dialog', { name: 'Transaction details' })).toHaveTextContent('Loading transaction')
    expect(screen.queryByRole('region', { name: /details for whole foods/i })).not.toBeInTheDocument()
    gate.resolve()
    await waitFor(() => expect(screen.getByTestId('location-pathname')).toHaveTextContent(/txn-06-groceries-part-1$/))
  })

  it('keeps a saved mobile draft when the editor is cancelled before the lookup answers', async () => {
    vi.mocked(useIsMobile).mockReturnValue(true)
    const user = userEvent.setup()
    const updates: unknown[] = []
    server.use(graphql.link('/query').mutation('UpdateTransaction', ({ variables }) => {
      updates.push((variables.input as { updates: unknown }).updates)
      return undefined
    }))
    renderPage('/transactions/txn-06-groceries')

    const sheet = await screen.findByRole('dialog', { name: 'Details' })
    holdLookups()
    await user.click(within(sheet).getByRole('switch', { name: 'Hidden' }))
    await user.click(within(sheet).getByRole('button', { name: 'Split' }))
    await user.click(within(await screen.findByRole('dialog', { name: 'Split transaction' })).getByRole('button', { name: 'Cancel' }))

    const reopened = await screen.findByRole('dialog', { name: 'Details' })
    expect(within(reopened).getByRole('switch', { name: 'Hidden' })).toBeChecked()
    await user.click(within(reopened).getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    expect(updates).toEqual([{ isHidden: true }])
  })

  it('switches to the restored original without closing the dialog when more pages were loaded', async () => {
    const user = userEvent.setup()
    paginateStub(8)
    renderPage()

    await screen.findAllByRole('button', { name: /^View details for/ })
    await user.click(screen.getByRole('button', { name: 'Load more' }))
    await waitFor(() => expect(screen.getAllByRole('button', { name: /^View details for/ }).length).toBeGreaterThan(16))
    await user.click(screen.getAllByRole('button', { name: "View details for Trader Joe's" })[0])
    const pane = (await screen.findAllByRole('region', { name: /details for trader joe's/i }))[0]
    await user.click(within(pane).getByRole('button', { name: 'Unsplit' }))

    const dialogs = new Set<string>()
    const observer = new MutationObserver(() => dialogs.add(screen.queryAllByRole('dialog').map((dialog) => dialog.getAttribute('aria-label')).join('|') || 'none'))
    observer.observe(document.body, { childList: true, subtree: true })
    await user.click(within(pane).getByRole('button', { name: 'Confirm unsplit' }))
    await waitFor(() => expect(screen.getAllByText('$96.40').length).toBeGreaterThan(2))
    await waitFor(() => expect(within(screen.getByRole('dialog')).getByRole('button', { name: 'Split' })).toBeEnabled())
    observer.disconnect()

    expect([...dialogs]).toEqual(["Details for Trader Joe's"])
  })

  it('keeps the list and sends one id request when everything in the filter is selected', async () => {
    const user = userEvent.setup()
    paginateStub(8)
    const idRequests = captureQuery('TransactionIds', (calls) => ({ transactions: calls === 1 ? transactionsConnection({ first: 1000, filter: { isHidden: false } }) : null }))
    renderPage()

    await screen.findAllByRole('button', { name: /^View details for/ })
    await user.click(screen.getByRole('button', { name: 'Edit Multiple' }))
    await user.click(screen.getByRole('checkbox', { name: 'Select all transactions in current filter' }))

    await screen.findByText('20 selected')
    expect(idRequests.calls).toBe(1)
    expect(screen.getAllByRole('checkbox', { name: /^Select transaction for/ })).toHaveLength(16)
  })
})
