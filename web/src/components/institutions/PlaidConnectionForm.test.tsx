import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { createGraphqlClient } from '../../graphql/client'
import { PLAID_CREDENTIALS_QUERY } from '../../graphql/queries'
import { plaidCredentials } from '../../mocks/fixtures'
import { mockQuery } from '../../test/msw'
import { renderWithProviders } from '../../test/renderWithProviders'
import { PlaidConnectionForm } from './AddAccountFlow'

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

function mockCredentials(items: typeof plaidCredentials) {
  mockQuery('PlaidCredentials', { plaidCredentials: { __typename: 'PlaidCredentialList', items } })
}

describe('PlaidConnectionForm credential selection', () => {
  it('uses the only credential, so continuing needs just an owner', async () => {
    const user = userEvent.setup()
    const onStartLink = vi.fn()
    mockCredentials([plaidCredentials[1]])
    renderWithProviders(<PlaidConnectionForm isLinking={false} linkError={null} onClose={vi.fn()} onStartLink={onStartLink} />, { withGraphql: true })

    expect(await screen.findByText('Using Overflow for this connection.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Continue to Plaid' })).toBeDisabled()

    await screen.findByRole('option', { name: 'sam' })
    await user.selectOptions(screen.getByLabelText(/owner/i), 'sam')
    await user.click(screen.getByRole('button', { name: 'Continue to Plaid' }))

    expect(onStartLink).toHaveBeenCalledWith(2, 'owner-2')
  })

  it('falls back to no credential when the selected one leaves the list', async () => {
    const user = userEvent.setup()
    const graphqlClient = createGraphqlClient()
    renderWithProviders(<PlaidConnectionForm isLinking={false} linkError={null} onClose={vi.fn()} onStartLink={vi.fn()} />, { graphqlClient })

    await user.click(await screen.findByRole('button', { name: /overflow/i }))
    await screen.findByRole('option', { name: 'sam' })
    await user.selectOptions(screen.getByLabelText(/owner/i), 'sam')
    expect(screen.getByRole('button', { name: 'Continue to Plaid' })).toBeEnabled()

    mockCredentials([plaidCredentials[0], { ...plaidCredentials[1], id: 3, label: 'Backup' }])
    await graphqlClient.query(PLAID_CREDENTIALS_QUERY, {}, { requestPolicy: 'network-only' }).toPromise()

    expect(await screen.findByRole('button', { name: /backup/i })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Continue to Plaid' })).toBeDisabled()
  })
})
