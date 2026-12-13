import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { accounts, coinbaseConnection } from '../../mocks/fixtures'
import { captureMutation } from '../../test/msw'
import { renderWithProviders } from '../../test/renderWithProviders'
import type { CoinbaseConnection } from '../../types/graphql'
import { AccountDetailModal } from './AccountDetailModal'
import { CoinbaseRow } from './CoinbaseRow'
import { LinkCoinbaseModal } from './LinkCoinbaseModal'

vi.mock('../../hooks/useIsMobile', () => ({ useIsMobile: () => true }))
vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

const KEY_NAME = 'organizations/org-test/apiKeys/key-test'
const PRIVATE_KEY = '-----BEGIN EC PRIVATE KEY-----\nFAKE-NOT-A-REAL-KEY\n-----END EC PRIVATE KEY-----'
const keyFile = () => new File([JSON.stringify({ name: KEY_NAME, privateKey: PRIVATE_KEY })], 'cdp_api_key.json', { type: 'application/json' })

describe('Coinbase on mobile', () => {
  it('opens the detail sheet for a list-shaped account without wallet wording or chains', async () => {
    const account = accounts.find((item) => item.id === 'acct-coinbase')!
    renderWithProviders(<AccountDetailModal account={{ ...account, connection: { ...coinbaseConnection, provider: undefined } }} onClose={vi.fn()} />, { withGraphql: true, initialEntries: ['/accounts/acct-coinbase/info'] })

    expect(screen.getByText('Loading account details…')).toBeInTheDocument()
    expect(await screen.findByRole('button', { name: /^name/i })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^chains/i })).not.toBeInTheDocument()
    expect(document.body).not.toHaveTextContent(/wallet chains/i)
  })

  it('links from its own sheet', async () => {
    const user = userEvent.setup()
    const onCoinbaseLinked = vi.fn()
    const link = captureMutation('LinkCoinbase', { linkCoinbase: { __typename: 'LinkCoinbasePayload', connection: coinbaseConnection, account: { ...accounts[0], id: 'acct-coinbase', connection: coinbaseConnection } } })
    renderWithProviders(<LinkCoinbaseModal onClose={vi.fn()} onLinked={onCoinbaseLinked} />, { withGraphql: true })

    const sheet = screen.getByRole('dialog', { name: 'Link Coinbase' })
    expect(within(sheet).getByText('Sync Coinbase balances with a view-only API key.')).toBeInTheDocument()
    await user.upload(within(sheet).getByLabelText('Key file'), keyFile())
    await within(sheet).findByDisplayValue(KEY_NAME)
    await user.selectOptions(await within(sheet).findByLabelText(/Owner/), 'owner-2')
    await user.click(within(sheet).getByRole('button', { name: 'Link Coinbase' }))

    await waitFor(() => expect(link.input).toEqual({ keyName: KEY_NAME, privateKey: PRIVATE_KEY, ownerId: 'owner-2', label: null }))
    await waitFor(() => expect(onCoinbaseLinked).toHaveBeenCalledOnce())
  })

  it('ignores the scrim and Escape but closes from the form Cancel', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    renderWithProviders(<LinkCoinbaseModal onClose={onClose} onLinked={vi.fn()} />, { withGraphql: true })

    await user.click(screen.getByRole('dialog'))
    await user.keyboard('{Escape}')
    expect(onClose).not.toHaveBeenCalled()
    expect(screen.getByRole('dialog', { name: 'Link Coinbase' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: /cancel/i }))
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('replaces the key from the row action sheet and confirms unlink in two taps', async () => {
    const user = userEvent.setup()
    const onKeyReplaced = vi.fn()
    const onUnlink = vi.fn()
    const update = captureMutation('UpdateCoinbaseKey', { updateCoinbaseKey: { __typename: 'UpdateCoinbaseKeyPayload', connection: coinbaseConnection } })
    renderWithProviders(<CoinbaseRow coinbase={coinbaseConnection.provider as CoinbaseConnection} connectionId="conn-coinbase" isActive onKeyReplaced={onKeyReplaced} onUnlink={onUnlink} />, { withGraphql: true })

    await user.click(screen.getByRole('button', { name: 'Open Coinbase actions' }))
    await user.click(within(screen.getByRole('dialog', { name: 'Coinbase' })).getByRole('button', { name: 'Replace API key' }))
    const sheet = screen.getByRole('dialog', { name: 'Replace API key' })
    await user.upload(within(sheet).getByLabelText('Key file'), keyFile())
    await within(sheet).findByDisplayValue(KEY_NAME)
    await user.click(within(sheet).getByRole('button', { name: 'Replace key' }))

    await waitFor(() => expect(update.input).toEqual({ connectionId: 'conn-coinbase', keyName: KEY_NAME, privateKey: PRIVATE_KEY }))
    await waitFor(() => expect(onKeyReplaced).toHaveBeenCalledOnce())
    expect(screen.queryByRole('dialog', { name: 'Replace API key' })).not.toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Open Coinbase actions' }))
    const actions = screen.getByRole('dialog', { name: 'Coinbase' })
    await user.click(within(actions).getByRole('button', { name: 'Unlink' }))
    expect(onUnlink).not.toHaveBeenCalled()
    await user.click(within(actions).getByRole('button', { name: 'Tap again to confirm' }))
    expect(onUnlink).toHaveBeenCalledOnce()
  })
})
