import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useIsMobile } from '../../hooks/useIsMobile'
import { allTransactions, categories } from '../../mocks/fixtures'
import { graphql, HttpResponse } from 'msw'
import { server } from '../../mocks/server'
import { captureMutation, deferred, mockGraphqlError } from '../../test/msw'
import { renderWithProviders } from '../../test/renderWithProviders'
import type { Transaction } from '../../types/graphql'
import { TransactionDetailsOverlay } from './TransactionDetailsOverlay'

vi.mock('../../hooks/useIsMobile', () => ({ useIsMobile: vi.fn(() => false) }))

afterEach(() => { vi.mocked(useIsMobile).mockReturnValue(false) })

const PENDING_REASON = "Pending transactions can't be split. The bank replaces this one when it posts."
const row = (id: string) => allTransactions.find((transaction) => transaction.id === id)!

function renderDetails(transaction: Transaction, { initialView, scopes }: { initialView?: 'details' | 'split'; scopes?: string[] } = {}) {
  const handlers = { onClose: vi.fn(), onOpenTransaction: vi.fn(), onSplitChange: vi.fn(), onUpdate: vi.fn() }
  renderWithProviders(
    <TransactionDetailsOverlay categories={categories} initialView={initialView} label="Details" titleId="details-title" transaction={transaction} {...handlers} />,
    { withGraphql: true, auth: scopes ? { scopes } : undefined },
  )
  return handlers
}

describe.each([['desktop', false], ['mobile', true]])('split details on %s', (_name, mobile) => {
  it('shows the split block with siblings for a part and opens a sibling', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const { onOpenTransaction } = renderDetails(row('txn-07-split-a'))

    const block = screen.getByRole('region', { name: 'Split' })
    expect(within(block).getByText('Split of $96.40')).toBeInTheDocument()
    const current = await within(block).findByRole('button', { current: true })
    expect(current).toHaveTextContent('This part')
    expect(current).toHaveTextContent('$61.15')
    const sibling = within(block).getByRole('button', { name: /Party supplies/ })
    expect(sibling).toHaveTextContent('$35.25')
    expect(within(block).queryByText(/The bank changed this charge/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Delete transaction' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Split' })).not.toBeInTheDocument()
    if (mobile) {
      expect(screen.getByText('part of $96.40')).toBeInTheDocument()
      expect(within(block).getByText('2 parts')).toBeInTheDocument()
    }

    await user.click(current)
    expect(onOpenTransaction).not.toHaveBeenCalled()
    await user.click(sibling)
    expect(onOpenTransaction).toHaveBeenCalledWith(expect.objectContaining({ id: 'txn-07-split-b' }))
  })

  it('shows the bank-change note while the remainder line has no category', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    renderDetails(row('txn-07-changed-remainder'))

    const block = screen.getByRole('region', { name: 'Split' })
    expect(await within(block).findByText('The bank changed this charge from $50.00 to $57.00 after it was split. The difference is in the remainder part.')).toBeInTheDocument()
    expect(within(block).getByText('Remainder')).toHaveClass('text-[var(--tint-amber-text)]')
  })

  it('shows mixed signs as transaction amounts', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    renderDetails(row('txn-07-income-b'))

    const block = screen.getByRole('region', { name: 'Split' })
    expect(within(block).getByText('Split of +$3,000.00')).toBeInTheDocument()
    expect(await within(block).findByText('+$4,200.00')).toHaveClass('text-positive')
    expect(within(block).getByText('$900.00')).toBeInTheDocument()
  })

  it('shows an error in place of the list when siblings fail to load, and still unsplits', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    mockGraphqlError('TransactionSplit', 'lookup failed')
    renderDetails(row('txn-07-split-a'))

    expect(await screen.findByText(/lookup failed/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Unsplit' })).toBeEnabled()
    expect(screen.getByRole('button', { name: 'Edit split' })).toBeEnabled()
  })

  it('unsplits in two steps and opens the restored original', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const { onOpenTransaction, onSplitChange } = renderDetails(row('txn-07-split-a'))
    await screen.findByRole('button', { current: true })

    await user.click(screen.getByRole('button', { name: 'Unsplit' }))
    expect(onSplitChange).not.toHaveBeenCalled()
    if (mobile) {
      expect(screen.getByText("Trader Joe's returns to Review as one $96.40 transaction.")).toBeInTheDocument()
      await user.click(screen.getByRole('button', { name: 'Tap again to confirm' }))
    } else {
      expect(screen.getByText("This removes the 2 parts. Trader Joe's goes back to one $96.40 transaction and returns to Review.")).toHaveAttribute('role', 'status')
      await user.click(screen.getByRole('button', { name: 'Cancel' }))
      expect(screen.queryByText(/This removes the 2 parts/)).not.toBeInTheDocument()
      await user.click(screen.getByRole('button', { name: 'Unsplit' }))
      await user.click(screen.getByRole('button', { name: 'Confirm unsplit' }))
    }

    await waitFor(() => expect(onOpenTransaction).toHaveBeenCalledWith(expect.objectContaining({ id: 'txn-07-split', isReviewed: false })))
    expect(onSplitChange).toHaveBeenCalledTimes(1)
    expect(allTransactions.some((transaction) => transaction.splitParent?.id === 'txn-07-split')).toBe(false)
  })

  it('keeps an unsplit error on the details', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    mockGraphqlError('UnsplitTransaction', 'split transactions are not supported yet', { kind: 'mutation' })
    const { onOpenTransaction } = renderDetails(row('txn-07-split-a'))

    await user.click(screen.getByRole('button', { name: 'Unsplit' }))
    await user.click(screen.getByRole('button', { name: mobile ? 'Tap again to confirm' : 'Confirm unsplit' }))

    expect(await screen.findByText(/split transactions are not supported yet/)).toBeInTheDocument()
    expect(onOpenTransaction).not.toHaveBeenCalled()
  })

  it('offers Split on a posted transaction, replaces the details with the editor and returns on Cancel', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const { onClose } = renderDetails(row('txn-1'))

    expect(screen.queryByRole('region', { name: 'Split' })).not.toBeInTheDocument()
    expect(screen.queryByText(/part of/)).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Delete transaction' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Split' }))

    expect(await screen.findByRole('dialog', { name: 'Split transaction' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: /details for target/i })).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.getByRole('region', { name: /details for target/i })).toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()
  })

  it('opens the editor on the original from a part and closes after a save', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const { onClose, onSplitChange } = renderDetails(row('txn-07-split-b'))

    await user.click(screen.getByRole('button', { name: 'Edit split' }))
    const editor = await screen.findByRole('dialog', { name: 'Edit split' })
    expect(await within(editor).findByRole('spinbutton', { name: 'Amount for part 1' })).toHaveValue(61.15)
    expect(within(editor).getByRole('textbox', { name: 'Note for part 2' })).toHaveValue('Party supplies')
    await user.click(within(editor).getByRole('button', { name: 'Save split' }))

    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1))
    expect(onSplitChange).toHaveBeenCalledTimes(1)
  })

  it('closes on Cancel when opened straight into the editor', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const { onClose } = renderDetails(row('txn-1'), { initialView: 'split' })

    await user.click(within(screen.getByRole('dialog', { name: 'Split transaction' })).getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalledTimes(1)
  })

  it.each([['txn-1', 'Split'], ['txn-07-split-a', 'Edit split']])('moves focus into the editor for %s and back to the %s button on Cancel', async (id, action) => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    renderDetails(row(id))

    screen.getByRole('button', { name: action }).focus()
    await user.keyboard('{Enter}')
    expect(await screen.findByRole('spinbutton', { name: 'Amount for part 1' })).toHaveFocus()

    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.getByRole('button', { name: action })).toHaveFocus()
  })

  it('shows loading, then a retryable error with a way out, when the editor cannot load the original', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const gate = deferred()
    server.use(graphql.link('/query').query('TransactionSplit', async () => {
      await gate.wait()
      return HttpResponse.json({ errors: [{ message: 'lookup failed' }] })
    }))
    const { onClose } = renderDetails(row('txn-07-split-a'), { initialView: 'split' })

    const dialog = screen.getByRole('dialog', { name: 'Edit split' })
    expect(within(dialog).getByText('Loading transaction')).toBeInTheDocument()
    gate.resolve()
    expect(await within(dialog).findByText(/Failed to load transaction: .*lookup failed/)).toBeInTheDocument()
    expect(within(dialog).getByRole('button', { name: 'Retry' })).toBeInTheDocument()

    await user.click(within(dialog).getByRole('button', { name: /^Close/ }))
    expect(onClose).toHaveBeenCalledTimes(1)
  })

  it('disables Split on a pending transaction and shows the reason as text', () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    renderDetails(row('txn-07-pending'))

    expect(screen.getByRole('button', { name: 'Split' })).toBeDisabled()
    expect(screen.getByText(PENDING_REASON)).toBeInTheDocument()
  })

  it('offers no split action without write:transactions', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const { unmount } = renderWithProviders(
      <TransactionDetailsOverlay categories={categories} label="Details" onClose={vi.fn()} titleId="details-title" transaction={row('txn-07-split-a')} />,
      { withGraphql: true, auth: { scopes: ['read:transactions'] } },
    )
    await within(screen.getByRole('region', { name: 'Split' })).findByRole('button', { current: true })
    expect(screen.queryByRole('button', { name: 'Edit split' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Unsplit' })).not.toBeInTheDocument()
    unmount()

    renderDetails(row('txn-07-pending'), { scopes: ['read:transactions'] })
    expect(screen.queryByRole('button', { name: 'Split' })).not.toBeInTheDocument()
    expect(screen.queryByText(PENDING_REASON)).not.toBeInTheDocument()
  })
})

