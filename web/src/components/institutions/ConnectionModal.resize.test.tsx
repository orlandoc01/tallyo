import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { useState } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { plaidItems } from '../../mocks/fixtures'
import { server } from '../../mocks/server'
import { captureMutation, deferred } from '../../test/msw'
import { installFakePlaid, openPlaidLink, submitPlaidForm } from '../../test/plaid'
import { renderWithProviders } from '../../test/renderWithProviders'
import { stubViewport } from '../../test/viewport'
import { ConnectionModal } from './ConnectionModal'

let viewport: ReturnType<typeof stubViewport>
let handlers: ReturnType<typeof installFakePlaid>

async function startPlaidLink() {
  const user = userEvent.setup()
  const onClose = vi.fn()
  const onPlaidLinked = vi.fn()
  renderWithProviders(<ConnectionModal onClose={onClose} onPlaidLinked={onPlaidLinked} onSimpleFinLinked={vi.fn()} />, { withGraphql: true })
  await openPlaidLink(user, handlers)

  return { onClose, onPlaidLinked }
}

function ClosableConnectionModal() {
  const [isOpen, setIsOpen] = useState(true)
  return isOpen ? <ConnectionModal onClose={() => setIsOpen(false)} onPlaidLinked={vi.fn()} onSimpleFinLinked={vi.fn()} /> : null
}

describe('ConnectionModal Plaid Link session', () => {
  beforeEach(() => {
    viewport = stubViewport()
    handlers = installFakePlaid()
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('completes the link after the layout switches to mobile mid-session', async () => {
    const exchange = captureMutation('ExchangePublicToken', {
      exchangePublicToken: { __typename: 'ExchangePublicTokenPayload', item: plaidItems[0], accounts: [] },
    })
    const { onClose, onPlaidLinked } = await startPlaidLink()
    expect(screen.getByRole('dialog', { name: 'Link Connection' })).toBeInTheDocument()

    viewport.resizeToMobile()
    expect(screen.getByRole('dialog', { name: 'Link connection' })).toBeInTheDocument()
    expect(handlers).toHaveLength(1)
    expect(handlers[0].destroy).not.toHaveBeenCalled()

    await act(async () => { await handlers[0].emitSuccess() })

    expect(exchange.input).toEqual({
      credentialId: 2,
      ownerId: 'owner-2',
      publicToken: 'public-token',
      institutionId: 'ins_10',
      institutionName: 'American Express',
    })
    expect(onPlaidLinked).toHaveBeenCalledOnce()
    expect(onClose).toHaveBeenCalledOnce()
  })

  it.each([
    ['display message', { display_message: 'Try another bank.', error_message: 'the institution is not responding', error_code: 'INSTITUTION_DOWN' }, 'Try another bank.'],
    ['error message', { display_message: null, error_message: 'the institution is not responding', error_code: 'INSTITUTION_DOWN' }, 'the institution is not responding'],
    ['error code', { display_message: null, error_message: null, error_code: 'INSTITUTION_DOWN' }, 'INSTITUTION_DOWN'],
  ])('shows the %s when Plaid exits with an error', async (_field, error, shown) => {
    await startPlaidLink()

    act(() => handlers[0].emitExit({ error_type: 'INSTITUTION_ERROR', ...error }))

    expect(await screen.findByText(shown)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Continue to Plaid' })).toBeEnabled()
  })

  it('shows no error when the user exits Plaid', async () => {
    await startPlaidLink()

    act(() => handlers[0].emitExit(null))

    expect(screen.getByRole('button', { name: 'Continue to Plaid' })).toBeEnabled()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('clears an exit error when the tab changes', async () => {
    const user = userEvent.setup()
    await startPlaidLink()
    act(() => handlers[0].emitExit({ error_type: 'INSTITUTION_ERROR', error_code: 'INSTITUTION_DOWN', error_message: null, display_message: 'Try another bank.' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Try another bank.')

    await user.click(screen.getByRole('tab', { name: /^SimpleFIN/ }))
    expect(screen.getByLabelText('Setup Token')).toBeInTheDocument()
    await user.click(screen.getByRole('tab', { name: /^Plaid/ }))

    expect(await screen.findByRole('button', { name: 'Continue to Plaid' })).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('closes without opening Plaid when cancelled while the link token is being created', async () => {
    const user = userEvent.setup()
    const createLinkToken = deferred()
    let tokenIssued = false
    server.use(
      graphql.link('/query').mutation('CreateLinkToken', async () => {
        await createLinkToken.wait()
        tokenIssued = true
        return HttpResponse.json({ data: { createLinkToken: { __typename: 'CreateLinkTokenPayload', linkToken: 'link-sandbox-token', expiration: '2026-05-21T12:00:00Z' } } })
      }),
    )
    renderWithProviders(<ClosableConnectionModal />, { withGraphql: true })
    await submitPlaidForm(user)

    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()

    createLinkToken.resolve()
    await waitFor(() => expect(tokenIssued).toBe(true))
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)))

    expect(handlers).toHaveLength(0)
  })
})
