import { screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { EXPERIMENTAL_ALL_OFF, type AuthContextValue } from '../../auth/authContextValue'
import { renderWithProviders } from '../../test/renderWithProviders'
import { Sidebar } from './Sidebar'

vi.mock('../../hooks/useSectionHistory', () => ({ useSectionHistory: () => ({ stickyNavProps: (to: string) => ({ to }) }) }))

function renderSidebar(scopes?: string[], props: { collapsed?: boolean; hasSettingsIssue?: boolean } = {}, auth: Partial<AuthContextValue> = {}) {
  renderWithProviders(<Sidebar collapsed={props.collapsed ?? false} hasReviewItems={false} hasSettingsIssue={props.hasSettingsIssue ?? false} onCollapsedChange={vi.fn()} />, { auth: scopes ? { ...auth, scopes } : auth })
}

describe('Sidebar', () => {
  it('lists Taxes after Cash Flow for a read:taxes session', () => {
    renderSidebar()
    const labels = screen.getAllByRole('link').map((link) => link.textContent)
    expect(labels.indexOf('Taxes')).toBe(labels.indexOf('Cash Flow') + 1)
    expect(screen.getByRole('link', { name: 'Taxes' })).toHaveAttribute('href', '/taxes')
  })

  it('hides Taxes without read:taxes', () => {
    renderSidebar(['read:cashflow', 'read:accounts'])
    expect(screen.getByRole('link', { name: 'Cash Flow' })).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Taxes' })).not.toBeInTheDocument()
  })

  it.each([
    ['off', { ...EXPERIMENTAL_ALL_OFF, creditCardsExtended: true }],
    ['not loaded', null],
  ])('hides Taxes while its experiment is %s', (_, experimental) => {
    renderSidebar(undefined, {}, { experimental })
    expect(screen.getByRole('link', { name: 'Cash Flow' })).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Taxes' })).not.toBeInTheDocument()
  })

  it('shows no attention indicator on Settings while healthy', () => {
    renderSidebar()
    const settings = screen.getByRole('link', { name: 'Settings' })
    expect(within(settings).queryByText('!')).not.toBeInTheDocument()
    expect(within(settings).queryByTestId('attention-dot')).not.toBeInTheDocument()
  })

  it('shows the badge beside the Settings label when expanded', () => {
    renderSidebar(undefined, { hasSettingsIssue: true })
    const settings = screen.getByRole('link', { name: 'Settings, needs attention' })
    expect(within(settings).getByText('!')).toHaveClass('ml-auto')
    expect(within(settings).queryByTestId('attention-dot')).not.toBeInTheDocument()
  })

  it('shows a dot on the gear when collapsed', () => {
    renderSidebar(undefined, { collapsed: true, hasSettingsIssue: true })
    const settings = screen.getByRole('link', { name: 'Settings, needs attention' })
    expect(settings).toHaveAttribute('title', 'Settings — needs attention')
    expect(within(settings).getByTestId('attention-dot')).toBeInTheDocument()
    expect(within(settings).queryByText('!')).not.toBeInTheDocument()
  })
})
