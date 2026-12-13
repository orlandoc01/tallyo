import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactNode } from 'react'
import { Route, Routes } from 'react-router'
import { describe, expect, it, onTestFinished, vi } from 'vitest'
import { accounts, coinbaseConnection } from '../../mocks/fixtures'
import { AccountsPage } from '../../pages/AccountsPage'
import { ACCOUNTS_PATHS, absoluteRoutePath } from '../../routes'
import { usePermissions } from '../../hooks/usePermissions'
import { createGraphqlClient } from '../../graphql/client'
import { LINK_COINBASE_MUTATION, UPDATE_COINBASE_KEY_MUTATION } from '../../graphql/mutations'
import { demoHandlers } from '../../mocks/demoHandlers'
import { server } from '../../mocks/server'
import { captureMutation, mockGraphqlError, mockQuery } from '../../test/msw'
import { allowAllPermissionResult } from '../../test/permissions'
import { renderWithProviders, TestProviders } from '../../test/renderWithProviders'
import type { CoinbaseConnection } from '../../types/graphql'
import { AccountDetailModal } from './AccountDetailModal'
import { snapshotSource } from './accountValuation'
import { CoinbaseRow } from './CoinbaseRow'
import { ConnectionModal } from './ConnectionModal'
import { connectionLabel } from './connectionLabels'
import { InstitutionCards } from './InstitutionCards'
import { LinkCoinbaseModal } from './LinkCoinbaseModal'
import { ProviderChooserModal } from './ProviderChooserModal'

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

const KEY_NAME = 'organizations/org-test/apiKeys/key-test'
const PRIVATE_KEY = '-----BEGIN EC PRIVATE KEY-----\nFAKE-NOT-A-REAL-KEY\n-----END EC PRIVATE KEY-----' // gitleaks:allow
const ED25519_KEY_ID = '00000000-0000-4000-8000-000000000001'
const fakeEd25519Key = (bytes: number) => btoa('\u0007'.repeat(bytes))
const provider = coinbaseConnection.provider as CoinbaseConnection
const coinbaseAccount = accounts.find((account) => account.id === 'acct-coinbase')!
const linkPayload = { linkCoinbase: { __typename: 'LinkCoinbasePayload', connection: coinbaseConnection, account: coinbaseAccount } }

function keyFile(contents: unknown) {
  return new File([typeof contents === 'string' ? contents : JSON.stringify(contents)], 'cdp_api_key.json', { type: 'application/json' })
}

function textOutsidePrivateKeyField() {
  const body = document.body.cloneNode(true) as HTMLElement
  body.querySelectorAll('textarea').forEach((field) => field.remove())
  return body.textContent
}

function renderAccountsPage() {
  function Wrapper({ children }: { children: ReactNode }) {
    return (
      <TestProviders initialEntries={['/accounts']} withGraphql withMobileHeader>
        <Routes>{ACCOUNTS_PATHS.map((path) => <Route element={children} key={path} path={absoluteRoutePath(path)} />)}</Routes>
      </TestProviders>
    )
  }
  return render(<AccountsPage />, { wrapper: Wrapper })
}

async function openCoinbaseForm(onCoinbaseLinked = vi.fn()) {
  const user = userEvent.setup()
  renderWithProviders(<LinkCoinbaseModal onClose={vi.fn()} onLinked={onCoinbaseLinked} />, { withGraphql: true })
  return { user, onCoinbaseLinked }
}

function chooserTiles() {
  return within(screen.getByRole('dialog')).getAllByRole('button').map((tile) => tile.textContent).filter(Boolean)
}

