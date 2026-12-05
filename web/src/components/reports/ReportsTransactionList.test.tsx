import { screen, waitFor, within } from '@testing-library/react'
import { useState } from 'react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { categories } from '../../mocks/fixtures'
import { server } from '../../mocks/server'
import { deferred, paginateTransactions } from '../../test/msw'
import { renderWithProviders } from '../../test/renderWithProviders'
import { useIsMobile } from '../../hooks/useIsMobile'
import type { TransactionSort, TransactionsInput } from '../../types/graphql'
import { ReportsTransactionList } from './ReportsTransactionList'

vi.mock('../../hooks/useIsMobile', () => ({ useIsMobile: vi.fn(() => false) }))

const PAGE_SIZE = 8
// Each row renders once in the desktop table and once in the mobile list.
const FIRST_PAGE_BUTTONS = PAGE_SIZE * 2
const DETAILS_BUTTON = /^View details for/
const DATE_DESC: TransactionSort = { field: 'DATE', direction: 'DESC' }

class AlwaysIntersectingObserver {
  constructor(private readonly callback: (entries: Array<{ isIntersecting: boolean }>) => void) {}
  observe() { this.callback([{ isIntersecting: true }]) }
  disconnect() {}
}

function SortableList() {
  const [sort, setSort] = useState(DATE_DESC)
  return <ReportsTransactionList categories={categories} onCategoryUpdated={vi.fn()} onSortChange={setSort} sort={sort} transactionFilter={{}} />
}

afterEach(() => {
  vi.mocked(useIsMobile).mockReturnValue(false)
  vi.unstubAllGlobals()
})

describe('ReportsTransactionList sort control', () => {
  it('cycles the sort on desktop', async () => {
    const user = userEvent.setup()
    const onSortChange = vi.fn()
    renderWithProviders(<ReportsTransactionList categories={categories} onCategoryUpdated={vi.fn()} onSortChange={onSortChange} sort={{ field: 'DATE', direction: 'DESC' }} transactionFilter={{}} />, { withGraphql: true })

    await user.click(screen.getAllByRole('button', { name: 'Sort: Date new → old' })[0])
    expect(onSortChange).toHaveBeenCalledWith({ field: 'DATE', direction: 'ASC' })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('opens a picker sheet on mobile and applies the chosen sort', async () => {
    vi.mocked(useIsMobile).mockReturnValue(true)
    const user = userEvent.setup()
    const onSortChange = vi.fn()
    renderWithProviders(<ReportsTransactionList categories={categories} onCategoryUpdated={vi.fn()} onSortChange={onSortChange} sort={{ field: 'DATE', direction: 'DESC' }} transactionFilter={{}} />, { withGraphql: true })

    await user.click(screen.getAllByRole('button', { name: 'Sort: Date new → old' })[0])
    const sheet = screen.getByRole('dialog', { name: 'Sort' })
    expect(within(sheet).getByRole('radio', { name: 'Date new → old' })).toHaveAttribute('aria-checked', 'true')
    await user.click(within(sheet).getByRole('radio', { name: 'Amount high → low' }))
    expect(onSortChange).toHaveBeenCalledWith({ field: 'AMOUNT', direction: 'DESC' })
    expect(screen.queryByRole('dialog', { name: 'Sort' })).not.toBeInTheDocument()
  })
})

describe('ReportsTransactionList paging', () => {
  it('loads the next page while keeping the rows already shown', async () => {
    const user = userEvent.setup()
    const nextPage = deferred()
    paginateTransactions(PAGE_SIZE, nextPage)
    renderWithProviders(<ReportsTransactionList categories={categories} onCategoryUpdated={vi.fn()} onSortChange={vi.fn()} sort={DATE_DESC} transactionFilter={{}} />, { withGraphql: true })

    await screen.findAllByRole('button', { name: DETAILS_BUTTON })
    await user.click(screen.getByRole('button', { name: 'Load more' }))
    expect(screen.getAllByRole('button', { name: DETAILS_BUTTON })).toHaveLength(FIRST_PAGE_BUTTONS)

    nextPage.resolve()
    await waitFor(() => expect(screen.getAllByRole('button', { name: DETAILS_BUTTON }).length).toBeGreaterThan(FIRST_PAGE_BUTTONS))
  })

  it('keeps the loaded rows and offers one retry when a later page fails', async () => {
    vi.stubGlobal('IntersectionObserver', AlwaysIntersectingObserver)
    const user = userEvent.setup()
    let failedRequests = 0
    paginateTransactions(PAGE_SIZE)
    server.use(graphql.link('/query').query('Transactions', ({ variables }) => {
      const input = variables.input as TransactionsInput
      if (!input.after) return undefined
      failedRequests += 1
      return HttpResponse.json({ errors: [{ message: 'later page failed' }] })
    }))
    renderWithProviders(<ReportsTransactionList categories={categories} onCategoryUpdated={vi.fn()} onSortChange={vi.fn()} sort={DATE_DESC} transactionFilter={{}} />, { withGraphql: true })

    const retry = await screen.findByRole('button', { name: "Couldn't load more — retry" })
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(failedRequests).toBe(1)
    expect(screen.getAllByRole('button', { name: DETAILS_BUTTON })).toHaveLength(FIRST_PAGE_BUTTONS)

    paginateTransactions(PAGE_SIZE)
    await user.click(retry)
    await waitFor(() => expect(screen.getAllByRole('button', { name: DETAILS_BUTTON }).length).toBeGreaterThan(FIRST_PAGE_BUTTONS))
  })

  it('returns to the first page without the old cursor when the sort changes', async () => {
    const user = userEvent.setup()
    const requests = paginateTransactions(PAGE_SIZE)
    renderWithProviders(<SortableList />, { withGraphql: true })

    await screen.findAllByRole('button', { name: DETAILS_BUTTON })
    await user.click(screen.getByRole('button', { name: 'Load more' }))
    await waitFor(() => expect(screen.getAllByRole('button', { name: DETAILS_BUTTON }).length).toBeGreaterThan(FIRST_PAGE_BUTTONS))
    const requestsBeforeSort = requests.length

    await user.click(screen.getAllByRole('button', { name: 'Sort: Date new → old' })[0])
    await screen.findAllByRole('button', { name: 'Sort: Date old → new' })
    await waitFor(() => expect(requests.length).toBeGreaterThan(requestsBeforeSort))
    await waitFor(() => expect(screen.getAllByRole('button', { name: DETAILS_BUTTON })).toHaveLength(FIRST_PAGE_BUTTONS))
    expect(requests.slice(requestsBeforeSort)).toEqual([null])
  })
})
