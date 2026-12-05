import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useIsMobile } from '../../hooks/useIsMobile'
import { BulkDeleteTransactionsModal } from './BulkDeleteTransactionsModal'

vi.mock('../../hooks/useIsMobile', () => ({ useIsMobile: vi.fn(() => true) }))

afterEach(() => { vi.mocked(useIsMobile).mockReturnValue(true) })

const PARTS_WARNING = "A part can't be deleted on its own, because the rest would no longer add up. To remove one, edit its split."

describe('BulkDeleteTransactionsModal on mobile', () => {
  it('confirms or cancels from the footer', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    const onConfirm = vi.fn()
    render(<BulkDeleteTransactionsModal onClose={onClose} onConfirm={onConfirm} selectedCount={4} />)

    const sheet = screen.getByRole('dialog', { name: 'Delete transactions' })
    expect(within(sheet).getByText('This will delete 4 selected transactions.')).toBeInTheDocument()
    await user.click(within(sheet).getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalledOnce()
    await user.click(within(sheet).getByRole('button', { name: 'Delete' }))
    expect(onConfirm).toHaveBeenCalledOnce()
  })

  it('locks the sheet while deleting and shows errors', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    render(<BulkDeleteTransactionsModal error="Nope" onClose={onClose} onConfirm={vi.fn()} selectedCount={4} submitting />)

    expect(screen.getByText('Nope')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Deleting…' })).toBeDisabled()
    await user.click(screen.getByRole('dialog'))
    expect(onClose).not.toHaveBeenCalled()
  })
})

describe.each([['desktop', false], ['mobile', true]])('bulk delete confirmation with parts on %s', (_name, mobile) => {
  it.each([
    [3, 0, 'This will delete 3 selected transactions.', true],
    [1, 0, 'This will delete 1 selected transaction.', true],
    [4, 2, 'This will delete 2 of the 4 selected transactions. 2 are parts of a split and will be skipped.', true],
    [3, 1, 'This will delete 2 of the 3 selected transactions. 1 is a part of a split and will be skipped.', true],
    [1, 1, 'Nothing will be deleted. The selected row is a part of a split.', false],
    [3, 3, 'Nothing will be deleted. All 3 selected rows are parts of a split.', false],
  ])('%i selected with %i parts', (selectedCount, partCount, text, deletable) => {
    vi.mocked(useIsMobile).mockReturnValue(mobile)
    render(<BulkDeleteTransactionsModal onClose={vi.fn()} onConfirm={vi.fn()} partCount={partCount} selectedCount={selectedCount} />)

    expect(screen.getByText(text)).toBeInTheDocument()
    expect(screen.queryByText(PARTS_WARNING) !== null).toBe(partCount > 0)
    expect(screen.getByRole('button', { name: 'Delete' }).hasAttribute('disabled')).toBe(!deletable)
  })
})
