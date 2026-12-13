import { act, renderHook, waitFor } from '@testing-library/react'
import { graphql, HttpResponse } from 'msw'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { plaidItems } from '../mocks/fixtures'
import { server } from '../mocks/server'
import { deferred, mockGraphqlError } from '../test/msw'
import { installFakePlaid } from '../test/plaid'
import { createProvidersWrapper } from '../test/renderWithProviders'
import { usePlaidLink } from './usePlaidLink'

describe('usePlaidLink against react-plaid-link', () => {
  let handlers: ReturnType<typeof installFakePlaid>

  beforeEach(() => {
    handlers = installFakePlaid()
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })

  function renderPlaidLink(options?: Parameters<typeof usePlaidLink>[0]) {
    return renderHook(() => usePlaidLink(options), { wrapper: createProvidersWrapper({ withGraphql: true }) }).result
  }

  function issueDistinctLinkTokens(laterTokenGate?: { wait: () => Promise<void> }) {
    let issued = 0
    const issue = async () => {
      issued += 1
      const linkToken = `link-token-${issued}`
      if (issued > 1) await laterTokenGate?.wait()
      return { __typename: 'CreateLinkTokenPayload', linkToken, expiration: '2026-05-21T12:00:00Z' }
    }
    server.use(
      graphql.link('/query').mutation('CreateLinkToken', async () => HttpResponse.json({ data: { createLinkToken: await issue() } })),
      graphql.link('/query').mutation('CreateUpdateLinkToken', async () => HttpResponse.json({ data: { createUpdateLinkToken: await issue() } })),
    )
  }

  function deferCompleteLinkUpdate() {
    const gate = deferred()
    server.use(
      graphql.link('/query').mutation('CompleteLinkUpdate', async () => {
        await gate.wait()
        return HttpResponse.json({ data: { completeLinkUpdate: { __typename: 'CompleteLinkUpdatePayload', item: { ...plaidItems[0], healthState: 'HEALTHY' } } } })
      }),
    )
    return gate
  }

  async function succeedFirstUpdateWithPendingCompletion(link: ReturnType<typeof renderPlaidLink>) {
    await act(() => link.current.startUpdateLink('item-1'))
    await expectOpenedOnce(1)

    let completion: unknown
    act(() => { completion = handlers[0].emitSuccess() })
    return { completion }
  }

  async function expectOpenedOnce(count: number) {
    await waitFor(() => expect(handlers).toHaveLength(count))
    await waitFor(() => expect(handlers[count - 1].open).toHaveBeenCalledOnce())
    handlers.slice(0, -1).forEach((handler) => expect(handler.open).toHaveBeenCalledOnce())
  }

  it('opens a new handler once when linking is retried after an exit', async () => {
    const link = renderPlaidLink()

    await act(() => link.current.startLink(2, 'owner-2'))
    await expectOpenedOnce(1)

    act(() => handlers[0].emitExit(null))
    expect(handlers[0].destroy).toHaveBeenCalledOnce()

    await act(() => link.current.startLink(2, 'owner-2'))
    await expectOpenedOnce(2)
  })

  it('opens a new handler once when a login update is retried after an exit', async () => {
    const link = renderPlaidLink()

    await act(() => link.current.startUpdateLink('item-1'))
    await expectOpenedOnce(1)

    act(() => handlers[0].emitExit(null))

    await act(() => link.current.startUpdateLink('item-1'))
    await expectOpenedOnce(2)
  })

  it('opens a new handler once for a login update after a completed one', async () => {
    const link = renderPlaidLink()

    await act(() => link.current.startUpdateLink('item-1'))
    await expectOpenedOnce(1)

    await act(async () => { await handlers[0].emitSuccess() })
    await waitFor(() => expect(handlers[0].exit).toHaveBeenCalledWith({ force: true }))

    await act(() => link.current.startUpdateLink('item-1'))
    await expectOpenedOnce(2)
  })

  it('does not open Plaid for an attempt that was reset while its token was being created', async () => {
    const createLinkToken = deferred()
    server.use(
      graphql.link('/query').mutation('CreateLinkToken', async () => {
        await createLinkToken.wait()
        return HttpResponse.json({ data: { createLinkToken: { __typename: 'CreateLinkTokenPayload', linkToken: 'link-sandbox-token', expiration: '2026-05-21T12:00:00Z' } } })
      }),
    )
    const link = renderPlaidLink()

    let pendingLink!: Promise<void>
    act(() => { pendingLink = link.current.startLink(2, 'owner-2') })
    expect(link.current.isLoading).toBe(true)

    act(() => link.current.reset())
    createLinkToken.resolve()
    await act(() => pendingLink)

    expect(link.current.isLoading).toBe(false)
    expect(handlers).toHaveLength(0)
  })

  it('leaves a newer open Plaid Link alone when an earlier login update completes', async () => {
    issueDistinctLinkTokens()
    const completeLinkUpdate = deferCompleteLinkUpdate()
    const onUpdateSuccess = vi.fn()
    const link = renderPlaidLink({ onUpdateSuccess })
    const { completion } = await succeedFirstUpdateWithPendingCompletion(link)

    await act(() => link.current.startUpdateLink('item-2'))
    await expectOpenedOnce(2)

    completeLinkUpdate.resolve()
    await act(async () => { await completion })

    expect(onUpdateSuccess).toHaveBeenCalledOnce()
    expect(handlers[1].exit).not.toHaveBeenCalled()
    expect(handlers[1].destroy).not.toHaveBeenCalled()
  })

  it('still opens a newer attempt whose token arrives after an earlier login update completes', async () => {
    const laterToken = deferred()
    issueDistinctLinkTokens(laterToken)
    const completeLinkUpdate = deferCompleteLinkUpdate()
    const onUpdateSuccess = vi.fn()
    const link = renderPlaidLink({ onUpdateSuccess })
    const { completion } = await succeedFirstUpdateWithPendingCompletion(link)

    let pendingLink!: Promise<void>
    act(() => { pendingLink = link.current.startUpdateLink('item-2') })

    completeLinkUpdate.resolve()
    await act(async () => { await completion })
    expect(onUpdateSuccess).toHaveBeenCalledOnce()
    expect(link.current.isLoading).toBe(true)

    laterToken.resolve()
    await act(() => pendingLink)
    await expectOpenedOnce(2)
  })

  it('opens later attempts after a reset landed between handler creation and the open', async () => {
    issueDistinctLinkTokens()
    const link = renderPlaidLink()
    const { create } = window.Plaid
    vi.stubGlobal('Plaid', {
      create: (config: Parameters<typeof create>[0]) => {
        const handler = create(config)
        if (handlers.length === 1) link.current.reset()
        return handler
      },
    })

    await act(() => link.current.startLink(2, 'owner-2'))
    expect(handlers).toHaveLength(1)
    expect(handlers[0].open).not.toHaveBeenCalled()

    await act(() => link.current.startLink(2, 'owner-2'))
    await waitFor(() => expect(handlers[1]?.open).toHaveBeenCalledOnce())

    act(() => handlers[1].emitExit(null))
    await act(() => link.current.startLink(2, 'owner-2'))
    await waitFor(() => expect(handlers[2]?.open).toHaveBeenCalledOnce())
  })

  it('opens Plaid again when linking is retried after a failed exchange', async () => {
    issueDistinctLinkTokens()
    mockGraphqlError('ExchangePublicToken', 'exchange failed', { kind: 'mutation' })
    const link = renderPlaidLink()

    await act(() => link.current.startLink(2, 'owner-2'))
    await expectOpenedOnce(1)

    await act(async () => { await handlers[0].emitSuccess() })
    expect(link.current.error).toContain('exchange failed')

    await act(() => link.current.startLink(2, 'owner-2'))
    await expectOpenedOnce(2)
    expect(link.current.error).toBeNull()
  })
})
