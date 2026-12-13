import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { EXPERIMENTAL_ALL_OFF } from '../../auth/authContextValue'
import { renderWithProviders } from '../../test/renderWithProviders'
import { AddAccountModals, type LinkingStep } from './AddAccountModals'

const mockViewport = vi.hoisted(() => ({ isMobile: false }))

vi.mock('../../hooks/useIsMobile', () => ({
  useIsMobile: () => mockViewport.isMobile,
}))

afterEach(() => {
  mockViewport.isMobile = false
})

function Flow({ initialStep, onManualAccount = vi.fn(), onMessage = vi.fn() }: { initialStep: LinkingStep; onManualAccount?: () => void; onMessage?: (message: string) => void }) {
  const [step, setStep] = useState<LinkingStep>(initialStep)
  return (
    <>
      <p>Step: {step ?? 'none'}</p>
      <AddAccountModals onManualAccount={onManualAccount} onMessage={onMessage} onStepChange={setStep} step={step} />
    </>
  )
}

function renderFlow(initialStep: LinkingStep, onManualAccount?: () => void) {
  return renderWithProviders(<Flow initialStep={initialStep} onManualAccount={onManualAccount} />, { withGraphql: true })
}

describe('AddAccountModals', () => {
  it('opens the tile chooser modals on desktop', () => {
    renderFlow('add-account')
    expect(screen.getByRole('heading', { name: 'Add account' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Add Manual account' })).toBeInTheDocument()
  })

  it('advances from the mobile chooser to the bank link modal', async () => {
    mockViewport.isMobile = true
    const user = userEvent.setup()
    renderFlow('chooser')

    const sheet = screen.getByRole('dialog', { name: 'Add account' })
    expect(screen.queryByRole('heading', { name: 'Link Connection' })).not.toBeInTheDocument()
    await user.click(within(sheet).getByRole('button', { name: 'Link a bank' }))

    expect(screen.getByText('Step: bank')).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: 'Add account' })).not.toBeInTheDocument()
    expect(await screen.findByRole('heading', { name: /link connection/i })).toBeInTheDocument()
  })

  it('opens the manual account flow and clears the step', async () => {
    mockViewport.isMobile = true
    const user = userEvent.setup()
    const onManualAccount = vi.fn()
    renderFlow('add-account', onManualAccount)

    const sheet = screen.getByRole('dialog', { name: 'Add account' })
    expect(screen.queryByRole('button', { name: 'Add Manual account' })).not.toBeInTheDocument()
    await user.click(within(sheet).getByRole('button', { name: 'Add manual account' }))

    expect(onManualAccount).toHaveBeenCalledOnce()
    expect(screen.getByText('Step: none')).toBeInTheDocument()
  })

  it('routes the wallet and home items to their link modals', async () => {
    mockViewport.isMobile = true
    const user = userEvent.setup()
    const { unmount } = renderFlow('chooser')

    await user.click(within(screen.getByRole('dialog', { name: 'Add account' })).getByRole('button', { name: 'Link a crypto wallet' }))
    expect(screen.getByText('Step: evm')).toBeInTheDocument()
    expect(await screen.findByRole('heading', { name: /wallet/i })).toBeInTheDocument()
    unmount()

    renderFlow('chooser')
    await user.click(within(screen.getByRole('dialog', { name: 'Add account' })).getByRole('button', { name: 'Add home' }))
    expect(screen.getByText('Step: realestate')).toBeInTheDocument()
    expect(await screen.findByRole('heading', { name: /home/i })).toBeInTheDocument()
  })

  it.each([
    ['desktop', false, 'Coinbase'],
    ['mobile', true, 'Link Coinbase'],
  ])('links Coinbase from the %s chooser', async (_platform, isMobile, entry) => {
    mockViewport.isMobile = isMobile
    const user = userEvent.setup()
    const onMessage = vi.fn()
    renderWithProviders(<Flow initialStep="chooser" onMessage={onMessage} />, { withGraphql: true })

    await user.click(screen.getByRole('button', { name: entry }))
    expect(screen.getByText('Step: coinbase')).toBeInTheDocument()
    const form = screen.getByRole('dialog', { name: 'Link Coinbase' })
    await user.type(within(form).getByLabelText('API key name'), 'organizations/org-test/apiKeys/key-test')
    await user.click(within(form).getByLabelText('Private key'))
    await user.paste('-----BEGIN EC PRIVATE KEY-----\nFAKE-NOT-A-REAL-KEY\n-----END EC PRIVATE KEY-----')
    await user.selectOptions(await within(form).findByLabelText(/Owner/), 'owner-1')
    await user.click(within(form).getByRole('button', { name: 'Link Coinbase' }))

    await waitFor(() => expect(onMessage).toHaveBeenCalledWith('Coinbase linked. Balance sync running in the background.'))
    expect(screen.getByText('Step: none')).toBeInTheDocument()
  })

  it.each([
    ['desktop', false, 'Coinbase'],
    ['mobile', true, 'Link Coinbase'],
  ])('cancels the Coinbase form opened from the %s chooser', async (_platform, isMobile, entry) => {
    mockViewport.isMobile = isMobile
    const user = userEvent.setup()
    const onMessage = vi.fn()
    renderWithProviders(<Flow initialStep="chooser" onMessage={onMessage} />, { withGraphql: true })

    await user.click(screen.getByRole('button', { name: entry }))
    await user.click(within(screen.getByRole('dialog', { name: 'Link Coinbase' })).getByRole('button', { name: /cancel/i }))

    expect(screen.getByText('Step: none')).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: 'Link Coinbase' })).not.toBeInTheDocument()
    expect(onMessage).not.toHaveBeenCalled()
  })

  it.each([
    ['desktop', 'off', false, 'Bank / brokerage', { ...EXPERIMENTAL_ALL_OFF }],
    ['desktop', 'not loaded', false, 'Bank / brokerage', null],
    ['mobile', 'off', true, 'Link a bank', { ...EXPERIMENTAL_ALL_OFF }],
    ['mobile', 'not loaded', true, 'Link a bank', null],
  ])('offers no Coinbase entry in the %s chooser while the flag is %s', (_platform, _state, isMobile, bankEntry, experimental) => {
    mockViewport.isMobile = isMobile
    renderWithProviders(<Flow initialStep="chooser" />, { withGraphql: true, auth: { experimental } })

    expect(screen.queryByRole('button', { name: /Coinbase/ })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: bankEntry })).toBeInTheDocument()
    if (!isMobile) expect(within(screen.getByRole('dialog')).getAllByRole('button').map((tile) => tile.textContent).filter(Boolean)).toEqual(['Crypto wallet', 'Bank / brokerage'])
  })

  it('cancels the mobile chooser', async () => {
    mockViewport.isMobile = true
    const user = userEvent.setup()
    renderFlow('chooser')

    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.getByText('Step: none')).toBeInTheDocument()
  })
})
