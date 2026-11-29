import { screen, within } from '@testing-library/react'
import type { ReactNode } from 'react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { clearMasterPassword, clearTokens, setMasterPassword } from '../auth/tokenStore'
import { llmCategorizationStatus } from '../mocks/handlers'
import { mockQuery } from '../test/msw'
import { renderWithProviders } from '../test/renderWithProviders'
import { SettingsPage } from './SettingsPage'

const mockViewport = vi.hoisted(() => ({ isMobile: false }))

vi.mock('../hooks/useIsMobile', () => ({
  useIsMobile: () => mockViewport.isMobile,
}))

const mockPermissions = vi.hoisted(() => ({ canReadUsers: true, canReadSettings: true }))

vi.mock('../hooks/usePermissions', () => ({
  usePermissions: () => ({
    canRead: (resource: string) => resource === 'users' ? mockPermissions.canReadUsers : resource !== 'settings' || mockPermissions.canReadSettings,
    canWrite: (resource: string) => resource === 'owners',
    hasScope: () => true,
  }),
}))

vi.mock('../auth/useAuth', () => ({
  useAuth: () => ({
    disableTransactionTracking: false,
    disableWealthTracking: false,
    hideOwners: false,
    refreshGeneralConfiguration: vi.fn(),
  }),
}))

vi.mock('./AccessPage', () => ({
  AccessPage: ({ headerActions }: { headerActions?: ReactNode }) => <div><h2>Users</h2>{headerActions}Users content</div>,
}))

vi.mock('../components/settings/SecurityTab', () => ({
  SecurityTab: () => <div><h2>Passkeys</h2>Passkeys content</div>,
}))

vi.mock('../components/settings/LayoutSection', () => ({
  LayoutSection: () => <div>Layout</div>,
}))

vi.mock('../components/settings/AssetsTab', () => ({
  AssetsTab: () => <div>Assets tab content</div>,
}))

vi.mock('../components/settings/ConnectionsTab', () => ({
  ConnectionsTab: () => <div>Connections tab content</div>,
}))

afterEach(() => {
  mockViewport.isMobile = false
  mockPermissions.canReadUsers = true
  mockPermissions.canReadSettings = true
  clearMasterPassword()
  clearTokens()
  vi.unstubAllEnvs()
  vi.restoreAllMocks()
})

function renderSettings(path = '/settings/general') {
  return renderWithProviders(<SettingsPage />, {
    initialEntries: [path],
    withGraphql: true,
    withMobileHeader: true,
  })
}