describe('Link connection chooser Coinbase option', () => {
  it('is hidden where the caller does not offer Coinbase', () => {
    renderWithProviders(<ProviderChooserModal onClose={vi.fn()} onSelectBank={vi.fn()} onSelectEVM={vi.fn()} />)

    expect(chooserTiles()).toEqual(['Crypto wallet', 'Bank / brokerage'])
  })

  it('is the third tile where the caller offers it', async () => {
    const user = userEvent.setup()
    const onSelectCoinbase = vi.fn()
    renderWithProviders(<ProviderChooserModal onClose={vi.fn()} onSelectBank={vi.fn()} onSelectCoinbase={onSelectCoinbase} onSelectEVM={vi.fn()} />)

    expect(chooserTiles()).toEqual(['Crypto wallet', 'Bank / brokerage', 'Coinbase'])
    await user.click(screen.getByRole('button', { name: 'Coinbase' }))
    expect(onSelectCoinbase).toHaveBeenCalledOnce()
  })

  it('is not offered by the bank connection modal', () => {
    renderWithProviders(<ConnectionModal onClose={vi.fn()} onPlaidLinked={vi.fn()} onSimpleFinLinked={vi.fn()} />, { withGraphql: true })

    expect(screen.getAllByRole('tab').map((tab) => tab.textContent)).toEqual([expect.stringContaining('Plaid'), expect.stringContaining('SimpleFIN')])
  })

  it('opens the Coinbase form with instructions', async () => {
    await openCoinbaseForm()

    expect(screen.getByRole('dialog', { name: 'Link Coinbase' })).toBeInTheDocument()
    const link = screen.getByRole('link', { name: /Create a Coinbase API key/ })
    expect(link).toHaveAttribute('href', 'https://docs.cdp.coinbase.com/coinbase-app/introduction/get-started#creating-api-keys')
    expect(link).toHaveAttribute('target', '_blank')
    expect(screen.getByText(/View permission only\. ECDSA is the signature algorithm Coinbase documents for this API; Ed25519 keys are accepted here, but Coinbase may refuse them\./)).toBeInTheDocument()
    expect(screen.getByLabelText('API key name')).toHaveAttribute('placeholder', 'organizations/…/apiKeys/… or a key ID')
    expect(screen.getByRole('button', { name: 'Link Coinbase' })).toBeDisabled()
    expect(screen.getByLabelText('API key name')).toBeRequired()
    expect(screen.getByLabelText('Private key')).toBeRequired()
  })
})

