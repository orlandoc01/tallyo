import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { usePermissions } from '../../hooks/usePermissions'
import { captureMutation, mockQuery } from '../../test/msw'
import { allowAllPermissionResult } from '../../test/permissions'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import { SimpleFinTab } from './SimpleFinTab'

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

afterEach(() => {
  vi.mocked(usePermissions).mockReturnValue(allowAllPermissionResult)
})

describe('SimpleFinTab', () => {
  it('offers to create the first access token from the empty state', async () => {
    const user = userEvent.setup()
    mockQuery('SimpleFinAccessTokens', { simpleFinAccessTokens: { __typename: 'SimpleFinAccessTokenList', items: [] } })
    render(<SimpleFinTab />, { wrapper: GraphqlTestProvider })

    expect(await screen.findByText('No SimpleFIN tokens')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: /create access token/i }))

    expect(screen.getByRole('dialog', { name: 'Link Connection' })).toBeInTheDocument()
  })

  it('hides the create action in the empty state without accounts write access', async () => {
    vi.mocked(usePermissions).mockReturnValue({ canRead: () => true, canWrite: (resource) => resource !== 'accounts', hasScope: () => true })
    mockQuery('SimpleFinAccessTokens', { simpleFinAccessTokens: { __typename: 'SimpleFinAccessTokenList', items: [] } })
    render(<SimpleFinTab />, { wrapper: GraphqlTestProvider })

    expect(await screen.findByText('No SimpleFIN tokens')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /create access token/i })).not.toBeInTheDocument()
  })

  it('resets sync for a token', async () => {
    const user = userEvent.setup()
    const resetSync = captureMutation('ResetSimpleFinSync', { resetSimpleFinSync: { __typename: 'SimpleFinAccessToken', id: '1' } })
    render(<SimpleFinTab />, { wrapper: GraphqlTestProvider })

    await user.click(await screen.findByRole('button', { name: 'Reset sync' }))

    await waitFor(() => expect(resetSync.variables).toEqual({ id: '1' }))
    expect(await screen.findByText(/full pull on its next background tick/i)).toBeInTheDocument()
  })

  it('deletes a token only after confirming', async () => {
    const user = userEvent.setup()
    const deleteToken = captureMutation('DeleteSimpleFinAccessToken', { deleteSimpleFinAccessToken: true })
    render(<SimpleFinTab />, { wrapper: GraphqlTestProvider })

    await user.click(await screen.findByRole('button', { name: 'Delete' }))
    expect(deleteToken.called).toBe(false)

    await user.click(screen.getByRole('button', { name: 'Confirm delete' }))

    await waitFor(() => expect(deleteToken.variables).toEqual({ id: '1' }))
    expect(await screen.findByText('SimpleFIN access token deleted.')).toBeInTheDocument()
  })
})
