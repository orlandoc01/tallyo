import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { installFakePlaid, openPlaidLink } from '../test/plaid'
import { renderWithProviders } from '../test/renderWithProviders'
import { stubViewport } from '../test/viewport'
import { SettingsPage } from './SettingsPage'

vi.mock('../hooks/usePermissions', async () => (await import('../test/permissions')).allowAllPermissions())

describe('SettingsPage layout switch', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('keeps the create dialog and its Plaid Link session when the layout switches to mobile', async () => {
    const user = userEvent.setup()
    const viewport = stubViewport()
    const handlers = installFakePlaid()
    renderWithProviders(<SettingsPage />, { initialEntries: ['/settings/connections?provider=simplefin'], withGraphql: true, withMobileHeader: true })

    await user.click(await screen.findByRole('button', { name: /create access token/i }))
    await user.click(screen.getByRole('tab', { name: /^Plaid/ }))
    await openPlaidLink(user, handlers)

    viewport.resizeToMobile()

    expect(screen.getByRole('dialog', { name: 'Link connection' })).toBeInTheDocument()
    expect(handlers).toHaveLength(1)
    expect(handlers[0].exit).not.toHaveBeenCalled()
    expect(handlers[0].destroy).not.toHaveBeenCalled()
  })
})
