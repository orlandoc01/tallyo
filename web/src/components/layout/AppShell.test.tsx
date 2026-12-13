import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { Route, Routes } from 'react-router'
import { describe, expect, it } from 'vitest'
import { EXPERIMENTAL_ALL_OFF, type ExperimentalFlags } from '../../auth/authContextValue'
import { NavLayoutProvider } from '../../hooks/NavLayoutProvider'
import { SectionHistoryProvider } from '../../hooks/SectionHistoryProvider'
import { renderWithProviders } from '../../test/renderWithProviders'
import { AppShell } from './AppShell'

function renderShell(experimental: ExperimentalFlags | null, layout: { navbar: string[]; sidemenu: string[] }) {
  localStorage.setItem('nav-layout-v1', JSON.stringify(layout))
  renderWithProviders(
    <NavLayoutProvider>
      <SectionHistoryProvider>
        <Routes>
          <Route element={<AppShell />}>
            <Route element={<p>page</p>} path="*" />
          </Route>
        </Routes>
      </SectionHistoryProvider>
    </NavLayoutProvider>,
    { auth: { experimental }, initialEntries: ['/accounts'], withGraphql: true },
  )
}

const taxesInNavbar = { navbar: ['taxes', 'accounts'], sidemenu: ['net-worth'] }
const taxesInSidemenu = { navbar: ['accounts'], sidemenu: ['taxes', 'net-worth'] }
const hidden: [string, ExperimentalFlags | null][] = [
  ['off', { ...EXPERIMENTAL_ALL_OFF, creditCardsExtended: true }],
  ['not loaded', null],
]

describe('AppShell mobile navigation', () => {
  it('shows Taxes in the bottom nav when its experiment is on', () => {
    renderShell({ ...EXPERIMENTAL_ALL_OFF, taxes: true }, taxesInNavbar)
    expect(within(screen.getByRole('navigation', { name: 'Mobile navigation' })).getByRole('link', { name: 'Taxes' })).toBeInTheDocument()
  })

  it('shows Taxes in the menu when its experiment is on', async () => {
    const user = userEvent.setup()
    renderShell({ ...EXPERIMENTAL_ALL_OFF, taxes: true }, taxesInSidemenu)
    await user.click(screen.getByRole('button', { name: 'Open menu' }))
    expect(within(screen.getByRole('navigation', { name: 'Menu navigation' })).getByRole('link', { name: 'Taxes' })).toBeInTheDocument()
  })

  it.each(hidden)('hides Taxes from the bottom nav while its experiment is %s', (_, experimental) => {
    renderShell(experimental, taxesInNavbar)
    const nav = within(screen.getByRole('navigation', { name: 'Mobile navigation' }))
    expect(nav.getByRole('link', { name: 'Accounts' })).toBeInTheDocument()
    expect(nav.queryByRole('link', { name: 'Taxes' })).not.toBeInTheDocument()
  })

  it.each(hidden)('hides Taxes from the menu while its experiment is %s', async (_, experimental) => {
    const user = userEvent.setup()
    renderShell(experimental, taxesInSidemenu)
    await user.click(screen.getByRole('button', { name: 'Open menu' }))
    const menu = within(screen.getByRole('navigation', { name: 'Menu navigation' }))
    expect(menu.getByRole('link', { name: 'Net Worth' })).toBeInTheDocument()
    expect(menu.queryByRole('link', { name: 'Taxes' })).not.toBeInTheDocument()
  })
})
