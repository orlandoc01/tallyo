import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AccountsPage } from '../../pages/AccountsPage'
import { installFakePlaid } from '../../test/plaid'
import { renderWithProviders } from '../../test/renderWithProviders'

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

describe('AccountsPage Plaid login update', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('shows a Plaid exit error and clears it when another connection action starts', async () => {
    const user = userEvent.setup()
    const handlers = installFakePlaid()
    renderWithProviders(<AccountsPage />, { withGraphql: true, withMobileHeader: true, initialEntries: ['/accounts'] })

    await screen.findByText('American Express')
    await user.click(screen.getByRole('button', { name: /open actions for american express/i }))
    await user.click(screen.getByRole('button', { name: /update login/i }))
    await waitFor(() => expect(handlers[0]?.open).toHaveBeenCalledOnce())

    act(() => handlers[0].emitExit({ error_type: 'ITEM_ERROR', error_code: 'INVALID_CREDENTIALS', error_message: 'the credentials were rejected', display_message: 'The provided credentials were not correct.' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The provided credentials were not correct.')

    await user.click(screen.getByRole('button', { name: /open actions for american express/i }))
    await user.click(screen.getByRole('button', { name: /disconnect/i }))

    expect(await screen.findByText(/American Express disconnected/i)).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
