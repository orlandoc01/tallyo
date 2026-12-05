import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useIsMobile } from '../../hooks/useIsMobile'
import { server } from '../../mocks/server'
import { allTransactions, categories } from '../../mocks/fixtures'
import { captureMutation, deferred, mockQuery } from '../../test/msw'
import { renderWithProviders } from '../../test/renderWithProviders'
import { transactionConnection } from '../../test/transactionConnection'
import { UncategorizedQueue } from './UncategorizedQueue'

vi.mock('../../hooks/useIsMobile', () => ({ useIsMobile: vi.fn(() => false) }))

afterEach(() => { vi.mocked(useIsMobile).mockReturnValue(false) })

const stubRow = (id: string) => allTransactions.find((transaction) => transaction.id === id)!

// The row leaves the queue once `reviewed` holds its id, as it does on the server.
function queueWithout(reviewed: Set<string>) {
  server.use(graphql.link('/query').query('Transactions', () => HttpResponse.json({
    data: { transactions: transactionConnection(allTransactions.filter((transaction) => !transaction.isReviewed && !reviewed.has(transaction.id))) },
  })))
}

const REMAINDER_NOTE = 'The amount changed by $7.00 after this was split. Choose a category for the difference, or edit the split to move it into another part.'

function renderQueue(scopes?: string[]) {
  const onReviewed = vi.fn()
  renderWithProviders(<UncategorizedQueue onReviewed={onReviewed} />, { withGraphql: true, auth: scopes ? { scopes } : undefined })
  return { onReviewed }
}

async function desktopRow(merchant: string) {
  return (await screen.findAllByRole('button', { name: `View details for ${merchant}` }))[0]
}

const actionNames = (row: HTMLElement) => within(row).queryAllByRole('button').map((button) => button.textContent)

