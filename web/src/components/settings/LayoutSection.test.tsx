import { act, render, screen } from '@testing-library/react'
import type { DndContextProps } from '@dnd-kit/core'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { EXPERIMENTAL_ALL_OFF, type ExperimentalFlags } from '../../auth/authContextValue'
import { NavLayoutProvider } from '../../hooks/NavLayoutProvider'
import { TestProviders } from '../../test/renderWithProviders'
import { LayoutSection } from './LayoutSection'

const dnd = vi.hoisted(() => ({ props: null as DndContextProps | null }))

vi.mock('@dnd-kit/core', async () => {
  const actual = await vi.importActual<typeof import('@dnd-kit/core')>('@dnd-kit/core')
  return {
    ...actual,
    DndContext: (props: DndContextProps) => {
      dnd.props = props
      return <actual.DndContext {...props} />
    },
  }
})

const STORAGE_KEY = 'nav-layout-v1'
const ALL_ON: ExperimentalFlags = { taxes: true, creditCardsExtended: true, coinbase: true, openaiCompatible: true }

function storeLayoutWithTaxesInNavbar() {
  localStorage.setItem(STORAGE_KEY, JSON.stringify({
    navbar: ['taxes', 'net-worth', 'portfolio', 'expenses'],
    sidemenu: ['cash-flow', 'budgets', 'transactions', 'review', 'recurring', 'accounts'],
  }))
}

function Editor({ experimental }: { experimental: ExperimentalFlags | null }) {
  return (
    <TestProviders auth={{ experimental }}>
      <NavLayoutProvider>
        <LayoutSection />
      </NavLayoutProvider>
    </TestProviders>
  )
}

describe('LayoutSection', () => {
  afterEach(() => {
    dnd.props = null
  })

  it('renders no editor until the flags have loaded', () => {
    storeLayoutWithTaxesInNavbar()
    render(<Editor experimental={null} />)

    expect(screen.queryByText('Nav Bar')).not.toBeInTheDocument()
    expect(screen.queryByText('Net Worth')).not.toBeInTheDocument()
    expect(dnd.props).toBeNull()
  })

  it('does not offer Taxes while its experiment is off', () => {
    storeLayoutWithTaxesInNavbar()
    render(<Editor experimental={EXPERIMENTAL_ALL_OFF} />)

    expect(screen.getByText('Net Worth')).toBeInTheDocument()
    expect(screen.queryByText('Taxes')).not.toBeInTheDocument()
    expect(screen.getByText('3/4')).toBeInTheDocument()
    expect(screen.queryByText(/Maximum 4 items/)).not.toBeInTheDocument()
    expect(screen.queryByText(/Some items are hidden/)).not.toBeInTheDocument()
  })

  it('lists and counts Taxes when its experiment is on', () => {
    storeLayoutWithTaxesInNavbar()
    render(<Editor experimental={ALL_ON} />)

    expect(screen.getByText('Taxes')).toBeInTheDocument()
    expect(screen.getByText('4/4')).toBeInTheDocument()
  })

  it('keeps taxes in the stored layout when reordering with the experiment off', () => {
    storeLayoutWithTaxesInNavbar()
    render(<Editor experimental={EXPERIMENTAL_ALL_OFF} />)

    act(() => {
      dnd.props?.onDragStart?.({ active: { id: 'net-worth' } } as never)
      dnd.props?.onDragEnd?.({ active: { id: 'net-worth' }, over: { id: 'expenses' } } as never)
    })

    expect(JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}')).toEqual({
      navbar: ['portfolio', 'expenses', 'net-worth'],
      sidemenu: ['cash-flow', 'budgets', 'transactions', 'review', 'recurring', 'accounts', 'taxes'],
    })
  })

  it('reseeds the mounted editor when the taxes flag changes', () => {
    storeLayoutWithTaxesInNavbar()
    const { rerender } = render(<Editor experimental={EXPERIMENTAL_ALL_OFF} />)
    expect(screen.queryByText('Taxes')).not.toBeInTheDocument()
    expect(screen.getByText('3/4')).toBeInTheDocument()

    rerender(<Editor experimental={ALL_ON} />)
    expect(screen.getByText('Taxes')).toBeInTheDocument()
    expect(screen.getByText('4/4')).toBeInTheDocument()

    rerender(<Editor experimental={EXPERIMENTAL_ALL_OFF} />)
    expect(screen.queryByText('Taxes')).not.toBeInTheDocument()
    expect(screen.getByText('3/4')).toBeInTheDocument()
  })

  it('shows the editor with Taxes without a reload once the flags load as on', () => {
    storeLayoutWithTaxesInNavbar()
    const { rerender } = render(<Editor experimental={null} />)
    expect(screen.queryByText('Nav Bar')).not.toBeInTheDocument()

    rerender(<Editor experimental={ALL_ON} />)

    expect(screen.getByText('Taxes')).toBeInTheDocument()
    expect(screen.getByText('4/4')).toBeInTheDocument()
  })
})