describe('split from the mobile details sheet with a dirty draft', () => {
  it('saves the draft first, then opens the editor', async () => {
    vi.mocked(useIsMobile).mockReturnValue(true)
    const user = userEvent.setup()
    const updateTransaction = captureMutation<{ id: string; updates: Record<string, unknown> }>('UpdateTransaction', {
      updateTransaction: { __typename: 'UpdateTransactionPayload', transaction: { ...row('txn-1'), isHidden: true } },
    })
    const { onUpdate } = renderDetails(row('txn-1'))

    await user.click(screen.getByRole('switch', { name: 'Hidden' }))
    await user.click(screen.getByRole('button', { name: 'Split' }))

    expect(await screen.findByRole('dialog', { name: 'Split transaction' })).toBeInTheDocument()
    expect(updateTransaction.input).toEqual({ id: 'txn-1', updates: { isHidden: true } })
    expect(onUpdate).toHaveBeenCalledTimes(1)
  })

  it('stays on the sheet with the error when that save fails', async () => {
    vi.mocked(useIsMobile).mockReturnValue(true)
    const user = userEvent.setup()
    mockGraphqlError('UpdateTransaction', 'save failed', { kind: 'mutation' })
    renderDetails(row('txn-1'))

    await user.click(screen.getByRole('switch', { name: 'Hidden' }))
    await user.click(screen.getByRole('button', { name: 'Split' }))

    expect(await screen.findByText(/save failed/)).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: 'Split transaction' })).not.toBeInTheDocument()
  })
})
