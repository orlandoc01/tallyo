import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useRef, useState } from 'react'
import { MemoryRouter } from 'react-router'
import { describe, expect, it, vi } from 'vitest'
import { IdleWarning } from '../../auth/IdleWarning'
import { categories } from '../../mocks/fixtures'
import { SnapshotAssetPicker } from '../institutions/SnapshotAssetPicker'
import { CategoryDropdown } from '../transactions/CategoryDropdown'
import { FilterDropdown } from './FilterChip'
import { Modal } from './Modal'

function CategoryField() {
  const anchorRef = useRef<HTMLButtonElement>(null)
  const [open, setOpen] = useState(false)
  return (
    <>
      <button onClick={() => setOpen(true)} ref={anchorRef} type="button">Category</button>
      <CategoryDropdown anchorRef={anchorRef} categories={categories} isOpen={open} onClose={() => setOpen(false)} onSelect={() => setOpen(false)} />
    </>
  )
}

describe('Modal size', () => {
  it('caps the 2xl panel at 860px', () => {
    render(<Modal label="Wide" onClose={vi.fn()} size="2xl">wide</Modal>)
    expect(screen.getByRole('dialog', { name: 'Wide' })).toHaveClass('max-w-[860px]')
  })
})

describe('Modal Escape', () => {
  it('closes only the topmost of two modals, also after the outer one re-renders with a new onClose', async () => {
    const user = userEvent.setup()
    const closeOuter = vi.fn()
    const closeInner = vi.fn()
    const tree = (inner: boolean) => (
      <>
        <Modal label="Outer" onClose={() => closeOuter()}>outer</Modal>
        {inner ? <Modal label="Inner" onClose={closeInner}>inner</Modal> : null}
      </>
    )
    const { rerender } = render(tree(true))
    rerender(tree(true))
    await user.keyboard('{Escape}')
    expect(closeInner).toHaveBeenCalledOnce()
    expect(closeOuter).not.toHaveBeenCalled()
    rerender(tree(false))
    await user.keyboard('{Escape}')
    expect(closeOuter).toHaveBeenCalledOnce()
  })

  it('marks the Escape it handled as consumed', async () => {
    const user = userEvent.setup()
    render(<Modal label="Form" onClose={vi.fn()}>form</Modal>)
    const seen: boolean[] = []
    const record = (event: KeyboardEvent) => { seen.push(event.defaultPrevented) }
    window.addEventListener('keydown', record)
    await user.keyboard('{Escape}')
    window.removeEventListener('keydown', record)
    expect(seen).toEqual([true])
  })

  it('lets a non-dismissible modal on top shield the one beneath', async () => {
    const user = userEvent.setup()
    const closeOuter = vi.fn()
    const closeInner = vi.fn()
    render(
      <>
        <Modal label="Outer" onClose={closeOuter}>outer</Modal>
        <Modal dismissOnBackdrop={false} label="Inner" onClose={closeInner}>inner</Modal>
      </>,
    )
    await user.keyboard('{Escape}')
    expect(closeOuter).not.toHaveBeenCalled()
    expect(closeInner).not.toHaveBeenCalled()
  })

  it('is shielded by the idle warning above it', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    const tree = (shielded: boolean) => <><Modal label="Form" onClose={onClose}>form</Modal>{shielded ? <IdleWarning onLogout={vi.fn()} onStay={vi.fn()} /> : null}</>
    const { rerender } = render(tree(true))
    await user.keyboard('{Escape}')
    expect(onClose).not.toHaveBeenCalled()
    rerender(tree(false))
    await user.keyboard('{Escape}')
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('ignores an Escape that something else already consumed', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    render(<Modal label="Form" onClose={onClose}><input aria-label="Name" onKeyDown={(event) => { if (event.key === 'Escape') event.preventDefault() }} /></Modal>)
    await user.type(screen.getByLabelText('Name'), 'a{Escape}')
    expect(onClose).not.toHaveBeenCalled()
    await user.click(screen.getByRole('dialog', { name: 'Form' }))
    await user.keyboard('{Escape}')
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('stays open while the snapshot asset picker inside it closes on Escape', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    render(<MemoryRouter><Modal label="Account" onClose={onClose}><SnapshotAssetPicker assets={[]} errorMessage={null} excludedAssetIds={new Set()} fetching={false} onSelect={vi.fn()} /></Modal></MemoryRouter>)
    await user.click(screen.getByRole('button', { name: 'Add holding' }))
    expect(screen.getByLabelText('Search assets')).toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(screen.queryByLabelText('Search assets')).not.toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()
    await user.click(screen.getByRole('button', { name: 'Select holding asset' }))
    await user.click(screen.getByLabelText('Quantity for new holding').parentElement!)
    expect(screen.queryByLabelText('Search assets')).not.toBeInTheDocument()
  })

  it('stays open while a dropdown inside it consumes Escape', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    render(
      <Modal label="Form" onClose={onClose}>
        <FilterDropdown active={false} label="Owner">options</FilterDropdown>
        <CategoryField />
      </Modal>,
    )
    await user.click(screen.getByRole('button', { name: 'Owner' }))
    expect(screen.getByText('options')).toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(screen.queryByText('options')).not.toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()

    await user.click(screen.getByRole('button', { name: 'Category' }))
    expect(screen.getByPlaceholderText(/search/i)).toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(screen.queryByPlaceholderText(/search/i)).not.toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()
    await user.keyboard('{Escape}')
    expect(onClose).toHaveBeenCalledOnce()
  })
})