describe('SettingsPage', () => {
  it('does not show the build version', () => {
    vi.stubEnv('VITE_APP_VERSION', 'v1.2.3')

    renderSettings()

    expect(screen.queryByText('v1.2.3')).not.toBeInTheDocument()
  })

  it('hides the version when the build does not provide one', () => {
    renderSettings()

    expect(screen.queryByText(/^v\d+\.\d+\.\d+$/)).not.toBeInTheDocument()
  })

  it('renders appearance and owners sections without user management', () => {
    renderSettings()

    expect(screen.getByRole('button', { name: /light/i })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /dark/i })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /system/i })).toBeInTheDocument()
    expect(screen.getByText('Owners')).toBeInTheDocument()
    expect(screen.queryByText('Users content')).not.toBeInTheDocument()
  })

  it('renders the layout section on mobile general settings', () => {
    mockViewport.isMobile = true
    renderSettings()

    expect(screen.getByRole('heading', { level: 2, name: 'Layout' })).toBeInTheDocument()
  })

  it('switches theme when a theme button is clicked', async () => {
    const user = userEvent.setup()

    renderSettings()

    await user.click(screen.getByRole('button', { name: /dark/i }))
    expect(document.documentElement.classList.contains('dark')).toBe(true)

    await user.click(screen.getByRole('button', { name: /light/i }))
    expect(document.documentElement.classList.contains('dark')).toBe(false)

    await user.click(screen.getByRole('button', { name: /system/i }))
  })

  it('switches to the Assets tab', async () => {
    const user = userEvent.setup()
    renderSettings()

    await user.click(screen.getByRole('link', { name: /assets/i }))
    expect(screen.getByText('Assets tab content')).toBeInTheDocument()
  })

  it('renders passkeys and users on the Access tab', () => {
    renderSettings('/settings/access')

    expect(screen.getByRole('heading', { level: 2, name: 'Passkeys' })).toBeInTheDocument()
    expect(screen.getByText('Passkeys content')).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: 'Users' })).toBeInTheDocument()
    expect(screen.getByText('Users content')).toBeInTheDocument()
  })

  it('hides passkeys and still shows users on the Access tab for master password sessions', () => {
    setMasterPassword('test-master-password')

    renderSettings('/settings/access')

    expect(screen.queryByRole('heading', { level: 2, name: 'Passkeys' })).not.toBeInTheDocument()
    expect(screen.queryByText('Passkeys content')).not.toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: 'Users' })).toBeInTheDocument()
    expect(screen.getByText('Users content')).toBeInTheDocument()
    expect(within(screen.getByRole('heading', { level: 2, name: 'Users' }).parentElement!).getByRole('button', { name: /sign out/i })).toBeInTheDocument()
  })

  it('keeps Sign out reachable when neither passkeys nor users render', () => {
    setMasterPassword('test-master-password')
    mockPermissions.canReadUsers = false

    renderSettings('/settings/access')

    expect(screen.queryByText('Passkeys content')).not.toBeInTheDocument()
    expect(screen.queryByText('Users content')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /sign out/i })).toBeInTheDocument()
  })

  it('renders Security, Categories, Rules, and Assets as the last settings sections', () => {
    renderSettings()

    const links = within(screen.getByRole('navigation', { name: /settings sections/i })).getAllByRole('link').map((link) => link.textContent)
    expect(links.slice(-4)).toEqual(['Security', 'Categories', 'Rules', 'Assets'])
  })

  it('lists Experimental directly after AI Integration and opens it', async () => {
    const user = userEvent.setup()
    renderSettings()

    const links = within(screen.getByRole('navigation', { name: /settings sections/i })).getAllByRole('link').map((link) => link.textContent)
    expect(links.indexOf('Experimental')).toBe(links.indexOf('AI Integration') + 1)

    await user.click(screen.getByRole('link', { name: 'Experimental' }))
    expect(await screen.findByRole('switch', { name: 'Tax projections' })).toBeInTheDocument()
  })

  it('hides the Experimental tab without read:settings', () => {
    mockPermissions.canReadSettings = false
    renderSettings('/settings/experimental')

    expect(screen.queryByRole('link', { name: 'Experimental' })).not.toBeInTheDocument()
    expect(screen.queryByText('Settings access required')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /light/i })).toBeInTheDocument()
  })

  it('opens categories from the settings sections', async () => {
    const user = userEvent.setup()
    renderSettings()

    await user.click(screen.getByRole('link', { name: /categories/i }))

    expect(await screen.findByText('Food')).toBeInTheDocument()
  })

  it('renders the mobile settings index at /settings', () => {
    mockViewport.isMobile = true
    renderSettings('/settings')

    const sections = screen.getByRole('navigation', { name: /settings sections/i })
    expect(screen.getByRole('heading', { name: 'Settings' })).toBeInTheDocument()
    expect(within(sections).getByRole('link', { name: /general/i })).toHaveAttribute('href', '/settings/general')
    expect(within(sections).getByRole('link', { name: /access/i })).toHaveAttribute('href', '/settings/access')
    expect(within(sections).getByRole('link', { name: /categories/i })).toHaveAttribute('href', '/settings/categories')
    expect(within(sections).getByRole('link', { name: /rules/i })).toHaveAttribute('href', '/settings/rules')
    expect(within(sections).getByRole('link', { name: /assets/i })).toHaveAttribute('href', '/settings/assets')
    expect(screen.queryByText('Connections tab content')).not.toBeInTheDocument()
  })

  it('redirects legacy Plaid settings to Connections', async () => {
    renderSettings('/settings/plaid')

    expect(await screen.findByText('Connections tab content')).toBeInTheDocument()
  })

  it('renders a settings tab directly on mobile', () => {
    mockViewport.isMobile = true
    renderSettings('/settings/assets')

    expect(screen.getByText('Assets tab content')).toBeInTheDocument()
  })

  it('badges only AI Integration in the desktop sidebar while categorization is failing', async () => {
    mockQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(false) })
    renderSettings()

    const sections = screen.getByRole('navigation', { name: /settings sections/i })
    expect(await within(sections).findByRole('link', { name: 'AI Integration, needs attention' })).toBeInTheDocument()
    expect(within(sections).getAllByText('!')).toHaveLength(1)
  })

  it('badges only AI Integration in the mobile hub while categorization is failing', async () => {
    mockViewport.isMobile = true
    mockQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(false) })
    renderSettings('/settings')

    const sections = screen.getByRole('navigation', { name: /settings sections/i })
    expect(await within(sections).findByRole('link', { name: 'AI Integration LLM categorization and MCP needs attention' })).toBeInTheDocument()
    expect(within(sections).getAllByText('!')).toHaveLength(1)
  })

  it('shows no settings badge while categorization is healthy', async () => {
    renderSettings()

    await screen.findByText('Owners')
    expect(within(screen.getByRole('navigation', { name: /settings sections/i })).queryByText('!')).not.toBeInTheDocument()
  })
})