describe('UncategorizedQueue split actions', () => {
  it('offers the actions each kind of row allows', async () => {
    const pending = { ...allTransactions.find((transaction) => transaction.id === 'txn-07-pending')!, isReviewed: false }
    const stubQueue = allTransactions.filter((transaction) => !transaction.isReviewed)
    mockQuery('Transactions', { transactions: transactionConnection([...stubQueue, pending]) })
    renderQueue()

    expect(actionNames(await desktopRow('Cloudflare'))).toEqual(['❓uncategorized', 'Split'])
    expect(actionNames(await desktopRow('Chipotle'))).toEqual(['🍽️Restaurants & Bars', 'Split', 'Approve'])
    expect(actionNames(await desktopRow('Pizza Hut'))).toEqual(['🍽️Restaurants & Bars', 'Approve'])
    expect(actionNames(await desktopRow('Shake Shack'))).toEqual(['❓uncategorized', 'Edit split'])

    expect(screen.getByRole('button', { name: 'Split Cloudflare' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Choose category for Cloudflare' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Split Chipotle' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Approve Chipotle' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Choose category for Chipotle' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Split Pizza Hut' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Edit split for Shake Shack' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Choose category for Shake Shack' })).toBeInTheDocument()
  })

  it('puts the amber note under a remainder row only', async () => {
    renderQueue()

    expect(await screen.findAllByText(REMAINDER_NOTE)).toHaveLength(2)
    expect(screen.getAllByText('Remainder')[0]).toHaveClass('text-[var(--tint-amber-text)]')
    expect((await desktopRow('Shake Shack')).parentElement).toHaveTextContent(REMAINDER_NOTE)
    expect((await desktopRow('Cloudflare')).parentElement).not.toHaveTextContent('The amount changed')
  })

  it('opens the editor straight from Split and closes it on Cancel', async () => {
    const user = userEvent.setup()
    renderQueue()

    await user.click(within(await desktopRow('Chipotle')).getByRole('button', { name: 'Split' }))
    const editor = await screen.findByRole('dialog', { name: 'Split transaction' })
    expect(within(editor).getByRole('spinbutton', { name: 'Amount for part 1' })).toHaveValue(18.2)
    expect(screen.queryByRole('region', { name: /details for chipotle/i })).not.toBeInTheDocument()

    await user.click(within(editor).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('edits the split of a remainder row and refetches the queue after the save', async () => {
    const user = userEvent.setup()
    const { onReviewed } = renderQueue()

    await user.click(await screen.findByRole('button', { name: 'Edit split for Shake Shack' }))
    const editor = await screen.findByRole('dialog', { name: 'Edit split' })
    await user.click(await within(editor).findByRole('button', { name: /Category for part 3/ }))
    await user.click(screen.getByRole('button', { name: /Shopping$/ }))
    await user.click(within(editor).getByRole('button', { name: 'Save split' }))

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    await waitFor(() => expect(screen.queryByText(REMAINDER_NOTE)).not.toBeInTheDocument())
    expect(onReviewed).toHaveBeenCalled()
    expect(screen.getAllByText('Cloudflare').length).toBeGreaterThan(0)
  })

  it('categorizes from Choose category on a mobile row', async () => {
    const user = userEvent.setup()
    const remainder = allTransactions.find((transaction) => transaction.id === 'txn-07-changed-remainder')!
    const updateTransaction = captureMutation('UpdateTransaction', {
      updateTransaction: { __typename: 'UpdateTransactionPayload', transaction: { ...remainder, category: categories[4], isReviewed: true } },
    })
    renderQueue()

    await user.click(await screen.findByRole('button', { name: 'Choose category for Shake Shack' }))
    await user.click(screen.getByRole('button', { name: /Shopping$/ }))

    await waitFor(() => expect(updateTransaction.input).toEqual({ id: 'txn-07-changed-remainder', updates: { categoryId: '5' } }))
  })

  it('gives a categorized, unreviewed part both actions inside the action column', async () => {
    mockQuery('Transactions', { transactions: transactionConnection([{ ...stubRow('txn-07-changed-remainder'), category: categories[4] }]) })
    renderQueue()

    const row = await desktopRow('Shake Shack')
    expect(actionNames(row)).toEqual(['🛍️Shopping', 'Edit split', 'Approve'])
    expect(row.lastElementChild).toHaveClass('w-[152px]')
    expect(screen.getAllByText('Remainder')[0]).toHaveClass('text-[var(--tint-gray-text)]')
    expect(screen.queryByText(/The amount changed by/)).not.toBeInTheDocument()
  })

  it('closes the details when a category change marks the row reviewed', async () => {
    const user = userEvent.setup()
    const reviewed = new Set<string>()
    queueWithout(reviewed)
    captureMutation('UpdateTransaction', { updateTransaction: { __typename: 'UpdateTransactionPayload', transaction: { ...stubRow('txn-cloudflare'), category: categories[0], isReviewed: true } } })
    renderQueue()

    await user.click(await desktopRow('Cloudflare'))
    const pane = await screen.findByRole('region', { name: /details for cloudflare/i })
    reviewed.add('txn-cloudflare')
    await user.click(within(pane).getByRole('button', { name: /uncategorized/ }))
    await user.click(screen.getByRole('button', { name: /Groceries$/ }))

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    await waitFor(() => expect(screen.queryByText('Cloudflare')).not.toBeInTheDocument())
  })

  it('opens the editor from the mobile sheet after a draft save that takes the row out of the queue', async () => {
    vi.mocked(useIsMobile).mockReturnValue(true)
    const user = userEvent.setup()
    const reviewed = new Set<string>()
    queueWithout(reviewed)
    const updateTransaction = captureMutation('UpdateTransaction', { updateTransaction: { __typename: 'UpdateTransactionPayload', transaction: { ...stubRow('txn-cloudflare'), category: categories[0], isReviewed: true } } })
    renderQueue()

    await user.click(await desktopRow('Cloudflare'))
    const sheet = await screen.findByRole('dialog', { name: 'Details' })
    await user.click(within(sheet).getByRole('button', { name: /^category/i }))
    await user.click(within(sheet).getByRole('radio', { name: 'Groceries' }))
    reviewed.add('txn-cloudflare')
    await user.click(within(sheet).getByRole('button', { name: 'Split' }))

    const editor = await screen.findByRole('dialog', { name: 'Split transaction' })
    expect(updateTransaction.input).toEqual({ id: 'txn-cloudflare', updates: { categoryId: '1' } })
    expect(within(editor).getByRole('button', { name: /^Category for part 1 .*Groceries$/ })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('button', { name: 'View details for Cloudflare' })).not.toBeInTheDocument())
    expect(screen.getByRole('dialog', { name: 'Split transaction' })).toBeInTheDocument()

    await user.click(within(screen.getByRole('dialog', { name: 'Split transaction' })).getByRole('button', { name: 'Cancel' }))
    expect(await screen.findByRole('region', { name: /details for cloudflare/i })).toBeInTheDocument()
  })

  it('shows the restored original straight after an unsplit, before its lookup answers', async () => {
    const user = userEvent.setup()
    const gate = deferred()
    let holdLookups = false
    const hold = async () => {
      if (holdLookups) await gate.wait()
      return undefined
    }
    server.use(graphql.link('/query').query('TransactionSplit', hold), graphql.link('/query').query('Transactions', hold))
    renderQueue()

    await user.click(await desktopRow('Shake Shack'))
    const pane = await screen.findByRole('region', { name: /details for shake shack/i })
    await within(pane).findByRole('button', { current: true })
    await user.click(within(pane).getByRole('button', { name: 'Unsplit' }))
    holdLookups = true
    await user.click(within(pane).getByRole('button', { name: 'Confirm unsplit' }))

    await waitFor(() => expect(within(screen.getByRole('region', { name: /details for shake shack/i })).getByRole('button', { name: 'Split' })).toBeInTheDocument())
    const restored = screen.getByRole('region', { name: /details for shake shack/i })
    expect(within(restored).getByText('$57.00')).toBeInTheDocument()
    expect(within(restored).queryByRole('region', { name: 'Split' })).not.toBeInTheDocument()
    gate.resolve()

    await waitFor(() => expect(within(screen.getAllByRole('button', { name: 'View details for Shake Shack' })[0]).getByText('$57.00')).toBeInTheDocument())
    expect(screen.queryByText(REMAINDER_NOTE)).not.toBeInTheDocument()
    expect(screen.getByRole('region', { name: /details for shake shack/i })).toBeInTheDocument()
  })

  it('keeps the details open while an already-reviewed sibling is edited', async () => {
    const user = userEvent.setup()
    renderQueue()

    await user.click(await desktopRow('Shake Shack'))
    await user.click(await within(await screen.findByRole('region', { name: /details for shake shack/i })).findByRole('button', { name: /Team lunch/ }))
    await waitFor(() => expect(within(screen.getByRole('region', { name: /details for shake shack/i })).getByRole('button', { current: true })).toHaveTextContent('Team lunch'))
    await user.click(within(screen.getByRole('region', { name: /details for shake shack/i })).getByRole('switch', { name: 'Recurring' }))

    await waitFor(() => expect(allTransactions.find((transaction) => transaction.id === 'txn-07-changed-b')?.isRecurring).toBe(true))
    await waitFor(() => expect(within(screen.getByRole('region', { name: /details for shake shack/i })).getByRole('switch', { name: 'Recurring' })).toBeEnabled())
    expect(within(screen.getByRole('region', { name: /details for shake shack/i })).getByRole('button', { current: true })).toHaveTextContent('Team lunch')
  })

  it('offers no split action without write:transactions', async () => {
    renderQueue(['read:transactions'])

    expect(actionNames(await desktopRow('Chipotle'))).toEqual(['🍽️Restaurants & Bars', 'Approve'])
    expect(screen.queryByRole('button', { name: /^(Split|Edit split)/ })).not.toBeInTheDocument()
  })
})
