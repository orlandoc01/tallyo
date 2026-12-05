import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useIsMobile } from '../../hooks/useIsMobile'
import { categories, transactions, uncategorizedCategory } from '../../mocks/fixtures'
import { findTransaction } from '../../mocks/splitLedger'
import { captureMutation, mockGraphqlError } from '../../test/msw'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import type { Transaction } from '../../types/graphql'
import { SplitTransactionModal } from './SplitTransactionModal'

vi.mock('../../hooks/useIsMobile', () => ({ useIsMobile: vi.fn(() => false) }))

afterEach(() => { vi.mocked(useIsMobile).mockReturnValue(false) })

function renderEditor(original: Transaction, parts: Transaction[] = []) {
  const onCancel = vi.fn()
  const onSaved = vi.fn()
  render(<SplitTransactionModal categories={categories} onCancel={onCancel} onSaved={onSaved} original={original} parts={parts} />, { wrapper: GraphqlTestProvider })
  return { onCancel, onSaved }
}

function changedSplit() {
  const original = findTransaction('txn-07-changed')
  if (!original) throw new Error('missing fixture')
  return original
}

describe.each([['desktop', false], ['mobile', true]])('split editor on %s', (_name, mobile) => {
  it('opens a new split with one line, the live message and Save disabled', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const { onCancel } = renderEditor(transactions[0])

    const dialog = screen.getByRole('dialog', { name: 'Split transaction' })
    expect(within(dialog).getByText('Divide the transaction into parts. Each part gets its own category and shows as its own row.')).toBeInTheDocument()
    expect(within(dialog).getByText('Use positive amounts for spending and negative amounts for refunds or credits.')).toBeInTheDocument()
    expect(within(dialog).getByRole('spinbutton', { name: 'Amount for part 1' })).toHaveValue(62.3)
    expect(within(dialog).getByRole('button', { name: 'Remove part 1' })).toBeDisabled()
    expect(within(dialog).getByRole('status')).toHaveTextContent('A split needs at least two parts.')
    expect(within(dialog).getByRole('button', { name: 'Save split' })).toBeDisabled()
    expect(within(dialog).queryByText('Remainder')).not.toBeInTheDocument()
    expect(within(dialog).queryByText(/The bank changed this charge/)).not.toBeInTheDocument()

    await user.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    expect(onCancel).toHaveBeenCalledTimes(1)
  })

  it('saves a new split made of two parts', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const splitTransaction = captureMutation('SplitTransaction', { splitTransaction: { __typename: 'SplitTransactionPayload', transaction: transactions[0] } })
    const { onSaved } = renderEditor(transactions[0])

    const amount = screen.getByRole('spinbutton', { name: 'Amount for part 1' })
    await user.clear(amount)
    await user.type(amount, '40')
    expect(screen.getAllByText('$22.30').length).toBeGreaterThan(0)
    await user.click(screen.getByRole('button', { name: 'Add part' }))
    expect(screen.getByRole('spinbutton', { name: 'Amount for part 2' })).toHaveValue(22.3)
    await user.click(screen.getByRole('button', { name: /Category for part 2/ }))
    await user.click(screen.getByRole(mobile ? 'radio' : 'button', { name: /Shopping$/ }))
    await user.type(screen.getByRole('textbox', { name: 'Note for part 2' }), 'Gift')
    await user.click(screen.getByRole('button', { name: 'Save split' }))

    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1))
    expect(splitTransaction.input).toEqual({ id: 'txn-1', parts: [{ amount: 40, categoryId: '1', notes: '' }, { amount: 22.3, categoryId: '5', notes: 'Gift' }] })
  })

  it('shows the banner and the remainder highlight only while the remainder line has no category', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const original = changedSplit()
    renderEditor(original, original.splitParts)

    const dialog = screen.getByRole('dialog', { name: 'Edit split' })
    expect(within(dialog).getByText(/The bank changed this charge from \$50\.00 to \$57\.00 after it was split\. The \$7\.00 difference is in the remainder part\./)).toBeInTheDocument()
    expect(within(dialog).getByText('Needs a category')).toBeInTheDocument()
    expect(within(dialog).getByText('Remainder')).toHaveClass('text-[var(--tint-amber-text)]')
    expect(dialog.querySelector('[data-remainder="needs-category"]')).not.toBeNull()
    expect(within(dialog).getByRole('button', { name: /Category for part 3/ })).toHaveClass('border-[var(--tint-amber-border)]')

    await user.click(within(dialog).getByRole('button', { name: /Category for part 3/ }))
    await user.click(screen.getByRole(mobile ? 'radio' : 'button', { name: /Shopping$/ }))

    expect(within(dialog).getByRole('button', { name: /Category for part 3/ })).not.toHaveClass('border-[var(--tint-amber-border)]')

    expect(within(dialog).queryByText(/The bank changed this charge/)).not.toBeInTheDocument()
    expect(within(dialog).queryByText('Needs a category')).not.toBeInTheDocument()
    expect(within(dialog).getByText('Remainder')).toHaveClass('text-[var(--tint-gray-text)]')
    expect(dialog.querySelector('[data-remainder="categorized"]')).not.toBeNull()
    expect(within(dialog).getByRole('button', { name: 'Save split' })).toBeEnabled()
  })

  it('keeps the remainder highlight and blocks Save when Uncategorized is picked', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const original = changedSplit()
    render(<SplitTransactionModal categories={[uncategorizedCategory, ...categories]} onCancel={vi.fn()} onSaved={vi.fn()} original={original} parts={original.splitParts} />, { wrapper: GraphqlTestProvider })

    const dialog = screen.getByRole('dialog', { name: 'Edit split' })
    await user.click(within(dialog).getByRole('button', { name: /Category for part 3/ }))
    await user.click(screen.getByRole(mobile ? 'radio' : 'button', { name: /uncategorized$/ }))

    expect(within(dialog).getByText(/The bank changed this charge/)).toBeInTheDocument()
    expect(within(dialog).getByText('Needs a category')).toBeInTheDocument()
    expect(dialog.querySelector('[data-remainder="needs-category"]')).not.toBeNull()
    expect(within(dialog).getAllByRole('status').some((status) => status.textContent === 'Choose a category for each part.')).toBe(true)
    expect(within(dialog).getByRole('button', { name: 'Save split' })).toBeDisabled()
  })

  it('moves focus to Add part when a part is removed', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    const original = changedSplit()
    renderEditor(original, original.splitParts)
    const dialog = screen.getByRole('dialog', { name: 'Edit split' })

    await user.click(within(dialog).getByRole('button', { name: 'Remove part 2' }))

    expect(within(dialog).getByRole('button', { name: 'Add part' })).toHaveFocus()
  })

  it('focuses the first amount and names each category control with its value', () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const original = changedSplit()
    renderEditor(original, original.splitParts)

    expect(screen.getByRole('spinbutton', { name: 'Amount for part 1' })).toHaveFocus()
    expect(screen.getByRole('button', { name: /^Category for part 1 .*Restaurants & Bars$/ })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Category for part 3 .*Choose category$/ })).toBeInTheDocument()
  })

  it('keeps a server error in the editor', async () => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    const user = userEvent.setup()
    mockGraphqlError('SplitTransaction', 'split transactions are not supported yet', { kind: 'mutation' })
    const original = findTransaction('txn-07-split')!
    const { onSaved } = renderEditor(original, original.splitParts)

    await user.click(screen.getByRole('button', { name: 'Save split' }))

    expect(await screen.findByText(/split transactions are not supported yet/)).toBeInTheDocument()
    expect(screen.getByRole('dialog', { name: 'Edit split' })).toBeInTheDocument()
    expect(onSaved).not.toHaveBeenCalled()
  })
})