describe('Coinbase link form', () => {
  it('ignores the backdrop and Escape but closes from Cancel', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    renderWithProviders(<LinkCoinbaseModal onClose={onClose} onLinked={vi.fn()} />, { withGraphql: true })

    await user.click(screen.getByRole('dialog').parentElement!)
    await user.keyboard('{Escape}')
    expect(onClose).not.toHaveBeenCalled()
    expect(screen.getByRole('dialog', { name: 'Link Coinbase' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: /cancel/i }))
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('fills read-only fields from an uploaded key file and links with them', async () => {
    const link = captureMutation('LinkCoinbase', linkPayload)
    const { user, onCoinbaseLinked } = await openCoinbaseForm()

    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))

    const keyName = await screen.findByDisplayValue(KEY_NAME)
    expect(keyName).toBe(screen.getByLabelText('API key name'))
    expect(keyName).toHaveAttribute('readonly')
    expect(screen.getByLabelText('Private key')).toHaveValue(PRIVATE_KEY)
    expect(screen.getByLabelText('Private key')).toHaveAttribute('readonly')

    await user.type(screen.getByLabelText('Coinbase label'), 'Family Coinbase')
    await user.selectOptions(await screen.findByLabelText(/Owner/), 'owner-2')
    await user.click(screen.getByRole('button', { name: 'Link Coinbase' }))

    await waitFor(() => expect(link.input).toEqual({ keyName: KEY_NAME, privateKey: PRIVATE_KEY, ownerId: 'owner-2', label: 'Family Coinbase' }))
    await waitFor(() => expect(onCoinbaseLinked).toHaveBeenCalledWith(expect.objectContaining({ account: expect.objectContaining({ id: 'acct-coinbase' }) })))
  })

  it('falls back to id for the key name', async () => {
    const { user } = await openCoinbaseForm()

    await user.upload(screen.getByLabelText('Key file'), keyFile({ id: KEY_NAME, privateKey: PRIVATE_KEY }))

    expect(await screen.findByDisplayValue(KEY_NAME)).toBe(screen.getByLabelText('API key name'))
  })

  it.each([
    ['64-byte Ed25519', fakeEd25519Key(64)],
    ['seed-only Ed25519', fakeEd25519Key(32)],
    ['PKCS#8 ECDSA', '-----BEGIN PRIVATE KEY-----\nFAKE-NOT-A-REAL-KEY\n-----END PRIVATE KEY-----'],
  ])('fills both fields from a %s key file named by id and links with them', async (_case, privateKey) => {
    const link = captureMutation('LinkCoinbase', linkPayload)
    const { user } = await openCoinbaseForm()

    await user.upload(screen.getByLabelText('Key file'), keyFile({ id: ED25519_KEY_ID, privateKey }))

    expect(await screen.findByDisplayValue(ED25519_KEY_ID)).toBe(screen.getByLabelText('API key name'))
    expect(screen.getByLabelText('Private key')).toHaveValue(privateKey)
    expect(screen.getByLabelText('Private key')).toHaveAttribute('readonly')
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()

    await user.selectOptions(await screen.findByLabelText(/Owner/), 'owner-2')
    await user.click(screen.getByRole('button', { name: 'Link Coinbase' }))
    await waitFor(() => expect(link.input).toEqual({ keyName: ED25519_KEY_ID, privateKey, ownerId: 'owner-2', label: null }))
  })

  it.each([
    ['is not JSON', 'not json at all', /not valid JSON/],
    ['lacks the private key', { name: KEY_NAME }, /no API key name or private key/],
    ['lacks a key name', { privateKey: PRIVATE_KEY }, /no API key name or private key/],
    ['is not an object', [1, 2], /no API key name or private key/],
    ['holds malformed base64', { id: ED25519_KEY_ID, privateKey: 'FAKE-NOT-A-REAL-ED25519-KEY==' }, /neither an ECDSA key in PEM form nor an Ed25519 key/],
    ['holds an unpadded Ed25519 key', { id: ED25519_KEY_ID, privateKey: fakeEd25519Key(64).replace(/=+$/, '') }, /neither an ECDSA key in PEM form nor an Ed25519 key/],
    ['holds a 48-byte key', { id: ED25519_KEY_ID, privateKey: fakeEd25519Key(48) }, /neither an ECDSA key in PEM form nor an Ed25519 key/],
    ['holds a 65-byte key', { id: ED25519_KEY_ID, privateKey: fakeEd25519Key(65) }, /neither an ECDSA key in PEM form nor an Ed25519 key/],
    ['holds another kind of PEM', { name: KEY_NAME, privateKey: '-----BEGIN RSA PRIVATE KEY-----\nFAKE\n-----END RSA PRIVATE KEY-----' }, /neither an ECDSA key in PEM form nor an Ed25519 key/],
    ['is over 64 KB', ' '.repeat(64 * 1024 + 1), /too large to be a Coinbase key file/],
  ])('shows an inline error for a file that %s', async (_case, contents, message) => {
    const { user } = await openCoinbaseForm()

    await user.upload(screen.getByLabelText('Key file'), keyFile(contents))

    const alert = await screen.findByRole('alert')
    expect(alert).toHaveTextContent(message)
    expect(screen.getByLabelText('API key name')).toHaveValue('')
    expect(screen.getByLabelText('API key name')).not.toHaveAttribute('readonly')
    expect(screen.queryByRole('button', { name: 'Clear key' })).not.toBeInTheDocument()
  })

  it('reports a file that cannot be read as a read failure', async () => {
    vi.spyOn(FileReader.prototype, 'readAsText').mockImplementationOnce(function (this: FileReader) {
      this.onerror?.(new ProgressEvent('error') as ProgressEvent<FileReader>)
    })
    const { user } = await openCoinbaseForm()

    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))

    expect(await screen.findByRole('alert')).toHaveTextContent(/could not be read/)
  })

  it('replaces the key on a second valid upload and keeps it when the second file is invalid', async () => {
    const otherName = 'organizations/org-test/apiKeys/key-other'
    const { user } = await openCoinbaseForm()
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)

    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: otherName, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(otherName)

    await user.upload(screen.getByLabelText('Key file'), keyFile('not json at all'))
    expect(await screen.findByRole('alert')).toHaveTextContent(/not valid JSON/)
    expect(screen.getByLabelText('API key name')).toHaveValue(otherName)
    expect(screen.getByLabelText('API key name')).toHaveAttribute('readonly')
    expect(screen.getByLabelText('Private key')).toHaveValue(PRIVATE_KEY)
  })

  it('clears a file error on a later valid upload', async () => {
    const { user } = await openCoinbaseForm()
    await user.upload(screen.getByLabelText('Key file'), keyFile('not json at all'))
    await screen.findByRole('alert')

    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))

    await screen.findByDisplayValue(KEY_NAME)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('keeps Link Coinbase disabled with a filled key until one of several owners is picked', async () => {
    const { user } = await openCoinbaseForm()
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)
    const owner = await screen.findByLabelText(/Owner/)

    expect(owner).toHaveValue('')
    expect(screen.getByRole('button', { name: 'Link Coinbase' })).toBeDisabled()
    await user.selectOptions(owner, 'owner-1')
    expect(screen.getByRole('button', { name: 'Link Coinbase' })).toBeEnabled()
  })

  it('explains that an owner is needed when none exist and the user cannot create one', async () => {
    vi.mocked(usePermissions).mockImplementation(() => ({ ...allowAllPermissionResult, canWrite: () => false }))
    onTestFinished(() => { vi.mocked(usePermissions).mockImplementation(() => allowAllPermissionResult) })
    mockQuery('Owners', { owners: { __typename: 'OwnerList', items: [] } })
    const { user } = await openCoinbaseForm()
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)

    expect(await screen.findByText('No owners exist. An admin must create an owner before linking Coinbase.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Link Coinbase' })).toBeDisabled()
  })

  it('clears a file error once a field is edited by hand', async () => {
    const { user } = await openCoinbaseForm()
    await user.upload(screen.getByLabelText('Key file'), keyFile('not json at all'))
    await screen.findByRole('alert')

    await user.type(screen.getByLabelText('API key name'), 'o')

    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('clears file-filled fields and makes them editable again', async () => {
    const { user } = await openCoinbaseForm()
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)

    await user.click(screen.getByRole('button', { name: 'Clear key' }))

    expect(screen.getByLabelText('API key name')).toHaveValue('')
    expect(screen.getByLabelText('API key name')).not.toHaveAttribute('readonly')
    expect(screen.getByLabelText('Private key')).toHaveValue('')
    expect(screen.getByLabelText('Private key')).not.toHaveAttribute('readonly')
    expect(screen.queryByRole('button', { name: 'Clear key' })).not.toBeInTheDocument()
  })

  it('links with pasted values, trimmed, and no label', async () => {
    const link = captureMutation('LinkCoinbase', linkPayload)
    const { user } = await openCoinbaseForm()

    await user.click(screen.getByLabelText('API key name'))
    await user.paste(` ${KEY_NAME} `)
    await user.click(screen.getByLabelText('Private key'))
    await user.paste(`${PRIVATE_KEY}\n`)
    await user.selectOptions(await screen.findByLabelText(/Owner/), 'owner-1')
    await user.click(screen.getByRole('button', { name: 'Link Coinbase' }))

    await waitFor(() => expect(link.input).toEqual({ keyName: KEY_NAME, privateKey: PRIVATE_KEY, ownerId: 'owner-1', label: null }))
  })

  it('shows the server error without echoing the private key', async () => {
    mockGraphqlError('LinkCoinbase', 'Coinbase linking is not available yet', { kind: 'mutation' })
    const { user, onCoinbaseLinked } = await openCoinbaseForm()
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)
    await user.selectOptions(await screen.findByLabelText(/Owner/), 'owner-1')

    await user.click(screen.getByRole('button', { name: 'Link Coinbase' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('Coinbase linking is not available yet')
    expect(onCoinbaseLinked).not.toHaveBeenCalled()
    expect(screen.getByLabelText('Private key')).toHaveValue(PRIVATE_KEY)
    expect(textOutsidePrivateKeyField()).not.toContain('FAKE-NOT-A-REAL-KEY')
  })
})

describe('CoinbaseRow', () => {
  it('shows the key name and no warning or menu without a sync error or actions', () => {
    renderWithProviders(<CoinbaseRow account={coinbaseAccount} coinbase={provider} connectionId="conn-coinbase" isActive />)

    expect(screen.getByRole('heading', { name: 'Coinbase' })).toHaveAttribute('title', provider.keyName)
    expect(screen.getByText(`Coinbase · ${provider.keyName}`)).toBeInTheDocument()
    expect(screen.queryByText('Sync error')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Open Coinbase actions' })).not.toBeInTheDocument()
  })

  it('shows the sync error as a warning', () => {
    renderWithProviders(<CoinbaseRow coinbase={{ ...provider, syncError: 'invalid API key' }} connectionId="conn-coinbase" isActive />)

    expect(screen.getByText('Sync error')).toHaveClass('text-warning')
    expect(screen.getByText('invalid API key')).not.toHaveClass('truncate')
  })

  it.each([
    [true, 'Disconnect', 'Reconnect'],
    [false, 'Reconnect', 'Disconnect'],
  ])('with isActive %s offers %s and not %s', async (isActive, offered, withheld) => {
    const user = userEvent.setup()
    const actions = { Disconnect: vi.fn(), Reconnect: vi.fn() }
    const connection = { ...coinbaseConnection, isActive }
    renderWithProviders(<InstitutionCards items={[{ connection, name: 'Coinbase', accounts: [coinbaseAccount] }]} onAccountClick={vi.fn()} onDisconnect={actions.Disconnect} onReconnect={actions.Reconnect} />)

    if (!isActive) expect(screen.getByText('Disconnected')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Open Coinbase actions' }))
    expect(screen.queryByRole('button', { name: withheld })).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: offered }))

    expect(actions[offered as keyof typeof actions]).toHaveBeenCalledWith(connection)
    expect(screen.queryByRole('button', { name: offered })).not.toBeInTheDocument()
  })

  it('unlinks through the existing connection delete after a second click', async () => {
    const user = userEvent.setup()
    const onDeleteConnection = vi.fn()
    renderWithProviders(<InstitutionCards items={[{ connection: coinbaseConnection, name: 'Coinbase', accounts: [coinbaseAccount] }]} onAccountClick={vi.fn()} onCoinbaseKeyReplaced={vi.fn()} onDeleteConnection={onDeleteConnection} />)

    await user.click(screen.getByRole('button', { name: 'Open Coinbase actions' }))
    expect(screen.getByRole('button', { name: 'Replace API key' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Unlink' }))
    expect(onDeleteConnection).not.toHaveBeenCalled()
    await user.click(screen.getByRole('button', { name: 'Confirm unlink' }))

    expect(onDeleteConnection).toHaveBeenCalledWith(coinbaseConnection)
  })

  it('replaces the API key through the same key form', async () => {
    const user = userEvent.setup()
    const onKeyReplaced = vi.fn()
    const update = captureMutation('UpdateCoinbaseKey', { updateCoinbaseKey: { __typename: 'UpdateCoinbaseKeyPayload', connection: coinbaseConnection } })
    renderWithProviders(<CoinbaseRow coinbase={provider} connectionId="conn-coinbase" isActive onKeyReplaced={onKeyReplaced} />, { withGraphql: true })

    await user.click(screen.getByRole('button', { name: 'Open Coinbase actions' }))
    await user.click(screen.getByRole('button', { name: 'Replace API key' }))
    const dialog = screen.getByRole('dialog', { name: 'Replace API key' })
    expect(within(dialog).getByRole('button', { name: 'Replace key' })).toBeDisabled()
    await user.upload(within(dialog).getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await within(dialog).findByDisplayValue(KEY_NAME)
    await user.click(within(dialog).getByRole('button', { name: 'Replace key' }))

    await waitFor(() => expect(update.input).toEqual({ connectionId: 'conn-coinbase', keyName: KEY_NAME, privateKey: PRIVATE_KEY }))
    await waitFor(() => expect(onKeyReplaced).toHaveBeenCalledOnce())
    expect(screen.queryByRole('heading', { name: 'Replace API key' })).not.toBeInTheDocument()
  })

  it('keeps the replace form open with the server error', async () => {
    const user = userEvent.setup()
    const onKeyReplaced = vi.fn()
    mockGraphqlError('UpdateCoinbaseKey', 'Coinbase linking is not available yet', { kind: 'mutation' })
    renderWithProviders(<CoinbaseRow coinbase={provider} connectionId="conn-coinbase" isActive onKeyReplaced={onKeyReplaced} />, { withGraphql: true })

    await user.click(screen.getByRole('button', { name: 'Open Coinbase actions' }))
    await user.click(screen.getByRole('button', { name: 'Replace API key' }))
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)
    await user.click(screen.getByRole('button', { name: 'Replace key' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('Coinbase linking is not available yet')
    expect(onKeyReplaced).not.toHaveBeenCalled()
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('heading', { name: 'Replace API key' })).not.toBeInTheDocument()
  })
})

describe('Coinbase presentation', () => {
  it('labels an unnamed Coinbase connection and its snapshots', () => {
    expect(connectionLabel({ ...coinbaseConnection, name: '' })).toBe('Coinbase')
    expect(snapshotSource(coinbaseAccount, { ...accounts[0].latestSnapshot!, flagged: false }).label).toBe('Coinbase sync')
  })

  it('opens details for a list-shaped account without wallet wording or chains', async () => {
    const listAccount = { ...coinbaseAccount, connection: { ...coinbaseConnection, provider: undefined } }
    renderWithProviders(<AccountDetailModal account={listAccount} onClose={vi.fn()} />, { withGraphql: true, initialEntries: ['/accounts/acct-coinbase/info'] })

    expect(screen.getByRole('status')).toHaveTextContent('Loading account details…')
    expect(await screen.findByLabelText('Name')).toHaveValue('Coinbase')
    expect(screen.queryByText('Chains')).not.toBeInTheDocument()
    expect(document.body).not.toHaveTextContent(/wallet chains/i)
  })
})

describe('demo handlers', () => {
  it('refuse both Coinbase mutations', async () => {
    server.use(...demoHandlers)
    const client = createGraphqlClient()

    const linked = await client.mutation(LINK_COINBASE_MUTATION, { input: { keyName: KEY_NAME, privateKey: PRIVATE_KEY, ownerId: 'owner-1', label: null } }).toPromise()
    const updated = await client.mutation(UPDATE_COINBASE_KEY_MUTATION, { input: { connectionId: 'conn-coinbase', keyName: KEY_NAME, privateKey: PRIVATE_KEY } }).toPromise()

    expect(linked.error?.message).toContain('Coinbase linking needs a real Tallyo server')
    expect(updated.error?.message).toContain('Coinbase linking needs a real Tallyo server')
  })
})

describe('AccountsPage Coinbase messages', () => {
  it('confirms a link without showing the key', async () => {
    const user = userEvent.setup()
    renderAccountsPage()

    await user.click(await screen.findByRole('button', { name: 'Link connection' }))
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Coinbase' }))
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)
    await user.selectOptions(await screen.findByLabelText(/Owner/), 'owner-1')
    await user.click(screen.getByRole('button', { name: 'Link Coinbase' }))

    expect(await screen.findByText('Coinbase linked. Balance sync running in the background.')).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: 'Link Coinbase' })).not.toBeInTheDocument()
    expect(document.body).not.toHaveTextContent('FAKE-NOT-A-REAL-KEY')
  })

  it('confirms a replaced API key and shows the new key name on the row', async () => {
    const user = userEvent.setup()
    renderAccountsPage()

    await user.click(await screen.findByRole('button', { name: 'Open Coinbase actions' }))
    await user.click(screen.getByRole('button', { name: 'Replace API key' }))
    await user.upload(screen.getByLabelText('Key file'), keyFile({ name: KEY_NAME, privateKey: PRIVATE_KEY }))
    await screen.findByDisplayValue(KEY_NAME)
    await user.click(screen.getByRole('button', { name: 'Replace key' }))

    expect(await screen.findByText('Coinbase API key replaced.')).toBeInTheDocument()
    expect(screen.getByText(`Coinbase · ${KEY_NAME}`)).toBeInTheDocument()
    expect(document.body).not.toHaveTextContent('FAKE-NOT-A-REAL-KEY')
  })
})
